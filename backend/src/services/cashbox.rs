use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::phase3::{
    CashboxReconciliationDto, CashboxReconciliationRequest, CreateExpenseRequest, ExpenseDto,
    JournalEntryDto, JournalLineDto, LedgerQuery, OpeningBalanceRequest, OwnerEquityDto,
    OwnerEquityRequest, ReverseJournalEntryRequest, ReverseJournalEntryResponse, TailorBalanceDto,
    TailorPayoutDto, TailorPayoutRequest,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_cashbox_advisory, lock_tailors_asc},
};
use crate::domain::{
    pricing::split_tailor_increase,
    roles::{
        DebtStatus, ExpenseCategory, JournalEventType, ReconciliationStatus, TailorCompType,
        TailorLedgerType, UserRole,
    },
    time::algiers_date_range_to_utc_bounds,
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::get_default_tailor_id;

// ============================================================================
// Operating Expenses (Workers see own; Admins see all)
// ============================================================================

#[derive(Debug, FromRow)]
struct ExpenseRow {
    id: Uuid,
    category: ExpenseCategory,
    amount_dzd: i64,
    description: String,
    expense_date: NaiveDate,
    created_by_user_id: Uuid,
    created_by_name: String,
    created_at: DateTime<Utc>,
}

impl From<ExpenseRow> for ExpenseDto {
    fn from(r: ExpenseRow) -> Self {
        Self {
            id: r.id,
            category: r.category,
            amount_dzd: r.amount_dzd,
            description: r.description,
            expense_date: r.expense_date,
            created_by_user_id: r.created_by_user_id,
            created_by_name: r.created_by_name,
            created_at: r.created_at,
        }
    }
}

pub async fn create_expense_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    req: &CreateExpenseRequest,
) -> Result<ExpenseDto, AppError> {
    let clean_desc = req.description.trim();
    if clean_desc.chars().count() < 3 {
        return Err(AppError::validation(
            "وصف المصروف إجباري (3 أحرف على الأقل)",
        ));
    }

    let amount = req.amount_dzd.as_i64();

    if actor_role == UserRole::Worker {
        let cap_opt: Option<i64> =
            sqlx::query_scalar("SELECT max_worker_expense_dzd FROM shop_settings WHERE id = 1")
                .fetch_one(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
        if let Some(max_exp) = cap_opt
            && amount > max_exp
        {
            return Err(AppError::Unprocessable {
                code: "WORKER_EXPENSE_LIMIT_EXCEEDED",
                message: format!(
                    "قيمة المصروف ({amount} دج) تتجاوز الحد الأقصى المسموح للعامل ({max_exp} دج)"
                ),
            });
        }
    }

    // Global Lock Order Level 7: advisory(1010)
    lock_cashbox_advisory(tx).await?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OperatingExpense,
        format!("مصروف تشغيلي: {clean_desc}"),
        "EXPENSE",
        None,
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::OPERATING_EXPENSES, amount, Some(clean_desc))
    .credit(coa::CASHBOX, amount, None)
    .post(tx)
    .await?;

    let exp_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO expenses (category, amount_dzd, description, journal_entry_id, created_by_user_id)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(req.category)
    .bind(amount)
    .bind(clean_desc)
    .bind(je_id)
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "EXPENSE_CREATED",
        "EXPENSE",
        Some(exp_id),
        Some(clean_desc),
        None,
        Some(serde_json::json!({ "category": req.category, "amount_dzd": amount })),
    )
    .await?;

    let row: ExpenseRow = sqlx::query_as(
        r#"
        SELECT e.id, e.category, e.amount_dzd, e.description, e.expense_date,
               e.created_by_user_id, u.full_name AS created_by_name, e.created_at
        FROM expenses e
        JOIN users u ON u.id = e.created_by_user_id
        WHERE e.id = $1
        "#,
    )
    .bind(exp_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(ExpenseDto::from(row))
}

