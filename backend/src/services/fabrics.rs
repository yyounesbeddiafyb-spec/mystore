use std::collections::HashSet;

use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::AdminFabricDto,
    common::{
        AdjustFabricStockRequest, CreateFabricGammeRequest, CreateFabricRequest,
        RestockFabricGammeRequest, RestockFabricRequest, RevalueFabricRequest, UpdateFabricRequest,
    },
    worker::WorkerFabricDto,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_and_add_fabric_mwac, lock_cashbox_advisory},
};
use crate::domain::{
    measurements::PositiveCm,
    money::NonNegativeDzd,
    pricing::{calc_fabric_amount_dzd, calc_mwac_unit_price_per_meter_dzd},
    roles::{FabricMovementType, JournalEventType},
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::ready_made_batches::distribute_weighted_total;

#[derive(Debug, FromRow)]
struct FabricRow {
    id: Uuid,
    sku: Option<String>,
    name: String,
    fabric_group: Option<String>,
    color: Option<String>,
    supplier_note: Option<String>,
    purchase_price_per_meter_dzd: i64,
    sale_price_per_meter_dzd: i64,
    available_cm: i64,
    inventory_value_dzd: i64,
    low_stock_threshold_cm: i64,
    is_estimated_stock: bool,
    is_active: bool,
}

impl From<FabricRow> for WorkerFabricDto {
    fn from(r: FabricRow) -> Self {
        let is_low_stock = r.available_cm <= r.low_stock_threshold_cm;
        Self {
            id: r.id,
            sku: r.sku,
            name: r.name,
            fabric_group: r.fabric_group,
            color: r.color,
            sale_price_per_meter_dzd: r.sale_price_per_meter_dzd,
            available_cm: r.available_cm,
            is_low_stock,
            is_active: r.is_active,
        }
    }
}

impl From<FabricRow> for AdminFabricDto {
    fn from(r: FabricRow) -> Self {
        let is_low_stock = r.available_cm <= r.low_stock_threshold_cm;
        Self {
            id: r.id,
            sku: r.sku,
            name: r.name,
            fabric_group: r.fabric_group,
            color: r.color,
            supplier_note: r.supplier_note,
            purchase_price_per_meter_dzd: r.purchase_price_per_meter_dzd,
            sale_price_per_meter_dzd: r.sale_price_per_meter_dzd,
            available_cm: r.available_cm,
            inventory_value_dzd: r.inventory_value_dzd,
            low_stock_threshold_cm: r.low_stock_threshold_cm,
            is_estimated_stock: r.is_estimated_stock,
            is_low_stock,
            is_active: r.is_active,
        }
    }
}

const FABRIC_SELECT_COLS: &str = r#"
    id, sku, name, fabric_group, color, supplier_note,
    purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
    available_cm, inventory_value_dzd, low_stock_threshold_cm,
    is_estimated_stock, is_active
"#;

pub async fn list_fabrics_worker(pool: &PgPool) -> Result<Vec<WorkerFabricDto>, AppError> {
    let sql = format!(
        "SELECT {FABRIC_SELECT_COLS} FROM fabrics WHERE is_active = TRUE ORDER BY COALESCE(fabric_group, name) ASC, name ASC"
    );
    let rows: Vec<FabricRow> = sqlx::query_as(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(WorkerFabricDto::from).collect())
}

pub async fn list_fabrics_admin(pool: &PgPool) -> Result<Vec<AdminFabricDto>, AppError> {
    let sql = format!(
        "SELECT {FABRIC_SELECT_COLS} FROM fabrics ORDER BY is_active DESC, COALESCE(fabric_group, name) ASC, name ASC"
    );
    let rows: Vec<FabricRow> = sqlx::query_as(&sql)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(AdminFabricDto::from).collect())
}

