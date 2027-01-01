use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::phase3::{
    CustomerDebtDto, DebtsQuery, RepayDebtRequest, WriteOffDebtRequest,
};
use crate::db::audit::record_audit_log;
use crate::domain::{
    roles::{DebtSourceType, DebtStatus, JournalEventType, PaymentKind},
    state_machine::can_transition_debt,
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};

#[derive(Debug, FromRow)]
struct DebtListRow {
    id: Uuid,
    customer_id: Uuid,
    customer_name: String,
    customer_phone: Option<String>,
    source_type: DebtSourceType,
    source_id: Uuid,
    original_amount_dzd: i64,
    paid_amount_dzd: i64,
    written_off_amount_dzd: i64,
    cancelled_amount_dzd: i64,
    remaining_amount_dzd: i64,
    status: DebtStatus,
    due_date: Option<NaiveDate>,
    created_at: DateTime<Utc>,
}

impl From<DebtListRow> for CustomerDebtDto {
    fn from(r: DebtListRow) -> Self {
        Self {
            id: r.id,
            customer_id: r.customer_id,
            customer_name: r.customer_name,
            customer_phone: r.customer_phone,
            source_type: r.source_type,
            source_id: r.source_id,
            original_amount_dzd: r.original_amount_dzd,
            paid_amount_dzd: r.paid_amount_dzd,
            written_off_amount_dzd: r.written_off_amount_dzd,
            cancelled_amount_dzd: r.cancelled_amount_dzd,
            remaining_amount_dzd: r.remaining_amount_dzd,
            status: r.status,
            due_date: r.due_date,
            created_at: r.created_at,
        }
    }
}

pub async fn list_debts(pool: &PgPool, q: &DebtsQuery) -> Result<Vec<CustomerDebtDto>, AppError> {
    let search = q
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let rows: Vec<DebtListRow> = sqlx::query_as(
        r#"
        SELECT d.id, d.customer_id, c.full_name AS customer_name, c.phone AS customer_phone,
               d.source_type, d.source_id, d.original_amount_dzd, d.paid_amount_dzd,
               d.written_off_amount_dzd, d.cancelled_amount_dzd, d.remaining_amount_dzd,
               d.status, d.due_date, d.created_at
        FROM customer_debts d
        JOIN customers c ON c.id = d.customer_id
        WHERE ($1::debt_status IS NULL OR d.status = $1)
          AND ($2::TEXT IS NULL OR c.full_name ILIKE $2 OR COALESCE(c.phone, '') ILIKE $2)
        ORDER BY d.created_at DESC
        LIMIT 200
        "#,
    )
    .bind(q.status)
    .bind(&search)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(CustomerDebtDto::from).collect())
}

