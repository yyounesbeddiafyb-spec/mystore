use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::AdminFabricDto,
    common::{
        CreateFabricRequest, RestockFabricRequest, RevalueFabricRequest, UpdateFabricRequest,
    },
    worker::WorkerFabricDto,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_and_add_fabric_mwac, lock_cashbox_advisory},
};
use crate::domain::{
    measurements::PositiveCm,
    pricing::{calc_fabric_amount_dzd, calc_mwac_unit_price_per_meter_dzd},
    roles::{FabricMovementType, JournalEventType},
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};

#[derive(Debug, FromRow)]
struct FabricRow {
    id: Uuid,
    sku: Option<String>,
    name: String,
    color: Option<String>,
    supplier_note: Option<String>,
    purchase_price_per_meter_dzd: i64,
    sale_price_per_meter_dzd: i64,
    available_cm: i64,
    inventory_value_dzd: i64,
    low_stock_threshold_cm: i64,
    is_active: bool,
}

impl From<FabricRow> for WorkerFabricDto {
    fn from(r: FabricRow) -> Self {
        let is_low_stock = r.available_cm <= r.low_stock_threshold_cm;
        Self {
            id: r.id,
            sku: r.sku,
            name: r.name,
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
            color: r.color,
            supplier_note: r.supplier_note,
            purchase_price_per_meter_dzd: r.purchase_price_per_meter_dzd,
            sale_price_per_meter_dzd: r.sale_price_per_meter_dzd,
            available_cm: r.available_cm,
            inventory_value_dzd: r.inventory_value_dzd,
            low_stock_threshold_cm: r.low_stock_threshold_cm,
            is_low_stock,
            is_active: r.is_active,
        }
    }
}

pub async fn list_fabrics_worker(pool: &PgPool) -> Result<Vec<WorkerFabricDto>, AppError> {
    let rows: Vec<FabricRow> = sqlx::query_as(
        r#"
        SELECT id, sku, name, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
        FROM fabrics
        WHERE is_active = TRUE
        ORDER BY name ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(WorkerFabricDto::from).collect())
}

pub async fn list_fabrics_admin(pool: &PgPool) -> Result<Vec<AdminFabricDto>, AppError> {
    let rows: Vec<FabricRow> = sqlx::query_as(
        r#"
        SELECT id, sku, name, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
        FROM fabrics
        ORDER BY is_active DESC, name ASC
        "#,
    )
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
        return Err(AppError::validation("اسم القماش يجب أن يحتوي على حرفين على الأقل"));
    }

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

    let low_threshold = req
        .low_stock_threshold_cm
        .map(|v| v.as_i64())
        .unwrap_or(500);

    let row: FabricRow = sqlx::query_as(
        r#"
        INSERT INTO fabrics (
            sku, name, color, supplier_note,
            purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
            available_cm, inventory_value_dzd, low_stock_threshold_cm
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id, sku, name, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
        "#,
    )
    .bind(req.sku.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(clean_name)
    .bind(req.color.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.supplier_note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.purchase_price_per_meter_dzd.as_i64())
    .bind(req.sale_price_per_meter_dzd.as_i64())
    .bind(initial_cm)
    .bind(initial_val)
    .bind(low_threshold)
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
            "purchase_price_per_meter_dzd": row.purchase_price_per_meter_dzd,
            "sale_price_per_meter_dzd": row.sale_price_per_meter_dzd,
            "available_cm": row.available_cm,
            "inventory_value_dzd": row.inventory_value_dzd
        })),
    )
    .await?;

    Ok(AdminFabricDto::from(row))
}

pub async fn update_fabric_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    fabric_id: Uuid,
    req: &UpdateFabricRequest,
) -> Result<AdminFabricDto, AppError> {
    let existing: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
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
    let new_active = req.is_active.unwrap_or(existing.is_active);

    let updated: FabricRow = sqlx::query_as(
        r#"
        UPDATE fabrics
        SET name = $2,
            color = $3,
            supplier_note = $4,
            purchase_price_per_meter_dzd = $5,
            sale_price_per_meter_dzd = $6,
            low_stock_threshold_cm = $7,
            is_active = $8
        WHERE id = $1
        RETURNING id, sku, name, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
        "#,
    )
    .bind(fabric_id)
    .bind(&new_name)
    .bind(&new_color)
    .bind(&new_supplier)
    .bind(new_purchase)
    .bind(new_sale)
    .bind(new_threshold)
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

    // Global Lock Order: fabrics (level 4) -> advisory(1010) (level 7)
    let (new_cm, new_val, old_avg, new_avg) =
        lock_and_add_fabric_mwac(tx, fabric_id, added_cm, total_cost).await?;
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
        SELECT id, sku, name, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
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
        return Err(AppError::validation("سبب إعادة التقييم مطلوب (3 أحرف على الأقل)"));
    }

    let existing: FabricRow = sqlx::query_as(
        r#"
        SELECT id, sku, name, color, supplier_note,
               purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
        FROM fabrics WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(fabric_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    if existing.available_cm == 0 {
        return Err(AppError::validation("لا يمكن إعادة تقييم مخزون فارغ (0 سم)"));
    }

    let new_val = req.new_inventory_value_dzd.as_i64();
    let diff = new_val - existing.inventory_value_dzd;
    if diff == 0 {
        return Err(AppError::validation("القيمة الجديدة مطابقة للقيمة الدفترية الحالية"));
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
        RETURNING id, sku, name, color, supplier_note,
                  purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
                  available_cm, inventory_value_dzd, low_stock_threshold_cm, is_active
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