pub async fn create_fabric_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateFabricRequest,
) -> Result<AdminFabricDto, AppError> {
    let clean_name = req.name.trim();
    if clean_name.chars().count() < 2 {
        return Err(AppError::validation(
            "اسم القماش يجب أن يحتوي على حرفين على الأقل",
        ));
    }
    if req.pay_from_cashbox && req.is_estimated_stock {
        return Err(AppError::Unprocessable {
            code: "ESTIMATED_CASH_PURCHASE_FORBIDDEN",
            message: "لا يمكن تسجيل قماش مشترى نقداً من الصندوق كميتراج تقريبي؛ الخيار التقريبي مخصص للمخزون الافتتاحي المقطوع سابقاً فقط".to_string(),
        });
    }

    let clean_group = req
        .fabric_group
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let initial_cm = req.initial_available_cm.as_i64();
    let initial_val = if initial_cm > 0 {
        let cm_i32 = i32::try_from(initial_cm)
            .map_err(|_| AppError::validation("الكمية الافتتاحية تتجاوز الحد المسموح"))?;
        calc_fabric_amount_dzd(
            PositiveCm::new(cm_i32).map_err(AppError::validation)?,
            req.purchase_price_per_meter_dzd,
        )
        .map_err(AppError::validation)?
        .as_i64()
    } else {
        0
    };

    let low_threshold = req.low_stock_threshold_cm.map(|v| v.as_i64()).unwrap_or(500);
    let effective_estimated = req.is_estimated_stock && initial_cm > 0;

    let row: FabricRow = sqlx::query_as(
        r#"
        INSERT INTO fabrics (
            sku, name, fabric_group, color, supplier_note,
            purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
            available_cm, inventory_value_dzd, low_stock_threshold_cm, is_estimated_stock
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING id, sku, name, fabric_group, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm,
                  is_estimated_stock, is_active
        "#,
    )
    .bind(req.sku.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(clean_name)
    .bind(clean_group)
    .bind(req.color.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(
        req.supplier_note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.purchase_price_per_meter_dzd.as_i64())
    .bind(req.sale_price_per_meter_dzd.as_i64())
    .bind(initial_cm)
    .bind(initial_val)
    .bind(low_threshold)
    .bind(effective_estimated)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO fabric_price_history (
            fabric_id, change_source, new_purchase_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
        ) VALUES ($1, 'INITIAL', $2, $3, 'إنشاء صنف قماش جديد', $4)
        "#,
    )
    .bind(row.id)
    .bind(row.purchase_price_per_meter_dzd)
    .bind(row.sale_price_per_meter_dzd)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if initial_cm > 0 && initial_val > 0 {
        let (event_type, credit_account, mov_type) = if req.pay_from_cashbox {
            lock_cashbox_advisory(tx).await?;
            (
                JournalEventType::FabricRestock,
                coa::CASHBOX,
                FabricMovementType::Restock,
            )
        } else {
            (
                JournalEventType::OpeningBalance,
                coa::OWNER_CAPITAL,
                FabricMovementType::Opening,
            )
        };

        let je_id = JournalEntryBuilder::new(
            event_type,
            format!("رصيد افتتاحي/تموين قماش: {}", row.name),
            "FABRIC",
            Some(row.id),
            admin_user_id,
            Some(idempotency_key),
        )
        .debit(coa::FABRIC_INVENTORY, initial_val, None)
        .credit(credit_account, initial_val, None)
        .post(tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO fabric_movements (
                fabric_id, movement_type, delta_cm, balance_after_cm,
                cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                reference_type, reference_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC', $1, $8, $9)
            "#,
        )
        .bind(row.id)
        .bind(mov_type)
        .bind(initial_cm)
        .bind(initial_cm)
        .bind(initial_val)
        .bind(initial_val)
        .bind(row.purchase_price_per_meter_dzd)
        .bind(je_id)
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_CREATED",
        "FABRIC",
        Some(row.id),
        None,
        None,
        Some(serde_json::json!({
            "name": row.name,
            "fabric_group": row.fabric_group,
            "purchase_price_per_meter_dzd": row.purchase_price_per_meter_dzd,
            "sale_price_per_meter_dzd": row.sale_price_per_meter_dzd,
            "available_cm": row.available_cm,
            "inventory_value_dzd": row.inventory_value_dzd,
            "is_estimated_stock": row.is_estimated_stock
        })),
    )
    .await?;

    Ok(AdminFabricDto::from(row))
}

/// Bulk-creates a multi-color fabric family ("لا غاما") with shared purchase/sale prices
/// and one balanced Journal Entry (`Dr 1210 / Cr 3000` for Day-0 opening, or `Cr 1010` for cash purchase).
pub async fn create_fabric_gamme_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateFabricGammeRequest,
) -> Result<Vec<AdminFabricDto>, AppError> {
    let gamme_name = req.gamme_name.trim();
    if gamme_name.chars().count() < 2 {
        return Err(AppError::validation(
            "اسم الغاما يجب أن يحتوي على حرفين على الأقل",
        ));
    }
    if req.colors.is_empty() {
        return Err(AppError::validation(
            "يجب إدخال لون واحد على الأقل للغاما",
        ));
    }
    if req.colors.len() > 50 {
        return Err(AppError::validation(
            "لا يمكن إنشاء أكثر من 50 لوناً في عملية واحدة",
        ));
    }
    if req.pay_from_cashbox && req.is_estimated_stock {
        return Err(AppError::Unprocessable {
            code: "ESTIMATED_CASH_PURCHASE_FORBIDDEN",
            message: "لا يمكن تسجيل غاما مشتراة نقداً من الصندوق كميتراج تقريبي؛ الخيار التقريبي للمخزون الافتتاحي فقط".to_string(),
        });
    }

    let mut seen_colors: HashSet<String> = HashSet::with_capacity(req.colors.len());
    let mut prepared: Vec<(String, i64, i64, i64, Option<String>)> =
        Vec::with_capacity(req.colors.len());
    let mut total_val: i64 = 0;

    for inp in &req.colors {
        let color = inp.color.trim();
        if color.is_empty() {
            return Err(AppError::validation("اسم اللون لا يمكن أن يكون فارغاً"));
        }
        let color_key = color.to_lowercase();
        if !seen_colors.insert(color_key) {
            return Err(AppError::validation(format!(
                "تم تكرار اللون «{color}» داخل نفس الغاما"
            )));
        }
        let init_cm = inp.initial_available_cm.as_i64();
        let init_val = if init_cm > 0 {
            let cm_i32 = i32::try_from(init_cm)
                .map_err(|_| AppError::validation("الكمية الافتتاحية تتجاوز الحد المسموح"))?;
            calc_fabric_amount_dzd(
                PositiveCm::new(cm_i32).map_err(AppError::validation)?,
                req.purchase_price_per_meter_dzd,
            )
            .map_err(AppError::validation)?
            .as_i64()
        } else {
            0
        };
        total_val = total_val
            .checked_add(init_val)
            .ok_or_else(|| AppError::validation("إجمالي قيمة الغاما كبير جداً"))?;
        let threshold = inp.low_stock_threshold_cm.map(|v| v.as_i64()).unwrap_or(500);
        let sku = inp
            .sku
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        prepared.push((color.to_string(), init_cm, init_val, threshold, sku));
    }

    let clean_supplier = req
        .supplier_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut created_rows: Vec<FabricRow> = Vec::with_capacity(prepared.len());
    let mut created_vals: Vec<(Uuid, i64, i64, i64)> = Vec::new(); // (id, init_cm, init_val, unit_price)

    for (color, init_cm, init_val, threshold, sku) in prepared {
        let full_name = format!("{gamme_name} — {color}");
        let effective_estimated = req.is_estimated_stock && init_cm > 0;
        let row: FabricRow = sqlx::query_as(
            r#"
            INSERT INTO fabrics (
                sku, name, fabric_group, color, supplier_note,
                purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                available_cm, inventory_value_dzd, low_stock_threshold_cm, is_estimated_stock
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING id, sku, name, fabric_group, color, supplier_note,
                      purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                      available_cm, inventory_value_dzd, low_stock_threshold_cm,
                      is_estimated_stock, is_active
            "#,
        )
        .bind(sku.as_deref())
        .bind(&full_name)
        .bind(gamme_name)
        .bind(&color)
        .bind(clean_supplier)
        .bind(req.purchase_price_per_meter_dzd.as_i64())
        .bind(req.sale_price_per_meter_dzd.as_i64())
        .bind(init_cm)
        .bind(init_val)
        .bind(threshold)
        .bind(effective_estimated)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        sqlx::query(
            r#"
            INSERT INTO fabric_price_history (
                fabric_id, change_source, new_purchase_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
            ) VALUES ($1, 'INITIAL', $2, $3, $4, $5)
            "#,
        )
        .bind(row.id)
        .bind(row.purchase_price_per_meter_dzd)
        .bind(row.sale_price_per_meter_dzd)
        .bind(format!("إنشاء غاما قماش: {gamme_name}"))
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if init_cm > 0 && init_val > 0 {
            created_vals.push((row.id, init_cm, init_val, row.purchase_price_per_meter_dzd));
        }
        created_rows.push(row);
    }

    if total_val > 0 {
        let (event_type, credit_account, mov_type) = if req.pay_from_cashbox {
            lock_cashbox_advisory(tx).await?;
            (
                JournalEventType::FabricRestock,
                coa::CASHBOX,
                FabricMovementType::Restock,
            )
        } else {
            (
                JournalEventType::OpeningBalance,
                coa::OWNER_CAPITAL,
                FabricMovementType::Opening,
            )
        };

        let je_id = JournalEntryBuilder::new(
            event_type,
            format!("إنشاء غاما قماش «{gamme_name}» ({} ألوان)", created_rows.len()),
            "FABRIC_GAMME",
            created_rows.first().map(|r| r.id),
            admin_user_id,
            Some(idempotency_key),
        )
        .debit(coa::FABRIC_INVENTORY, total_val, None)
        .credit(credit_account, total_val, None)
        .post(tx)
        .await?;

        for (fid, init_cm, init_val, unit_price) in created_vals {
            if req.pay_from_cashbox {
                sqlx::query(
                    r#"
                    INSERT INTO fabric_restocks (
                        fabric_id, added_cm, unit_purchase_price_dzd, total_cost_dzd,
                        supplier_name, notes, journal_entry_id, created_by_user_id
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                    "#,
                )
                .bind(fid)
                .bind(init_cm)
                .bind(unit_price.max(1))
                .bind(init_val)
                .bind(clean_supplier)
                .bind(format!("شراء غاما جديدة: {gamme_name}"))
                .bind(je_id)
                .bind(admin_user_id)
                .execute(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
            }

            sqlx::query(
                r#"
                INSERT INTO fabric_movements (
                    fabric_id, movement_type, delta_cm, balance_after_cm,
                    cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                    reference_type, reference_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC_GAMME', $1, $8, $9)
                "#,
            )
            .bind(fid)
            .bind(mov_type)
            .bind(init_cm)
            .bind(init_cm)
            .bind(init_val)
            .bind(init_val)
            .bind(unit_price)
            .bind(je_id)
            .bind(admin_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_GAMME_CREATED",
        "FABRIC_GAMME",
        created_rows.first().map(|r| r.id),
        clean_supplier,
        None,
        Some(serde_json::json!({
            "gamme_name": gamme_name,
            "colors_count": created_rows.len(),
            "total_value_dzd": total_val,
            "pay_from_cashbox": req.pay_from_cashbox,
            "is_estimated_stock": req.is_estimated_stock
        })),
    )
    .await?;

    Ok(created_rows.into_iter().map(AdminFabricDto::from).collect())
}

/// Restocks multiple colors of a fabric family ("لا غاما") in one Cashbox invoice
/// with exact Hamilton integer proportional cost distribution (zero drift).
pub async fn restock_fabric_gamme_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &RestockFabricGammeRequest,
) -> Result<Vec<AdminFabricDto>, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار لون واحد على الأقل للتموين",
        ));
    }
    if req.items.len() > 50 {
        return Err(AppError::validation(
            "لا يمكن تموين أكثر من 50 لوناً في فاتورة واحدة",
        ));
    }

    let mut seen: HashSet<Uuid> = HashSet::with_capacity(req.items.len());
    let mut sorted_items: Vec<(Uuid, i64)> = Vec::with_capacity(req.items.len());
    for item in &req.items {
        if !seen.insert(item.fabric_id) {
            return Err(AppError::validation(
                "تم تكرار نفس اللون أكثر من مرة في فاتورة التموين",
            ));
        }
        sorted_items.push((item.fabric_id, item.added_cm.as_i64()));
    }

    // Strict Global Lock Order: Level 4 (`fabrics`) sorted ascending by UUID
    sorted_items.sort_by_key(|(fid, _)| *fid);

    let total_cost = req.total_cost_dzd.as_i64();
    let weights: Vec<i64> = sorted_items.iter().map(|(_, cm)| *cm).collect();
    let cost_shares = distribute_weighted_total(total_cost, &weights);
    if cost_shares.iter().any(|&c| c <= 0) {
        return Err(AppError::validation(
            "إجمالي الفاتورة صغير جداً بالنسبة لعدد الألوان المختارة",
        ));
    }

    struct AppliedRestock {
        fabric_id: Uuid,
        added_cm: i64,
        cost_share: i64,
        new_cm: i64,
        new_val: i64,
        old_avg: i64,
        new_avg: i64,
        batch_unit_price: i64,
    }

    let mut applied = Vec::with_capacity(sorted_items.len());
    for ((fabric_id, added_cm), cost_share) in sorted_items.into_iter().zip(cost_shares) {
        let pre_opt: Option<(i64, bool)> =
            sqlx::query_as("SELECT available_cm, is_estimated_stock FROM fabrics WHERE id = $1 FOR UPDATE")
                .bind(fabric_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
        let (pre_cm, pre_estimated) =
            pre_opt.ok_or_else(|| AppError::NotFound("أحد ألوان القماش غير موجود".to_string()))?;

        let (new_cm, new_val, old_avg, new_avg) =
            lock_and_add_fabric_mwac(tx, fabric_id, added_cm, cost_share).await?;
        if pre_cm == 0 && pre_estimated {
            sqlx::query("UPDATE fabrics SET is_estimated_stock = FALSE WHERE id = $1")
                .bind(fabric_id)
                .execute(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
        }

        let batch_unit_price = calc_mwac_unit_price_per_meter_dzd(added_cm, cost_share)
            .map_err(AppError::validation)?
            .as_i64()
            .max(1);

        applied.push(AppliedRestock {
            fabric_id,
            added_cm,
            cost_share,
            new_cm,
            new_val,
            old_avg,
            new_avg,
            batch_unit_price,
        });
    }

    // Level 7: Cashbox advisory lock
    lock_cashbox_advisory(tx).await?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::FabricRestock,
        format!(
            "تموين غاما قماش ({} ألوان بتكلفة إجمالية {total_cost} دج)",
            applied.len()
        ),
        "FABRIC_GAMME_RESTOCK",
        applied.first().map(|a| a.fabric_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::FABRIC_INVENTORY, total_cost, None)
    .credit(coa::CASHBOX, total_cost, None)
    .post(tx)
    .await?;

    let clean_supplier = req
        .supplier_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut updated_rows = Vec::with_capacity(applied.len());
    for item in applied {
        let restock_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO fabric_restocks (
                fabric_id, added_cm, unit_purchase_price_dzd, total_cost_dzd,
                supplier_name, notes, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id
            "#,
        )
        .bind(item.fabric_id)
        .bind(item.added_cm)
        .bind(item.batch_unit_price)
        .bind(item.cost_share)
        .bind(clean_supplier)
        .bind(clean_notes)
        .bind(je_id)
        .bind(admin_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        sqlx::query(
            r#"
            INSERT INTO fabric_movements (
                fabric_id, movement_type, delta_cm, balance_after_cm,
                cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                reference_type, reference_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC_RESTOCK', $8, $9, $10)
            "#,
        )
        .bind(item.fabric_id)
        .bind(FabricMovementType::Restock)
        .bind(item.added_cm)
        .bind(item.new_cm)
        .bind(item.cost_share)
        .bind(item.new_val)
        .bind(item.new_avg)
        .bind(restock_id)
        .bind(je_id)
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let row: FabricRow = sqlx::query_as(
            r#"
            SELECT id, sku, name, fabric_group, color, supplier_note,
                   purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                   available_cm, inventory_value_dzd, low_stock_threshold_cm,
                   is_estimated_stock, is_active
            FROM fabrics WHERE id = $1
            "#,
        )
        .bind(item.fabric_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if item.old_avg != item.new_avg {
            sqlx::query(
                r#"
                INSERT INTO fabric_price_history (
                    fabric_id, change_source, old_purchase_price_dzd, new_purchase_price_dzd,
                    old_sale_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
                ) VALUES ($1, 'RESTOCK_MWAC', $2, $3, $4, $4, 'تحديث المتوسط المرجح عند تموين الغاما', $5)
                "#,
            )
            .bind(item.fabric_id)
            .bind(item.old_avg)
            .bind(item.new_avg)
            .bind(row.sale_price_per_meter_dzd)
            .bind(admin_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }

        updated_rows.push(AdminFabricDto::from(row));
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_GAMME_RESTOCKED",
        "FABRIC_GAMME",
        updated_rows.first().map(|r| r.id),
        clean_notes,
        None,
        Some(serde_json::json!({
            "colors_count": updated_rows.len(),
            "total_cost_dzd": total_cost,
            "supplier_name": clean_supplier
        })),
    )
    .await?;

    Ok(updated_rows)
}

/// Adjusts physical fabric meters cleanly with zero drift:
/// - Estimated Day-0 rolls (`is_estimated_stock = TRUE`) adjust against `3000 OWNER_CAPITAL`
///   so True Net Profit is NEVER distorted by initial meter guesstimates!
/// - Exact rolls (`is_estimated_stock = FALSE`) post shortages to `5030 SPOILED_CUT_FABRIC_LOSS`
///   and surpluses to `5060 INVENTORY_REVALUATION`.
pub async fn adjust_fabric_stock_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    fabric_id: Uuid,
    req: &AdjustFabricStockRequest,
) -> Result<AdminFabricDto, AppError> {
    let existing: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, fabric_group, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm,
               is_estimated_stock, is_active
        FROM fabrics
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(fabric_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    let old_cm = existing.available_cm;
    let old_val = existing.inventory_value_dzd;
    let new_cm = req.actual_available_cm.as_i64();
    let delta_cm = new_cm - old_cm;
    let clean_reason = req
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if delta_cm == 0 {
        if req.mark_as_exact && existing.is_estimated_stock {
            let updated: FabricRow = sqlx::query_as(
                r#"
                UPDATE fabrics
                SET is_estimated_stock = FALSE
                WHERE id = $1
                RETURNING id, sku, name, fabric_group, color, supplier_note,
                          purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                          available_cm, inventory_value_dzd, low_stock_threshold_cm,
                          is_estimated_stock, is_active
                "#,
            )
            .bind(fabric_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

            record_audit_log(
                tx,
                Some(admin_user_id),
                "FABRIC_STOCK_VERIFIED",
                "FABRIC",
                Some(fabric_id),
                clean_reason,
                Some(serde_json::json!({ "is_estimated_stock": true, "available_cm": old_cm })),
                Some(serde_json::json!({ "is_estimated_stock": false, "available_cm": new_cm })),
            )
            .await?;

            return Ok(AdminFabricDto::from(updated));
        }
        return Err(AppError::validation(
            "الكمية الفعلية مطابقة للمتوفر حالياً في النظام",
        ));
    }

    let (new_val, new_avg, new_estimated, je_opt, mov_type, cost_delta) = if delta_cm < 0 {
        let deduct_cm = -delta_cm;
        let deduct_val = if new_cm == 0 {
            old_val
        } else {
            let num = i128::from(deduct_cm) * i128::from(old_val) + (i128::from(old_cm) / 2);
            ((num / i128::from(old_cm)) as i64).clamp(0, old_val)
        };
        let target_val = old_val - deduct_val;
        let target_avg = if new_cm == 0 {
            existing.purchase_price_per_meter_dzd
        } else {
            calc_mwac_unit_price_per_meter_dzd(new_cm, target_val)
                .map_err(AppError::validation)?
                .as_i64()
        };
        let target_est = if new_cm == 0 || req.mark_as_exact {
            false
        } else {
            existing.is_estimated_stock
        };
        let debit_account = if existing.is_estimated_stock {
            coa::OWNER_CAPITAL
        } else {
            coa::SPOILED_CUT_FABRIC_LOSS
        };
        let je_desc = if existing.is_estimated_stock {
            format!("تسوية ميتراج تقريبي ({}): -{} سم", existing.name, deduct_cm)
        } else {
            format!("تسوية عجز مخزون قماش ({}): -{} سم", existing.name, deduct_cm)
        };
        let je = if deduct_val > 0 {
            Some(
                JournalEntryBuilder::new(
                    JournalEventType::FabricStockAdjustment,
                    je_desc,
                    "FABRIC",
                    Some(fabric_id),
                    admin_user_id,
                    Some(idempotency_key),
                )
                .debit(debit_account, deduct_val, clean_reason)
                .credit(coa::FABRIC_INVENTORY, deduct_val, clean_reason)
                .post(tx)
                .await?,
            )
        } else {
            None
        };
        (
            target_val,
            target_avg,
            target_est,
            je,
            FabricMovementType::AdjustmentOut,
            -deduct_val,
        )
    } else {
        let add_cm = delta_cm;
        let add_cm_i32 = i32::try_from(add_cm)
            .map_err(|_| AppError::validation("فرق التسوية يتجاوز الحد المسموح"))?;
        let pos_cm = PositiveCm::new(add_cm_i32).map_err(AppError::validation)?;
        let unit_price = NonNegativeDzd::new(existing.purchase_price_per_meter_dzd)
            .map_err(AppError::validation)?;
        let add_val = calc_fabric_amount_dzd(pos_cm, unit_price)
            .map_err(AppError::validation)?
            .as_i64();
        let target_val = old_val + add_val;
        let target_avg = calc_mwac_unit_price_per_meter_dzd(new_cm, target_val)
            .map_err(AppError::validation)?
            .as_i64();
        let target_est = if req.mark_as_exact {
            false
        } else {
            existing.is_estimated_stock
        };
        let credit_account = if existing.is_estimated_stock {
            coa::OWNER_CAPITAL
        } else {
            coa::INVENTORY_REVALUATION
        };
        let je_desc = if existing.is_estimated_stock {
            format!("تسوية فائض ميتراج تقريبي ({}): +{} سم", existing.name, add_cm)
        } else {
            format!("تسوية فائض مخزون قماش ({}): +{} سم", existing.name, add_cm)
        };
        let je = if add_val > 0 {
            Some(
                JournalEntryBuilder::new(
                    JournalEventType::FabricStockAdjustment,
                    je_desc,
                    "FABRIC",
                    Some(fabric_id),
                    admin_user_id,
                    Some(idempotency_key),
                )
                .debit(coa::FABRIC_INVENTORY, add_val, clean_reason)
                .credit(credit_account, add_val, clean_reason)
                .post(tx)
                .await?,
            )
        } else {
            None
        };
        (
            target_val,
            target_avg,
            target_est,
            je,
            FabricMovementType::AdjustmentIn,
            add_val,
        )
    };

    let updated: FabricRow = sqlx::query_as(
        r#"
        UPDATE fabrics
        SET available_cm = $2,
            inventory_value_dzd = $3,
            purchase_price_per_meter_dzd = $4,
            is_estimated_stock = $5
        WHERE id = $1
        RETURNING id, sku, name, fabric_group, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm,
                  is_estimated_stock, is_active
        "#,
    )
    .bind(fabric_id)
    .bind(new_cm)
    .bind(new_val)
    .bind(new_avg)
    .bind(new_estimated)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if let Some(je_id) = je_opt {
        sqlx::query(
            r#"
            INSERT INTO fabric_movements (
                fabric_id, movement_type, delta_cm, balance_after_cm,
                cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                reference_type, reference_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC', $1, $8, $9)
            "#,
        )
        .bind(fabric_id)
        .bind(mov_type)
        .bind(delta_cm)
        .bind(new_cm)
        .bind(cost_delta)
        .bind(new_val)
        .bind(new_avg)
        .bind(je_id)
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_STOCK_ADJUSTED",
        "FABRIC",
        Some(fabric_id),
        clean_reason,
        Some(serde_json::json!({
            "available_cm": old_cm,
            "inventory_value_dzd": old_val,
            "is_estimated_stock": existing.is_estimated_stock
        })),
        Some(serde_json::json!({
            "available_cm": new_cm,
            "inventory_value_dzd": new_val,
            "is_estimated_stock": new_estimated,
            "delta_cm": delta_cm,
            "cost_delta_dzd": cost_delta
        })),
    )
    .await?;

    Ok(AdminFabricDto::from(updated))
}

pub async fn update_fabric_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    fabric_id: Uuid,
    req: &UpdateFabricRequest,
) -> Result<AdminFabricDto, AppError> {
    let existing: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, fabric_group, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm,
               is_estimated_stock, is_active
        FROM fabrics
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(fabric_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    // Strict accounting rule: NEVER allow silent purchase_price edits when physical stock exists!
    if let Some(new_p) = req.purchase_price_per_meter_dzd
        && new_p.as_i64() != existing.purchase_price_per_meter_dzd
        && existing.available_cm > 0
    {
        return Err(AppError::Unprocessable {
            code: "FABRIC_PURCHASE_PRICE_LOCKED",
            message: "لا يمكن تعديل سعر الشراء مباشرة أثناء وجود مخزون متوفر؛ استخدم التموين أو إعادة التقييم المحاسبي".to_string(),
        });
    }

    let new_name = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&existing.name)
        .to_string();
    let new_group = req
        .fabric_group
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or(existing.fabric_group.clone());
    let new_color = req.color.clone().or(existing.color.clone());
    let new_supplier = req
        .supplier_note
        .clone()
        .or(existing.supplier_note.clone());
    let new_sale = req
        .sale_price_per_meter_dzd
        .map(|v| v.as_i64())
        .unwrap_or(existing.sale_price_per_meter_dzd);
    let new_purchase = req
        .purchase_price_per_meter_dzd
        .map(|v| v.as_i64())
        .unwrap_or(existing.purchase_price_per_meter_dzd);
    let new_threshold = req
        .low_stock_threshold_cm
        .map(|v| v.as_i64())
        .unwrap_or(existing.low_stock_threshold_cm);
    let new_estimated = req
        .is_estimated_stock
        .unwrap_or(existing.is_estimated_stock);
    let new_active = req.is_active.unwrap_or(existing.is_active);

    let updated: FabricRow = sqlx::query_as(
        r#"
        UPDATE fabrics
        SET name = $2,
            fabric_group = $3,
            color = $4,
            supplier_note = $5,
            purchase_price_per_meter_dzd = $6,
            sale_price_per_meter_dzd = $7,
            low_stock_threshold_cm = $8,
            is_estimated_stock = $9,
            is_active = $10
        WHERE id = $1
        RETURNING id, sku, name, fabric_group, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm,
                  is_estimated_stock, is_active
        "#,
    )
    .bind(fabric_id)
    .bind(&new_name)
    .bind(&new_group)
    .bind(&new_color)
    .bind(&new_supplier)
    .bind(new_purchase)
    .bind(new_sale)
    .bind(new_threshold)
    .bind(new_estimated)
    .bind(new_active)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if new_sale != existing.sale_price_per_meter_dzd
        || new_purchase != existing.purchase_price_per_meter_dzd
    {
        sqlx::query(
            r#"
            INSERT INTO fabric_price_history (
                fabric_id, change_source, old_purchase_price_dzd, new_purchase_price_dzd,
                old_sale_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
            ) VALUES ($1, 'MANUAL_SALE_PRICE_EDIT', $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(fabric_id)
        .bind(existing.purchase_price_per_meter_dzd)
        .bind(new_purchase)
        .bind(existing.sale_price_per_meter_dzd)
        .bind(new_sale)
        .bind(req.reason.as_deref())
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_UPDATED",
        "FABRIC",
        Some(fabric_id),
        req.reason.as_deref(),
        Some(serde_json::json!({
            "sale_price_per_meter_dzd": existing.sale_price_per_meter_dzd,
            "is_active": existing.is_active
        })),
        Some(serde_json::json!({
            "sale_price_per_meter_dzd": updated.sale_price_per_meter_dzd,
            "is_active": updated.is_active
        })),
    )
    .await?;

    Ok(AdminFabricDto::from(updated))
}

pub async fn restock_fabric_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    fabric_id: Uuid,
    req: &RestockFabricRequest,
) -> Result<AdminFabricDto, AppError> {
    let added_cm = req.added_cm.as_i64();
    let total_cost = req.total_cost_dzd.as_i64();

    // Check prior stock before restock so empty estimated rolls transition to exact stock cleanly
    let pre_opt: Option<(i64, bool)> =
        sqlx::query_as("SELECT available_cm, is_estimated_stock FROM fabrics WHERE id = $1 FOR UPDATE")
            .bind(fabric_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
    let (pre_cm, pre_estimated) =
        pre_opt.ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    // Global Lock Order: fabrics (level 4) -> advisory(1010) (level 7)
    let (new_cm, new_val, old_avg, new_avg) =
        lock_and_add_fabric_mwac(tx, fabric_id, added_cm, total_cost).await?;
    if pre_cm == 0 && pre_estimated {
        sqlx::query("UPDATE fabrics SET is_estimated_stock = FALSE WHERE id = $1")
            .bind(fabric_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
    }

    let batch_unit_price = calc_mwac_unit_price_per_meter_dzd(added_cm, total_cost)
        .map_err(AppError::validation)?
        .as_i64()
        .max(1);

    lock_cashbox_advisory(tx).await?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::FabricRestock,
        format!("تموين قماش (+{added_cm} سم بتكلفة {total_cost} دج)"),
        "FABRIC_RESTOCK",
        Some(fabric_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::FABRIC_INVENTORY, total_cost, None)
    .credit(coa::CASHBOX, total_cost, None)
    .post(tx)
    .await?;

    let restock_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO fabric_restocks (
            fabric_id, added_cm, unit_purchase_price_dzd, total_cost_dzd,
            supplier_name, notes, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id
        "#,
    )
    .bind(fabric_id)
    .bind(added_cm)
    .bind(batch_unit_price)
    .bind(total_cost)
    .bind(req.supplier_name.as_deref())
    .bind(req.notes.as_deref())
    .bind(je_id)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO fabric_movements (
            fabric_id, movement_type, delta_cm, balance_after_cm,
            cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
            reference_type, reference_id, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC_RESTOCK', $8, $9, $10)
        "#,
    )
    .bind(fabric_id)
    .bind(FabricMovementType::Restock)
    .bind(added_cm)
    .bind(new_cm)
    .bind(total_cost)
    .bind(new_val)
    .bind(new_avg)
    .bind(restock_id)
    .bind(je_id)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let row: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, fabric_group, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm,
               is_estimated_stock, is_active
        FROM fabrics WHERE id = $1
        "#,
    )
    .bind(fabric_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if old_avg != new_avg {
        sqlx::query(
            r#"
            INSERT INTO fabric_price_history (
                fabric_id, change_source, old_purchase_price_dzd, new_purchase_price_dzd,
                old_sale_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
            ) VALUES ($1, 'RESTOCK_MWAC', $2, $3, $4, $4, 'تحديث المتوسط المرجح عند التموين', $5)
            "#,
        )
        .bind(fabric_id)
        .bind(old_avg)
        .bind(new_avg)
        .bind(row.sale_price_per_meter_dzd)
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    Ok(AdminFabricDto::from(row))
}

pub async fn revalue_fabric_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    fabric_id: Uuid,
    req: &RevalueFabricRequest,
) -> Result<AdminFabricDto, AppError> {
    if req.reason.trim().chars().count() < 3 {
        return Err(AppError::validation(
            "سبب إعادة التقييم مطلوب (3 أحرف على الأقل)",
        ));
    }

    let existing: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, fabric_group, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm,
               is_estimated_stock, is_active
        FROM fabrics WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(fabric_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    if existing.available_cm == 0 {
        return Err(AppError::validation(
            "لا يمكن إعادة تقييم مخزون فارغ (0 سم)",
        ));
    }

    let new_val = req.new_inventory_value_dzd.as_i64();
    let diff = new_val - existing.inventory_value_dzd;
    if diff == 0 {
        return Err(AppError::validation(
            "القيمة الجديدة مطابقة للقيمة الدفترية الحالية",
        ));
    }

    let new_unit = calc_mwac_unit_price_per_meter_dzd(existing.available_cm, new_val)
        .map_err(AppError::validation)?
        .as_i64();

    let mut jb = JournalEntryBuilder::new(
        JournalEventType::InventoryRevaluation,
        format!("إعادة تقييم مخزون ({}): {}", existing.name, req.reason.trim()),
        "FABRIC",
        Some(fabric_id),
        admin_user_id,
        Some(idempotency_key),
    );
    if diff > 0 {
        jb = jb
            .debit(coa::FABRIC_INVENTORY, diff, None)
            .credit(coa::INVENTORY_REVALUATION, diff, None);
    } else {
        jb = jb
            .debit(coa::INVENTORY_REVALUATION, -diff, None)
            .credit(coa::FABRIC_INVENTORY, -diff, None);
    }
    let _je_id = jb.post(tx).await?;

    let updated: FabricRow = sqlx::query_as(
        r#"
        UPDATE fabrics
        SET inventory_value_dzd = $2,
            purchase_price_per_meter_dzd = $3
        WHERE id = $1
        RETURNING id, sku, name, fabric_group, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm,
                  is_estimated_stock, is_active
        "#,
    )
    .bind(fabric_id)
    .bind(new_val)
    .bind(new_unit)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO fabric_price_history (
            fabric_id, change_source, old_purchase_price_dzd, new_purchase_price_dzd,
            old_sale_price_dzd, new_sale_price_dzd, reason, changed_by_user_id
        ) VALUES ($1, 'REVALUATION', $2, $3, $4, $4, $5, $6)
        "#,
    )
    .bind(fabric_id)
    .bind(existing.purchase_price_per_meter_dzd)
    .bind(new_unit)
    .bind(existing.sale_price_per_meter_dzd)
    .bind(req.reason.trim())
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "FABRIC_REVALUED",
        "FABRIC",
        Some(fabric_id),
        Some(req.reason.trim()),
        Some(serde_json::json!({ "inventory_value_dzd": existing.inventory_value_dzd })),
        Some(serde_json::json!({ "inventory_value_dzd": new_val })),
    )
    .await?;

    Ok(AdminFabricDto::from(updated))
}