async fn fetch_debt_dto_tx(
    tx: &mut Transaction<'_, Postgres>,
    debt_id: Uuid,
) -> Result<CustomerDebtDto, AppError> {
    let row: DebtListRow = sqlx::query_as(
        r#"
        SELECT d.id, d.customer_id, c.full_name AS customer_name, c.phone AS customer_phone,
               d.source_type, d.source_id, d.original_amount_dzd, d.paid_amount_dzd,
               d.written_off_amount_dzd, d.cancelled_amount_dzd, d.remaining_amount_dzd,
               d.status, d.due_date, d.created_at
        FROM customer_debts d
        JOIN customers c ON c.id = d.customer_id
        WHERE d.id = $1
        "#,
    )
    .bind(debt_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(CustomerDebtDto::from(row))
}

#[derive(Debug, FromRow)]
struct LockedDebtRow {
    id: Uuid,
    original_amount_dzd: i64,
    paid_amount_dzd: i64,
    remaining_amount_dzd: i64,
    status: DebtStatus,
}

/// Records a customer debt repayment (`Dr 1010 Cashbox / Cr 1100 AR`) — NO duplicate revenue!
pub async fn repay_debt_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    debt_id: Uuid,
    req: &RepayDebtRequest,
) -> Result<CustomerDebtDto, AppError> {
    // Global Lock Order Level 5: customer_debts FOR UPDATE
    let debt: LockedDebtRow = sqlx::query_as(
        r#"
        SELECT id, original_amount_dzd, paid_amount_dzd, remaining_amount_dzd, status
        FROM customer_debts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(debt_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("سجل الدين غير موجود".to_string()))?;

    let paid = req.paid_dzd.as_i64();
    if paid > debt.remaining_amount_dzd {
        return Err(AppError::validation(format!(
            "مبلغ السداد ({paid} دج) يتجاوز الرصيد المتبقي من الدين ({} دج)",
            debt.remaining_amount_dzd
        )));
    }

    let new_paid = debt.paid_amount_dzd + paid;
    let next_status = if new_paid == debt.original_amount_dzd {
        DebtStatus::Paid
    } else {
        DebtStatus::PartiallyPaid
    };

    if !can_transition_debt(debt.status, next_status) {
        return Err(AppError::invalid_transition(
            "هذا الدين مغلق مسبقاً ولا يمكن تسجيل دفعة جديدة عليه",
        ));
    }

    let je_id = JournalEntryBuilder::new(
        JournalEventType::DebtRepayment,
        format!("سداد دين زبون ({paid} دج)"),
        "CUSTOMER_DEBT",
        Some(debt.id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, paid, req.notes.as_deref())
    .credit(coa::ACCOUNTS_RECEIVABLE, paid, None)
    .post(tx)
    .await?;

    sqlx::query(
        "UPDATE customer_debts SET paid_amount_dzd = $2, status = $3, updated_at = NOW() WHERE id = $1",
    )
    .bind(debt.id)
    .bind(new_paid)
    .bind(next_status)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO payment_records (
            payment_kind, direction, amount_dzd, debt_id, journal_entry_id, notes, created_by_user_id
        ) VALUES ($1, 'IN', $2, $3, $4, $5, $6)
        "#,
    )
    .bind(PaymentKind::DebtRepayment)
    .bind(paid)
    .bind(debt.id)
    .bind(je_id)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "DEBT_REPAID",
        "CUSTOMER_DEBT",
        Some(debt.id),
        req.notes.as_deref(),
        Some(serde_json::json!({ "status": debt.status, "paid_amount_dzd": debt.paid_amount_dzd })),
        Some(serde_json::json!({ "status": next_status, "paid_amount_dzd": new_paid })),
    )
    .await?;

    fetch_debt_dto_tx(tx, debt.id).await
}

/// Admin-only bad debt write-off (`Dr 5050 Bad Debt Expense / Cr 1100 AR`).
pub async fn write_off_debt_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    debt_id: Uuid,
    req: &WriteOffDebtRequest,
) -> Result<CustomerDebtDto, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation(
            "سبب إعدام الدين إجباري (3 أحرف على الأقل)",
        ));
    }

    let debt: LockedDebtRow = sqlx::query_as(
        r#"
        SELECT id, original_amount_dzd, paid_amount_dzd, remaining_amount_dzd, status
        FROM customer_debts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(debt_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("سجل الدين غير موجود".to_string()))?;

    if !can_transition_debt(debt.status, DebtStatus::WrittenOff) || debt.remaining_amount_dzd <= 0 {
        return Err(AppError::invalid_transition(
            "لا يمكن إعدام دين مغلق أو مسدّد بالكامل",
        ));
    }

    let remaining = debt.remaining_amount_dzd;
    let je_id = JournalEntryBuilder::new(
        JournalEventType::DebtWriteoff,
        format!("إعدام دين متعثر ({remaining} دج): {clean_reason}"),
        "CUSTOMER_DEBT",
        Some(debt.id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::BAD_DEBT_WRITEOFF, remaining, Some(clean_reason))
    .credit(coa::ACCOUNTS_RECEIVABLE, remaining, None)
    .post(tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE customer_debts
        SET written_off_amount_dzd = written_off_amount_dzd + $2,
            status = 'WRITTEN_OFF',
            writeoff_by_user_id = $3,
            writeoff_at = NOW(),
            writeoff_reason = $4,
            writeoff_journal_entry_id = $5,
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(debt.id)
    .bind(remaining)
    .bind(admin_user_id)
    .bind(clean_reason)
    .bind(je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "DEBT_WRITTEN_OFF",
        "CUSTOMER_DEBT",
        Some(debt.id),
        Some(clean_reason),
        Some(serde_json::json!({ "status": debt.status, "remaining_amount_dzd": remaining })),
        Some(serde_json::json!({ "status": "WRITTEN_OFF" })),
    )
    .await?;

    fetch_debt_dto_tx(tx, debt.id).await
}