pub async fn list_expenses(
    pool: &PgPool,
    actor_user_id: Uuid,
    is_admin: bool,
) -> Result<Vec<ExpenseDto>, AppError> {
    let rows: Vec<ExpenseRow> = sqlx::query_as(
        r#"
        SELECT e.id, e.category, e.amount_dzd, e.description, e.expense_date,
               e.created_by_user_id, u.full_name AS created_by_name, e.created_at
        FROM expenses e
        JOIN users u ON u.id = e.created_by_user_id
        WHERE ($1::BOOLEAN = TRUE OR e.created_by_user_id = $2)
        ORDER BY e.created_at DESC
        LIMIT 200
        "#,
    )
    .bind(is_admin)
    .bind(actor_user_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(ExpenseDto::from).collect())
}

// ============================================================================
// Owner Draws, Capital Injections & Opening Balance (Admin Only)
// ============================================================================

#[derive(Debug, FromRow)]
struct OwnerEquityRow {
    id: Uuid,
    transaction_type: String,
    owner_user_id: Uuid,
    amount_dzd: i64,
    reason: String,
    journal_entry_id: Uuid,
    created_at: DateTime<Utc>,
}

impl From<OwnerEquityRow> for OwnerEquityDto {
    fn from(r: OwnerEquityRow) -> Self {
        Self {
            id: r.id,
            transaction_type: r.transaction_type,
            owner_user_id: r.owner_user_id,
            amount_dzd: r.amount_dzd,
            reason: r.reason,
            journal_entry_id: r.journal_entry_id,
            created_at: r.created_at,
        }
    }
}

pub async fn owner_draw_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &OwnerEquityRequest,
) -> Result<OwnerEquityDto, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation("سبب السحب الشخصي إجباري (3 أحرف على الأقل)"));
    }
    let amount = req.amount_dzd.as_i64();
    lock_cashbox_advisory(tx).await?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OwnerDraw,
        format!("سحب شخصي للمدير: {clean_reason}"),
        "OWNER_EQUITY",
        Some(admin_user_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::OWNER_DRAWS, amount, Some(clean_reason))
    .credit(coa::CASHBOX, amount, None)
    .post(tx)
    .await?;

    let row: OwnerEquityRow = sqlx::query_as(
        r#"
        INSERT INTO owner_equity_transactions (
            transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_by_user_id
        ) VALUES ('OWNER_DRAW', $1, $2, $3, $4, $1)
        RETURNING id, transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_at
        "#,
    )
    .bind(admin_user_id)
    .bind(amount)
    .bind(clean_reason)
    .bind(je_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "OWNER_DRAW",
        "OWNER_EQUITY",
        Some(row.id),
        Some(clean_reason),
        None,
        Some(serde_json::json!({ "amount_dzd": amount })),
    )
    .await?;

    Ok(OwnerEquityDto::from(row))
}

pub async fn owner_injection_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &OwnerEquityRequest,
) -> Result<OwnerEquityDto, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation("سبب ضخ رأس المال إجباري (3 أحرف على الأقل)"));
    }
    let amount = req.amount_dzd.as_i64();

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OwnerInjection,
        format!("ضخ رأس مال من المدير: {clean_reason}"),
        "OWNER_EQUITY",
        Some(admin_user_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, amount, Some(clean_reason))
    .credit(coa::OWNER_CAPITAL, amount, None)
    .post(tx)
    .await?;

    let row: OwnerEquityRow = sqlx::query_as(
        r#"
        INSERT INTO owner_equity_transactions (
            transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_by_user_id
        ) VALUES ('OWNER_INJECTION', $1, $2, $3, $4, $1)
        RETURNING id, transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_at
        "#,
    )
    .bind(admin_user_id)
    .bind(amount)
    .bind(clean_reason)
    .bind(je_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "OWNER_INJECTION",
        "OWNER_EQUITY",
        Some(row.id),
        Some(clean_reason),
        None,
        Some(serde_json::json!({ "amount_dzd": amount })),
    )
    .await?;

    Ok(OwnerEquityDto::from(row))
}

