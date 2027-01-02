use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::{AdminReadyMadeDto, AdminReadyMadeSaleDto},
    common::{
        CreateOpeningReadyMadeRequest, ProduceReadyMadeRequest, ReturnReadyMadeRequest,
        SellReadyMadeRequest, WriteOffReadyMadeRequest,
    },
    worker::{WorkerReadyMadeDto, WorkerReadyMadeSaleDto},
};
use crate::db::{
    audit::record_audit_log,
    locking::{
        lock_and_deduct_fabrics_mwac, lock_cashbox_advisory, record_deducted_fabric_movements,
    },
};
use crate::domain::{
    roles::{
        DebtSourceType, DebtStatus, FabricMovementType, JournalEventType, PaymentKind,
        ReadyMadeStatus, TailorLedgerType,
    },
    state_machine::can_transition_ready_made,
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::{find_or_create_customer, get_default_tailor_id};

#[derive(Debug, FromRow)]
pub struct ReadyMadeRow {
    pub id: Uuid,
    pub sku: Option<String>,
    pub title: String,
    pub model_style: Option<String>,
    pub size_label: Option<String>,
    pub color: Option<String>,
    pub status: ReadyMadeStatus,
    pub is_opening_stock: bool,
    pub batch_id: Option<Uuid>,
    pub fabric_id: Option<Uuid>,
    pub fabric_name_snapshot: String,
    pub fabric_length_cm: Option<i32>,
    pub fabric_cost_dzd: i64,
    pub fabric_cost_adjustment_dzd: i64,
    pub tailoring_cost_dzd: i64,
    pub atelier_retained_dzd: i64,
    pub unit_cost_dzd: i64,
    pub suggested_sale_price_dzd: Option<i64>,
    pub created_at: DateTime<Utc>,
}

impl From<ReadyMadeRow> for WorkerReadyMadeDto {
    fn from(r: ReadyMadeRow) -> Self {
        Self {
            id: r.id,
            sku: r.sku,
            title: r.title,
            model_style: r.model_style,
            size_label: r.size_label,
            color: r.color,
            status: r.status,
            fabric_id: r.fabric_id,
            fabric_name: r.fabric_name_snapshot,
            fabric_length_cm: r.fabric_length_cm,
            suggested_sale_price_dzd: r.suggested_sale_price_dzd,
            created_at: r.created_at,
        }
    }
}

impl From<ReadyMadeRow> for AdminReadyMadeDto {
    fn from(r: ReadyMadeRow) -> Self {
        Self {
            id: r.id,
            sku: r.sku,
            title: r.title,
            size_label: r.size_label,
            color: r.color,
            status: r.status,
            is_opening_stock: r.is_opening_stock,
            batch_id: r.batch_id,
            model_style: r.model_style,
            fabric_id: r.fabric_id,
            fabric_name: r.fabric_name_snapshot,
            fabric_length_cm: r.fabric_length_cm,
            fabric_cost_dzd: r.fabric_cost_dzd,
            fabric_cost_adjustment_dzd: r.fabric_cost_adjustment_dzd,
            tailoring_cost_dzd: r.tailoring_cost_dzd,
            atelier_retained_dzd: r.atelier_retained_dzd,
            unit_cost_dzd: r.unit_cost_dzd,
            suggested_sale_price_dzd: r.suggested_sale_price_dzd,
            created_at: r.created_at,
        }
    }
}

pub async fn list_ready_made_rows(
    pool: &PgPool,
    status: Option<ReadyMadeStatus>,
) -> Result<Vec<ReadyMadeRow>, AppError> {
    let rows = sqlx::query_as(
        r#"
        SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
               fabric_id, fabric_name_snapshot, fabric_length_cm,
               fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
               suggested_sale_price_dzd, created_at
        FROM ready_made_abayas
        WHERE ($1::ready_made_status IS NULL OR status = $1)
        ORDER BY created_at DESC
        "#,
    )
    .bind(status)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(rows)
}

/// Case 4a (`READY_MADE_PRODUCED`): Stock Transformation from fabric stock -> Ready-Made Abaya.
/// Deducts fabric via Zero-Drift MWAC and accrues tailor payable (`Dr 1220 / Cr 1210, Cr 2200`).
pub async fn produce_ready_made_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    req: &ProduceReadyMadeRequest,
) -> Result<ReadyMadeRow, AppError> {
    let clean_title = req.title.trim();
    if clean_title.chars().count() < 2 {
        return Err(AppError::validation("عنوان العباية الجاهزة مطلوب"));
    }

    let tailor_id = get_default_tailor_id(tx).await?;
    let deducted = lock_and_deduct_fabrics_mwac(tx, &[(req.fabric_id, req.length_cm)]).await?;
    let line = &deducted[0];

    let fabric_cost = line.fabric_cogs_dzd.as_i64();
    let tailoring_cost = req.tailoring_cost_dzd.as_i64();
    let unit_cost = fabric_cost
        .checked_add(tailoring_cost)
        .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى للتكلفة"))?;

    if unit_cost <= 0 {
        return Err(AppError::validation(
            "تكلفة إنتاج العباية الجاهزة يجب أن تكون أكبر من الصفر",
        ));
    }

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeProduced,
        format!("تحويل قماش إلى عباية جاهزة: {clean_title}"),
        "READY_MADE",
        None,
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::READY_MADE_INVENTORY, unit_cost, None)
    .credit(coa::FABRIC_INVENTORY, fabric_cost, None)
    .credit(coa::TAILOR_PAYABLE, tailoring_cost, None)
    .post(tx)
    .await?;

    let row: ReadyMadeRow = sqlx::query_as(
        r#"
        INSERT INTO ready_made_abayas (
            title, size_label, color, status,
            fabric_id, fabric_name_snapshot, fabric_length_cm,
            fabric_purchase_price_snapshot_dzd, fabric_cost_dzd,
            tailor_id, tailoring_cost_dzd, suggested_sale_price_dzd,
            production_journal_entry_id, created_by_user_id
        )
        VALUES ($1, $2, $3, 'IN_STOCK', $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        RETURNING id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                  fabric_id, fabric_name_snapshot, fabric_length_cm,
                  fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                  suggested_sale_price_dzd, created_at
        "#,
    )
    .bind(clean_title)
    .bind(req.size_label.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.color.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(line.fabric_id)
    .bind(&line.fabric_name)
    .bind(line.length_cm.as_i32())
    .bind(line.purchase_price_per_meter_dzd.as_i64())
    .bind(fabric_cost)
    .bind(tailor_id)
    .bind(tailoring_cost)
    .bind(req.suggested_sale_price_dzd.map(|v| v.as_i64()))
    .bind(je_id)
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_deducted_fabric_movements(
        tx,
        &deducted,
        FabricMovementType::ReadyMadeProduction,
        "READY_MADE",
        Some(row.id),
        je_id,
        actor_user_id,
    )
    .await?;

    if tailoring_cost > 0 {
        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (
                tailor_id, entry_type, amount_dzd, ready_made_abaya_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::ReadyMadeAccrual)
        .bind(tailoring_cost)
        .bind(row.id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "READY_MADE_PRODUCED",
        "READY_MADE",
        Some(row.id),
        None,
        None,
        Some(serde_json::json!({
            "title": row.title,
            "fabric_cost_dzd": fabric_cost,
            "tailoring_cost_dzd": tailoring_cost,
            "unit_cost_dzd": unit_cost
        })),
    )
    .await?;

    Ok(row)
}

pub struct ReadyMadeSaleResult {
    pub sale_id: Uuid,
    pub sale_number: i64,
    pub ready_made_abaya_id: Uuid,
    pub unit_cost_snapshot_dzd: i64,
    pub agreed_sale_price_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub created_at: DateTime<Utc>,
}

impl ReadyMadeSaleResult {
    pub fn into_worker_dto(self) -> WorkerReadyMadeSaleDto {
        WorkerReadyMadeSaleDto {
            sale_id: self.sale_id,
            sale_number: self.sale_number,
            ready_made_abaya_id: self.ready_made_abaya_id,
            agreed_sale_price_dzd: self.agreed_sale_price_dzd,
            cash_paid_dzd: self.cash_paid_dzd,
            debt_created_dzd: self.debt_created_dzd,
            created_at: self.created_at,
        }
    }

    pub fn into_admin_dto(self) -> AdminReadyMadeSaleDto {
        AdminReadyMadeSaleDto {
            sale_id: self.sale_id,
            sale_number: self.sale_number,
            ready_made_abaya_id: self.ready_made_abaya_id,
            unit_cost_snapshot_dzd: self.unit_cost_snapshot_dzd,
            agreed_sale_price_dzd: self.agreed_sale_price_dzd,
            cash_paid_dzd: self.cash_paid_dzd,
            debt_created_dzd: self.debt_created_dzd,
            realized_profit_dzd: self.agreed_sale_price_dzd - self.unit_cost_snapshot_dzd,
            created_at: self.created_at,
        }
    }
}

/// Case 4b (`READY_MADE_SOLD`): Sells an `IN_STOCK` Ready-Made Abaya at any negotiated price,
/// recognizing exact profit or loss (`agreed_sale_price_dzd - unit_cost_dzd`).
pub async fn sell_ready_made_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    abaya_id: Uuid,
    req: &SellReadyMadeRequest,
) -> Result<ReadyMadeSaleResult, AppError> {
    let allow_credit: bool =
        sqlx::query_scalar("SELECT allow_credit_on_ready_made FROM shop_settings WHERE id = 1")
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

    let agreed = req.agreed_sale_price_dzd.as_i64();
    let cash = req.cash_paid_dzd.as_i64();
    let debt = req.debt_created_dzd.as_i64();

    if cash + debt != agreed {
        return Err(AppError::validation(format!(
            "مجموع المقبوض ({cash}) + الدين ({debt}) يجب أن يساوي سعر البيع المتفق عليه ({agreed} دج)"
        )));
    }
    if debt > 0 && !allow_credit {
        return Err(AppError::Unprocessable {
            code: "CREDIT_NOT_ALLOWED",
            message: "البيع بالكريدي غير مفعّل للعبايات الجاهزة في الإعدادات".to_string(),
        });
    }

    // Global Lock Order Level 3: lock ready_made_abayas FOR UPDATE
    let abaya: ReadyMadeRow = sqlx::query_as(
        r#"
        SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
               fabric_id, fabric_name_snapshot, fabric_length_cm,
               fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
               suggested_sale_price_dzd, created_at
        FROM ready_made_abayas
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(abaya_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("العباية الجاهزة غير موجودة".to_string()))?;

    if !can_transition_ready_made(abaya.status, ReadyMadeStatus::Sold) {
        return Err(AppError::invalid_transition(
            "هذه العباية الجاهزة غير متاحة للبيع حالياً",
        ));
    }

    let customer_id = if debt > 0 {
        let name = req
            .customer_name
            .as_deref()
            .ok_or_else(|| AppError::validation("اسم الزبون إجباري عند البيع بالكريدي"))?;
        let (cid, _, _) = find_or_create_customer(tx, name, req.customer_phone.as_deref()).await?;
        Some(cid)
    } else if let Some(name) = req.customer_name.as_deref().filter(|s| !s.trim().is_empty()) {
        let (cid, _, _) = find_or_create_customer(tx, name, req.customer_phone.as_deref()).await?;
        Some(cid)
    } else {
        None
    };

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeSold,
        format!("بيع عباية جاهزة: {} ({agreed} دج)", abaya.title),
        "READY_MADE",
        Some(abaya.id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, cash, None)
    .debit(coa::ACCOUNTS_RECEIVABLE, debt, None)
    .credit(coa::READY_MADE_SALES_REV, agreed, None)
    .debit(coa::READY_MADE_COGS, abaya.unit_cost_dzd, None)
    .credit(coa::READY_MADE_INVENTORY, abaya.unit_cost_dzd, None)
    .post(tx)
    .await?;

    sqlx::query("UPDATE ready_made_abayas SET status = 'SOLD' WHERE id = $1")
        .bind(abaya.id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

    let (sale_id, sale_number, created_at): (Uuid, i64, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO ready_made_sales (
            ready_made_abaya_id, customer_id, unit_cost_snapshot_dzd, suggested_price_snapshot_dzd,
            agreed_sale_price_dzd, cash_paid_dzd, debt_created_dzd, sale_journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id, sale_number, created_at
        "#,
    )
    .bind(abaya.id)
    .bind(customer_id)
    .bind(abaya.unit_cost_dzd)
    .bind(abaya.suggested_sale_price_dzd)
    .bind(agreed)
    .bind(cash)
    .bind(debt)
    .bind(je_id)
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if cash > 0 {
        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, ready_made_sale_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, 'IN', $2, $3, $4, $5)
            "#,
        )
        .bind(PaymentKind::ReadyMadePayment)
        .bind(cash)
        .bind(sale_id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    if debt > 0
        && let Some(cid) = customer_id
    {
        sqlx::query(
            r#"
            INSERT INTO customer_debts (
                customer_id, source_type, source_id, original_amount_dzd, status, due_date, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(cid)
        .bind(DebtSourceType::ReadyMadeSale)
        .bind(sale_id)
        .bind(debt)
        .bind(DebtStatus::Open)
        .bind(req.debt_due_date)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "READY_MADE_SOLD",
        "READY_MADE",
        Some(abaya.id),
        None,
        None,
        Some(serde_json::json!({
            "sale_id": sale_id,
            "agreed_sale_price_dzd": agreed,
            "cash_paid_dzd": cash,
            "debt_created_dzd": debt
        })),
    )
    .await?;

    Ok(ReadyMadeSaleResult {
        sale_id,
        sale_number,
        ready_made_abaya_id: abaya.id,
        unit_cost_snapshot_dzd: abaya.unit_cost_dzd,
        agreed_sale_price_dzd: agreed,
        cash_paid_dzd: cash,
        debt_created_dzd: debt,
        created_at,
    })
}

#[derive(Debug, FromRow)]
struct ActiveRmSaleRow {
    id: Uuid,
    unit_cost_snapshot_dzd: i64,
    agreed_sale_price_dzd: i64,
    cash_paid_dzd: i64,
}

#[derive(Debug, FromRow)]
struct RmDebtRow {
    id: Uuid,
    paid_amount_dzd: i64,
    written_off_amount_dzd: i64,
    remaining_amount_dzd: i64,
}

/// Returns a sold Ready-Made Abaya (`SOLD -> IN_STOCK | DAMAGED`).
/// Properly handles cash refund (initial + debt repayments), open debt cancellation,
/// AND previously written-off bad debt recovery (`Cr 5050`) — closing ATK-06!
pub async fn return_ready_made_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    abaya_id: Uuid,
    req: &ReturnReadyMadeRequest,
) -> Result<ReadyMadeRow, AppError> {
    if !matches!(
        req.return_condition,
        ReadyMadeStatus::InStock | ReadyMadeStatus::Damaged
    ) {
        return Err(AppError::validation(
            "حالة الإرجاع يجب أن تكون IN_STOCK (سليمة) أو DAMAGED (تالفة)",
        ));
    }
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation("سبب الإرجاع مطلوب (3 أحرف على الأقل)"));
    }

    // Lock ready_made_abayas (Level 3)
    let abaya: ReadyMadeRow = sqlx::query_as(
        r#"
        SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
               fabric_id, fabric_name_snapshot, fabric_length_cm,
               fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
               suggested_sale_price_dzd, created_at
        FROM ready_made_abayas
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(abaya_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("العباية الجاهزة غير موجودة".to_string()))?;

    if !can_transition_ready_made(abaya.status, req.return_condition)
        || abaya.status != ReadyMadeStatus::Sold
    {
        return Err(AppError::invalid_transition(
            "يمكن إرجاع العباية الجاهزة المباعة فقط",
        ));
    }

    let sale: ActiveRmSaleRow = sqlx::query_as(
        r#"
        SELECT id, unit_cost_snapshot_dzd, agreed_sale_price_dzd, cash_paid_dzd
        FROM ready_made_sales
        WHERE ready_made_abaya_id = $1 AND is_returned = FALSE
        FOR UPDATE
        "#,
    )
    .bind(abaya_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("سجل بيع العباية النشط غير موجود".to_string()))?;

    // Lock associated customer_debt if any (Level 5)
    let debt_opt: Option<RmDebtRow> = sqlx::query_as(
        r#"
        SELECT id, paid_amount_dzd, written_off_amount_dzd, remaining_amount_dzd
        FROM customer_debts
        WHERE source_type = 'READY_MADE_SALE' AND source_id = $1
        FOR UPDATE
        "#,
    )
    .bind(sale.id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (total_cash_refund, unpaid_open_debt, prev_written_off_debt) = match &debt_opt {
        Some(d) => (
            sale.cash_paid_dzd + d.paid_amount_dzd,
            d.remaining_amount_dzd,
            d.written_off_amount_dzd,
        ),
        None => (sale.cash_paid_dzd, 0, 0),
    };

    debug_assert_eq!(
        total_cash_refund + unpaid_open_debt + prev_written_off_debt,
        sale.agreed_sale_price_dzd
    );

    if total_cash_refund > 0 {
        // Global Lock Order Level 7: advisory(1010)
        lock_cashbox_advisory(tx).await?;
    }

    let is_damaged = req.return_condition == ReadyMadeStatus::Damaged;
    let inv_or_loss_acc = if is_damaged {
        coa::DAMAGED_READY_MADE_LOSS
    } else {
        coa::READY_MADE_INVENTORY
    };

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeReturned,
        format!("إرجاع عباية جاهزة: {} ({clean_reason})", abaya.title),
        "READY_MADE_SALE",
        Some(sale.id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::READY_MADE_SALES_RETURNS, sale.agreed_sale_price_dzd, None)
    .credit(coa::CASHBOX, total_cash_refund, None)
    .credit(coa::ACCOUNTS_RECEIVABLE, unpaid_open_debt, None)
    .credit(coa::BAD_DEBT_WRITEOFF, prev_written_off_debt, None)
    .debit(inv_or_loss_acc, sale.unit_cost_snapshot_dzd, None)
    .credit(coa::READY_MADE_COGS, sale.unit_cost_snapshot_dzd, None)
    .post(tx)
    .await?;

    if let Some(d) = &debt_opt
        && d.remaining_amount_dzd > 0
    {
        sqlx::query(
            r#"
            UPDATE customer_debts
            SET cancelled_amount_dzd = cancelled_amount_dzd + $2,
                status = 'CANCELLED',
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(d.id)
        .bind(d.remaining_amount_dzd)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    sqlx::query(
        r#"
        UPDATE ready_made_sales
        SET is_returned = TRUE,
            returned_at = NOW(),
            returned_by_user_id = $2,
            return_reason = $3,
            return_refund_dzd = $4,
            return_item_damaged = $5,
            return_journal_entry_id = $6
        WHERE id = $1
        "#,
    )
    .bind(sale.id)
    .bind(actor_user_id)
    .bind(clean_reason)
    .bind(total_cash_refund)
    .bind(is_damaged)
    .bind(je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let updated: ReadyMadeRow = if is_damaged {
        sqlx::query_as(
            r#"
            UPDATE ready_made_abayas
            SET status = 'DAMAGED',
                damaged_at = NOW(),
                damaged_by_user_id = $2,
                damaged_reason = $3,
                damage_journal_entry_id = $4
            WHERE id = $1
            RETURNING id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                      fabric_id, fabric_name_snapshot, fabric_length_cm,
                      fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                      suggested_sale_price_dzd, created_at
            "#,
        )
        .bind(abaya_id)
        .bind(actor_user_id)
        .bind(clean_reason)
        .bind(je_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?
    } else {
        sqlx::query_as(
            r#"
            UPDATE ready_made_abayas
            SET status = 'IN_STOCK'
            WHERE id = $1
            RETURNING id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                      fabric_id, fabric_name_snapshot, fabric_length_cm,
                      fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                      suggested_sale_price_dzd, created_at
            "#,
        )
        .bind(abaya_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?
    };

    if total_cash_refund > 0 {
        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, ready_made_sale_id, journal_entry_id, notes, created_by_user_id
            ) VALUES ($1, 'OUT', $2, $3, $4, $5, $6)
            "#,
        )
        .bind(PaymentKind::ReadyMadeRefund)
        .bind(total_cash_refund)
        .bind(sale.id)
        .bind(je_id)
        .bind(clean_reason)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "READY_MADE_RETURNED",
        "READY_MADE",
        Some(abaya_id),
        Some(clean_reason),
        Some(serde_json::json!({ "status": "SOLD" })),
        Some(serde_json::json!({
            "status": updated.status,
            "cash_refunded_dzd": total_cash_refund,
            "open_debt_cancelled_dzd": unpaid_open_debt,
            "written_off_recovered_dzd": prev_written_off_debt
        })),
    )
    .await?;

    Ok(updated)
}

/// Admin-only write-off of an `IN_STOCK` Ready-Made Abaya (`IN_STOCK -> DAMAGED`: `Dr 5040 / Cr 1220`).
pub async fn write_off_ready_made_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    abaya_id: Uuid,
    req: &WriteOffReadyMadeRequest,
) -> Result<ReadyMadeRow, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation("سبب إتلاف العباية مطلوب (3 أحرف على الأقل)"));
    }

    let abaya: ReadyMadeRow = sqlx::query_as(
        r#"
        SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
               fabric_id, fabric_name_snapshot, fabric_length_cm,
               fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
               suggested_sale_price_dzd, created_at
        FROM ready_made_abayas
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(abaya_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("العباية الجاهزة غير موجودة".to_string()))?;

    if abaya.status != ReadyMadeStatus::InStock {
        return Err(AppError::invalid_transition(
            "يمكن تسجيل التلف للعبايات الموجودة في المخزون فقط (IN_STOCK)",
        ));
    }

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeDamaged,
        format!("شطب عباية جاهزة تالفة: {} ({clean_reason})", abaya.title),
        "READY_MADE",
        Some(abaya.id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::DAMAGED_READY_MADE_LOSS, abaya.unit_cost_dzd, None)
    .credit(coa::READY_MADE_INVENTORY, abaya.unit_cost_dzd, None)
    .post(tx)
    .await?;

    let updated: ReadyMadeRow = sqlx::query_as(
        r#"
        UPDATE ready_made_abayas
        SET status = 'DAMAGED',
            damaged_at = NOW(),
            damaged_by_user_id = $2,
            damaged_reason = $3,
            damage_journal_entry_id = $4
        WHERE id = $1
        RETURNING id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                  fabric_id, fabric_name_snapshot, fabric_length_cm,
                  fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                  suggested_sale_price_dzd, created_at
        "#,
    )
    .bind(abaya_id)
    .bind(admin_user_id)
    .bind(clean_reason)
    .bind(je_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "READY_MADE_WRITTEN_OFF",
        "READY_MADE",
        Some(abaya_id),
        Some(clean_reason),
        Some(serde_json::json!({ "status": "IN_STOCK" })),
        Some(serde_json::json!({ "status": "DAMAGED", "unit_cost_dzd": abaya.unit_cost_dzd })),
    )
    .await?;

    Ok(updated)
}

/// Day-0 Opening Stock entry for pre-existing Ready-Made Abayas already hanging in the shop.
/// - Posts `Dr 1220 READY_MADE_INVENTORY / Cr 3000 OWNER_CAPITAL` for `unit_cost_dzd * quantity`.
/// - Does NOT deduct Fabric Inventory (`1210`), does NOT touch Cashbox (`1010`), and does NOT
///   create any Tailor Payable (`2200`).
pub async fn create_opening_ready_made_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateOpeningReadyMadeRequest,
) -> Result<Vec<ReadyMadeRow>, AppError> {
    let clean_title = req.title.trim();
    if clean_title.chars().count() < 2 {
        return Err(AppError::validation("اسم/موديل العباية الجاهزة مطلوب"));
    }
    if !(1..=200).contains(&req.quantity) {
        return Err(AppError::validation(
            "الكمية يجب أن تكون بين 1 و 200 قطعة في الدفعة الواحدة",
        ));
    }

    let unit_cost = req.unit_cost_dzd.as_i64();
    let total_cost = unit_cost
        .checked_mul(i64::from(req.quantity))
        .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى لقيمة المخزون"))?;

    let tailor_id = get_default_tailor_id(tx).await?;
    let fabric_label = req
        .fabric_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("مخزون افتتاحي");

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OpeningReadyMade,
        format!(
            "رصيد افتتاحي عبايات جاهزة: {clean_title} (×{})",
            req.quantity
        ),
        "OPENING_READY_MADE",
        None,
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::READY_MADE_INVENTORY, total_cost, None)
    .credit(coa::OWNER_CAPITAL, total_cost, None)
    .post(tx)
    .await?;

    let mut created = Vec::with_capacity(usize::try_from(req.quantity).unwrap_or(1));
    for _ in 0..req.quantity {
        let row: ReadyMadeRow = sqlx::query_as(
            r#"
            INSERT INTO ready_made_abayas (
                title, size_label, color, status, is_opening_stock,
                fabric_id, fabric_name_snapshot, fabric_length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_cost_dzd,
                tailor_id, tailoring_cost_dzd, atelier_retained_dzd, suggested_sale_price_dzd,
                production_journal_entry_id, created_by_user_id
            )
            VALUES ($1, $2, $3, 'IN_STOCK', TRUE, NULL, $4, NULL, 0, $5, $6, 0, 0, $7, $8, $9)
            RETURNING id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                      fabric_id, fabric_name_snapshot, fabric_length_cm,
                      fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                      suggested_sale_price_dzd, created_at
            "#,
        )
        .bind(clean_title)
        .bind(req.size_label.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(req.color.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(fabric_label)
        .bind(unit_cost)
        .bind(tailor_id)
        .bind(req.suggested_sale_price_dzd.map(|v| v.as_i64()))
        .bind(je_id)
        .bind(admin_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        created.push(row);
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "OPENING_READY_MADE_CREATED",
        "READY_MADE",
        created.first().map(|r| r.id),
        None,
        None,
        Some(serde_json::json!({
            "title": clean_title,
            "quantity": req.quantity,
            "unit_cost_dzd": unit_cost,
            "total_cost_dzd": total_cost,
            "journal_entry_id": je_id
        })),
    )
    .await?;

    Ok(created)
}