pub async fn opening_balance_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &OpeningBalanceRequest,
) -> Result<OwnerEquityDto, AppError> {
    lock_cashbox_advisory(tx).await?;

    let already_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM journal_entries WHERE event_type = 'OPENING_BALANCE' AND reference_type = 'OPENING_CASH')",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if already_exists {
        return Err(AppError::Conflict {
            code: "OPENING_BALANCE_ALREADY_SET",
            message: "تم تسجيل الرصيد النقدي الافتتاحي مسبقاً؛ استخدم ضخ رأس المال للإضافات اللاحقة"
                .to_string(),
            retry_after_secs: None,
        });
    }

    let amount = req.opening_cash_dzd.as_i64();
    let reason = req
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| s.chars().count() >= 3)
        .unwrap_or("الرصيد النقدي الافتتاحي للمحل");

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OpeningBalance,
        reason,
        "OPENING_CASH",
        Some(admin_user_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, amount, Some(reason))
    .credit(coa::OWNER_CAPITAL, amount, None)
    .post(tx)
    .await?;

    let row: OwnerEquityRow = sqlx::query_as(
        r#"
        INSERT INTO owner_equity_transactions (
            transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_by_user_id
        ) VALUES ('OWNER_INJECTION', $1, $2, $3, $4, $1)
        RETURNING id, transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_at
        "#,
    )
    .bind(admin_user_id)
    .bind(amount)
    .bind(reason)
    .bind(je_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(OwnerEquityDto::from(row))
}

// ============================================================================
// Tailor Balances & Payouts (ATK-12: Tailors locked FOR UPDATE before Advisory 1010)
// ============================================================================

#[derive(Debug, FromRow)]
struct TailorBalanceRow {
    tailor_id: Uuid,
    full_name: String,
    compensation_type: TailorCompType,
    is_default_pool: bool,
    total_accrued_dzd: i64,
    total_paid_or_reversed_dzd: i64,
    current_payable_dzd: i64,
}

pub async fn list_tailor_balances(pool: &PgPool) -> Result<Vec<TailorBalanceDto>, AppError> {
    let rows: Vec<TailorBalanceRow> = sqlx::query_as(
        r#"
        SELECT tailor_id, full_name, compensation_type, is_default_pool,
               total_accrued_dzd, total_paid_or_reversed_dzd, current_payable_dzd
        FROM v_tailor_balances
        ORDER BY is_default_pool DESC, full_name ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows
        .into_iter()
        .map(|r| TailorBalanceDto {
            tailor_id: r.tailor_id,
            full_name: r.full_name,
            compensation_type: r.compensation_type,
            is_default_pool: r.is_default_pool,
            total_accrued_dzd: r.total_accrued_dzd,
            total_paid_or_reversed_dzd: r.total_paid_or_reversed_dzd,
            current_payable_dzd: r.current_payable_dzd,
        })
        .collect())
}

pub async fn create_tailor_payout_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &TailorPayoutRequest,
) -> Result<TailorPayoutDto, AppError> {
    let tailor_id = match req.tailor_id {
        Some(id) => id,
        None => get_default_tailor_id(tx).await?,
    };

    // Global Lock Order Level 6: lock tailors FOR UPDATE (prevents ATK-12 concurrent over-payout!)
    lock_tailors_asc(tx, &[tailor_id]).await?;

    let current_payable: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
    )
    .bind(tailor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let amount = req.amount_dzd.as_i64();
    if amount > current_payable {
        return Err(AppError::Unprocessable {
            code: "TAILOR_PAYOUT_EXCEEDS_PAYABLE",
            message: format!(
                "المبلغ المطلوب صرفه ({amount} دج) يتجاوز مستحقات الخياطة المتوفرة ({current_payable} دج)"
            ),
        });
    }

    // Global Lock Order Level 7: advisory(1010) LAST
    lock_cashbox_advisory(tx).await?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::TailorPayout,
        format!("صرف مستحقات الخياطة ({amount} دج)"),
        "TAILOR_PAYOUT",
        Some(tailor_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::TAILOR_PAYABLE, amount, req.notes.as_deref())
    .credit(coa::CASHBOX, amount, None)
    .post(tx)
    .await?;

    let (payout_id, created_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO tailor_payouts (tailor_id, amount_dzd, notes, journal_entry_id, paid_by_user_id)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, created_at
        "#,
    )
    .bind(tailor_id)
    .bind(amount)
    .bind(req.notes.as_deref())
    .bind(je_id)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO tailor_ledger_entries (
            tailor_id, entry_type, amount_dzd, tailor_payout_id, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(tailor_id)
    .bind(TailorLedgerType::Payout)
    .bind(-amount)
    .bind(payout_id)
    .bind(je_id)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "TAILOR_PAYOUT",
        "TAILOR_PAYOUT",
        Some(payout_id),
        req.notes.as_deref(),
        Some(serde_json::json!({ "current_payable_dzd": current_payable })),
        Some(serde_json::json!({ "amount_dzd": amount, "remaining_payable_dzd": current_payable - amount })),
    )
    .await?;

    Ok(TailorPayoutDto {
        id: payout_id,
        tailor_id,
        amount_dzd: amount,
        notes: req.notes.clone(),
        journal_entry_id: je_id,
        created_at,
    })
}

// ============================================================================
// Daily Cashbox Reconciliation (Admin Only)
// ============================================================================

#[derive(Debug, FromRow)]
struct ReconciliationRow {
    id: Uuid,
    reconciliation_date: NaiveDate,
    expected_book_dzd: i64,
    actual_counted_dzd: i64,
    variance_dzd: i64,
    status: ReconciliationStatus,
    notes: Option<String>,
    adjustment_journal_entry_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

pub async fn create_cashbox_reconciliation_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CashboxReconciliationRequest,
) -> Result<CashboxReconciliationDto, AppError> {
    // Global Lock Order Level 7: advisory(1010) to freeze cashbox balance during count
    lock_cashbox_advisory(tx).await?;

    let expected_book: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(debit_dzd) - SUM(credit_dzd), 0)::BIGINT FROM journal_lines WHERE account_code = 1010",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let counted = req.counted_cash_dzd.as_i64();
    let variance = counted - expected_book;
    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let (status, adj_je_id) = if variance == 0 {
        (ReconciliationStatus::Balanced, None)
    } else {
        if clean_notes.as_deref().map(|s| s.chars().count()).unwrap_or(0) < 3 {
            return Err(AppError::validation(
                "عند وجود فارق (عجز أو فائض) في جرد الصندوق، الملاحظة إجبارية (3 أحرف على الأقل)",
            ));
        }
        if variance < 0 {
            let shortage = -variance;
            let je_id = JournalEntryBuilder::new(
                JournalEventType::CashboxShortage,
                format!(
                    "عجز جرد الصندوق ({shortage} دج): {}",
                    clean_notes.as_deref().unwrap_or("")
                ),
                "CASHBOX_RECONCILIATION",
                None,
                admin_user_id,
                Some(idempotency_key),
            )
            .debit(coa::CASHBOX_SHORTAGE_EXPENSE, shortage, clean_notes.as_deref())
            .credit(coa::CASHBOX, shortage, None)
            .post(tx)
            .await?;
            (ReconciliationStatus::Shortage, Some(je_id))
        } else {
            let overage = variance;
            let je_id = JournalEntryBuilder::new(
                JournalEventType::CashboxOverage,
                format!(
                    "فائض جرد الصندوق (+{overage} دج): {}",
                    clean_notes.as_deref().unwrap_or("")
                ),
                "CASHBOX_RECONCILIATION",
                None,
                admin_user_id,
                Some(idempotency_key),
            )
            .debit(coa::CASHBOX, overage, clean_notes.as_deref())
            .credit(coa::CASHBOX_OVERAGE_INCOME, overage, None)
            .post(tx)
            .await?;
            (ReconciliationStatus::Overage, Some(je_id))
        }
    };

    let row: ReconciliationRow = sqlx::query_as(
        r#"
        INSERT INTO cashbox_reconciliations (
            expected_book_dzd, actual_counted_dzd, status, notes,
            adjustment_journal_entry_id, counted_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, reconciliation_date, expected_book_dzd, actual_counted_dzd,
                  variance_dzd, status, notes, adjustment_journal_entry_id, created_at
        "#,
    )
    .bind(expected_book)
    .bind(counted)
    .bind(status)
    .bind(&clean_notes)
    .bind(adj_je_id)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "CASHBOX_RECONCILED",
        "CASHBOX_RECONCILIATION",
        Some(row.id),
        clean_notes.as_deref(),
        Some(serde_json::json!({ "expected_book_dzd": expected_book })),
        Some(serde_json::json!({ "actual_counted_dzd": counted, "variance_dzd": variance, "status": status })),
    )
    .await?;

    Ok(CashboxReconciliationDto {
        id: row.id,
        reconciliation_date: row.reconciliation_date,
        expected_book_dzd: row.expected_book_dzd,
        actual_counted_dzd: row.actual_counted_dzd,
        variance_dzd: row.variance_dzd,
        status: row.status,
        notes: row.notes,
        adjustment_journal_entry_id: row.adjustment_journal_entry_id,
        created_at: row.created_at,
    })
}

// ============================================================================
// Immutable Ledger Read & Safe Reversal Policy (ATK-07)
// ============================================================================

#[derive(Debug, FromRow)]
struct JournalHeaderRow {
    id: Uuid,
    entry_number: i64,
    event_type: JournalEventType,
    entry_date: DateTime<Utc>,
    description: String,
    reference_type: String,
    reference_id: Option<Uuid>,
    reversal_of_entry_id: Option<Uuid>,
    created_by_name: String,
}

#[derive(Debug, FromRow)]
struct JournalLineJoinRow {
    account_code: i16,
    account_name_ar: String,
    debit_dzd: i64,
    credit_dzd: i64,
    memo: Option<String>,
}

pub async fn list_journal_entries(
    pool: &PgPool,
    q: &LedgerQuery,
) -> Result<Vec<JournalEntryDto>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let (start_opt, end_opt) = match (q.from, q.to) {
        (Some(f), Some(t)) => {
            let (s, e) = algiers_date_range_to_utc_bounds(f, t)?;
            (Some(s), Some(e))
        }
        (Some(f), None) => {
            let (s, e) = algiers_date_range_to_utc_bounds(f, f)?;
            (Some(s), Some(e))
        }
        _ => (None, None),
    };

    let headers: Vec<JournalHeaderRow> = sqlx::query_as(
        r#"
        SELECT je.id, je.entry_number, je.event_type, je.entry_date, je.description,
               je.reference_type, je.reference_id, je.reversal_of_entry_id,
               u.full_name AS created_by_name
        FROM journal_entries je
        JOIN users u ON u.id = je.created_by_user_id
        WHERE ($1::TIMESTAMPTZ IS NULL OR je.entry_date >= $1)
          AND ($2::TIMESTAMPTZ IS NULL OR je.entry_date < $2)
        ORDER BY je.entry_date DESC, je.entry_number DESC
        LIMIT $3
        "#,
    )
    .bind(start_opt)
    .bind(end_opt)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let mut out = Vec::with_capacity(headers.len());
    for h in headers {
        let lines: Vec<JournalLineJoinRow> = sqlx::query_as(
            r#"
            SELECT jl.account_code, a.name_ar AS account_name_ar,
                   jl.debit_dzd, jl.credit_dzd, jl.memo
            FROM journal_lines jl
            JOIN accounts a ON a.code = jl.account_code
            WHERE jl.journal_entry_id = $1
            ORDER BY jl.debit_dzd DESC, jl.account_code ASC
            "#,
        )
        .bind(h.id)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;

        out.push(JournalEntryDto {
            id: h.id,
            entry_number: h.entry_number,
            event_type: h.event_type,
            entry_date: h.entry_date,
            description: h.description,
            reference_type: h.reference_type,
            reference_id: h.reference_id,
            reversal_of_entry_id: h.reversal_of_entry_id,
            created_by_name: h.created_by_name,
            lines: lines
                .into_iter()
                .map(|l| JournalLineDto {
                    account_code: l.account_code,
                    account_name_ar: l.account_name_ar,
                    debit_dzd: l.debit_dzd,
                    credit_dzd: l.credit_dzd,
                    memo: l.memo,
                })
                .collect(),
        });
    }
    Ok(out)
}

#[derive(Debug, FromRow)]
struct OrigLineRow {
    account_code: i16,
    debit_dzd: i64,
    credit_dzd: i64,
}

/// Safe Reversal Policy (ATK-07):
/// - GL-only reversals allowed strictly for pure GL events (`OPERATING_EXPENSE`, `OWNER_DRAW`,
///   `OWNER_INJECTION`, `CASHBOX_SHORTAGE`, `CASHBOX_OVERAGE`).
/// - Synchronized subledger reversals implemented atomically for `TAILOR_PAYOUT` and `DEBT_REPAYMENT`.
/// - Complex inventory/order entries MUST use dedicated domain workflows (`/cancel`, `/return`, `/revalue`)
///   so subledgers can NEVER drift from the GL!
pub async fn reverse_journal_entry_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    original_entry_id: Uuid,
    req: &ReverseJournalEntryRequest,
) -> Result<ReverseJournalEntryResponse, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation(
            "سبب القيد العكسي إجباري (3 أحرف على الأقل)",
        ));
    }

    let orig_opt: Option<(JournalEventType, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT event_type, reference_type, reference_id FROM journal_entries WHERE id = $1",
    )
    .bind(original_entry_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let Some((orig_event, orig_ref_type, orig_ref_id)) = orig_opt else {
        return Err(AppError::NotFound("القيد المحاسبي الأصلي غير موجود".to_string()));
    };

    if orig_event == JournalEventType::Reversal {
        return Err(AppError::Unprocessable {
            code: "CANNOT_REVERSE_REVERSAL",
            message: "لا يمكن عكس قيد عكسي مرة أخرى".to_string(),
        });
    }

    // Check supported Safe Reversal types before locking subledgers
    match orig_event {
        JournalEventType::OperatingExpense
        | JournalEventType::OwnerDraw
        | JournalEventType::OwnerInjection
        | JournalEventType::CashboxShortage
        | JournalEventType::CashboxOverage
        | JournalEventType::TailorPayout
        | JournalEventType::TailorAdvance
        | JournalEventType::DebtRepayment => {}
        _ => {
            return Err(AppError::Unprocessable {
                code: "UNSAFE_RAW_REVERSAL",
                message: "لا يُسمح بالعكس الخام لهذا النوع من القيود لحماية تطابق المخزون؛ استخدم الإلغاء أو الإرجاع أو إعادة التقييم".to_string(),
            });
        }
    }

    let lines: Vec<OrigLineRow> = sqlx::query_as(
        "SELECT account_code, debit_dzd, credit_dzd FROM journal_lines WHERE journal_entry_id = $1",
    )
    .bind(original_entry_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    // Acquire subledger locks strictly in Global Lock Order before Cashbox advisory lock!
    let mut debt_to_restore: Option<(Uuid, i64)> = None;
    if orig_event == JournalEventType::DebtRepayment {
        let debt_id = orig_ref_id.ok_or_else(|| {
            AppError::Internal("قيد سداد دين بدون reference_id".to_string())
        })?;
        let (orig_amt, paid_amt, status): (i64, i64, DebtStatus) = sqlx::query_as(
            "SELECT original_amount_dzd, paid_amount_dzd, status FROM customer_debts WHERE id = $1 FOR UPDATE",
        )
        .bind(debt_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let repaid_amt: i64 = lines
            .iter()
            .filter(|l| l.account_code == coa::CASHBOX)
            .map(|l| l.debit_dzd)
            .sum();

        if status == DebtStatus::Cancelled || status == DebtStatus::WrittenOff || paid_amt < repaid_amt {
            return Err(AppError::Unprocessable {
                code: "DEBT_REVERSAL_BLOCKED",
                message: "لا يمكن عكس سداد دين بعد إلغائه أو إعدامه".to_string(),
            });
        }
        let new_paid = paid_amt - repaid_amt;
        let new_status = if new_paid == 0 {
            DebtStatus::Open
        } else if new_paid < orig_amt {
            DebtStatus::PartiallyPaid
        } else {
            DebtStatus::Paid
        };
        sqlx::query(
            "UPDATE customer_debts SET paid_amount_dzd = $2, status = $3, updated_at = NOW() WHERE id = $1",
        )
        .bind(debt_id)
        .bind(new_paid)
        .bind(new_status)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        debt_to_restore = Some((debt_id, repaid_amt));
    }

    let mut tailor_reversal_info: Option<(Uuid, Uuid, i64, i64, i64)> = None;
    if orig_event == JournalEventType::TailorPayout || orig_event == JournalEventType::TailorAdvance {
        let (tle_id, tailor_id, amt): (Uuid, Uuid, i64) = sqlx::query_as(
            "SELECT id, tailor_id, amount_dzd FROM tailor_ledger_entries WHERE journal_entry_id = $1 LIMIT 1",
        )
        .bind(original_entry_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        lock_tailors_asc(tx, &[tailor_id]).await?;
        let current_net: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
        )
        .bind(tailor_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        let restore_amt = -amt;
        let (cr_1150, cr_2200) = split_tailor_increase(current_net, restore_amt);
        tailor_reversal_info = Some((tle_id, tailor_id, restore_amt, cr_1150, cr_2200));
    }

    // If reversing will credit Cashbox (1010) (i.e. original debited 1010), lock Cashbox advisory LAST
    let will_credit_cashbox = lines
        .iter()
        .any(|l| l.account_code == coa::CASHBOX && l.debit_dzd > 0);
    if will_credit_cashbox {
        lock_cashbox_advisory(tx).await?;
    }

    let mut jb = JournalEntryBuilder::new(
        JournalEventType::Reversal,
        format!("قيد عكسي: {clean_reason}"),
        &orig_ref_type,
        orig_ref_id,
        admin_user_id,
        Some(idempotency_key),
    )
    .reversal_of(original_entry_id);

    if let Some((_, _, restore_amt, cr_1150, cr_2200)) = tailor_reversal_info {
        // Reversing a TailorPayout or TailorAdvance puts cash back into 1010 and splits across 1150/2200
        jb = jb
            .debit(coa::CASHBOX, restore_amt, Some(clean_reason))
            .credit(coa::TAILOR_ADVANCES, cr_1150, Some(clean_reason))
            .credit(coa::TAILOR_PAYABLE, cr_2200, Some(clean_reason));
    } else {
        for l in &lines {
            if l.debit_dzd > 0 {
                jb = jb.credit(l.account_code, l.debit_dzd, Some(clean_reason));
            }
            if l.credit_dzd > 0 {
                jb = jb.debit(l.account_code, l.credit_dzd, Some(clean_reason));
            }
        }
    }

    let reversal_entry_id = jb.post(tx).await?;

    if let Some((tle_id, tailor_id, restore_amt, _, _)) = tailor_reversal_info {
        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (
                tailor_id, entry_type, amount_dzd, reversal_of_entry_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::Reversal)
        .bind(restore_amt)
        .bind(tle_id)
        .bind(reversal_entry_id)
        .bind(admin_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "JOURNAL_ENTRY_REVERSED",
        "JOURNAL_ENTRY",
        Some(original_entry_id),
        Some(clean_reason),
        None,
        Some(serde_json::json!({
            "reversal_entry_id": reversal_entry_id,
            "original_event_type": orig_event,
            "debt_restored": debt_to_restore.map(|(id, amt)| serde_json::json!({"debt_id": id, "amount_dzd": amt}))
        })),
    )
    .await?;

    Ok(ReverseJournalEntryResponse {
        original_entry_id,
        reversal_entry_id,
        event_type: JournalEventType::Reversal,
    })
}
