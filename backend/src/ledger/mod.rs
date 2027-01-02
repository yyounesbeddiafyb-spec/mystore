use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::domain::roles::JournalEventType;
use crate::error::AppError;

/// Canonical Chart of Accounts codes — Single Source of Truth matching `0001_initial_schema.sql`.
pub mod coa {
    // Assets (DEBIT normal)
    pub const CASHBOX: i16 = 1010;
    pub const ACCOUNTS_RECEIVABLE: i16 = 1100;
    pub const TAILOR_ADVANCES: i16 = 1150;
    pub const FABRIC_INVENTORY: i16 = 1210;
    pub const READY_MADE_INVENTORY: i16 = 1220;
    pub const WIP_FABRIC: i16 = 1230;
    pub const WIP_READY_MADE_FABRIC: i16 = 1232;
    pub const WIP_TAILORING: i16 = 1235;

    // Liabilities (CREDIT normal)
    pub const DEFERRED_DEPOSITS: i16 = 2100;
    pub const TAILOR_PAYABLE: i16 = 2200;

    // Equity
    pub const OWNER_CAPITAL: i16 = 3000;
    pub const OWNER_DRAWS: i16 = 3100;

    // Revenue (CREDIT normal)
    pub const DIRECT_FABRIC_SALES_REV: i16 = 4010;
    pub const CUSTOM_BRICOLE_FABRIC_REV: i16 = 4020;
    pub const CUSTOM_BRICOLE_TAILORING_REV: i16 = 4025;
    pub const TAILORING_ONLY_REV: i16 = 4030;
    pub const READY_MADE_SALES_REV: i16 = 4040;
    pub const FORFEITED_DEPOSIT_REV: i16 = 4050;
    pub const CASHBOX_OVERAGE_INCOME: i16 = 4060;

    // Contra-Revenue (DEBIT normal)
    pub const SALES_CONCESSIONS: i16 = 4090;
    pub const READY_MADE_SALES_RETURNS: i16 = 4095;

    // COGS, Direct Losses & Operating Expenses (DEBIT normal)
    pub const FABRIC_COGS: i16 = 5010;
    pub const TAILORING_COGS: i16 = 5015;
    pub const READY_MADE_COGS: i16 = 5020;
    pub const SPOILED_CUT_FABRIC_LOSS: i16 = 5030;
    pub const DAMAGED_READY_MADE_LOSS: i16 = 5040;
    pub const BAD_DEBT_WRITEOFF: i16 = 5050;
    pub const INVENTORY_REVALUATION: i16 = 5060;
    pub const OPERATING_EXPENSES: i16 = 5100;
    pub const MONTHLY_TAILOR_SALARIES: i16 = 5110;
    pub const CASHBOX_SHORTAGE_EXPENSE: i16 = 5200;
}

#[derive(Debug, Clone)]
pub struct JournalLineInput {
    pub account_code: i16,
    pub debit_dzd: i64,
    pub credit_dzd: i64,
    pub memo: Option<String>,
}

/// Type-safe Double-Entry Journal Builder that validates balance in Rust BEFORE
/// hitting PostgreSQL's deferred balance trigger (defense in depth).
#[derive(Debug, Clone)]
pub struct JournalEntryBuilder {
    event_type: JournalEventType,
    description: String,
    reference_type: String,
    reference_id: Option<Uuid>,
    reversal_of_entry_id: Option<Uuid>,
    created_by_user_id: Uuid,
    idempotency_key: Option<Uuid>,
    lines: Vec<JournalLineInput>,
}

impl JournalEntryBuilder {
    pub fn new(
        event_type: JournalEventType,
        description: impl Into<String>,
        reference_type: impl Into<String>,
        reference_id: Option<Uuid>,
        created_by_user_id: Uuid,
        idempotency_key: Option<Uuid>,
    ) -> Self {
        Self {
            event_type,
            description: description.into(),
            reference_type: reference_type.into(),
            reference_id,
            reversal_of_entry_id: None,
            created_by_user_id,
            idempotency_key,
            lines: Vec::with_capacity(4),
        }
    }

    pub fn reversal_of(mut self, original_entry_id: Uuid) -> Self {
        self.reversal_of_entry_id = Some(original_entry_id);
        self
    }

    /// Adds a DEBIT line if `amount_dzd > 0` (silently skips zero-value optional legs).
    pub fn debit(mut self, account_code: i16, amount_dzd: i64, memo: Option<&str>) -> Self {
        if amount_dzd > 0 {
            self.lines.push(JournalLineInput {
                account_code,
                debit_dzd: amount_dzd,
                credit_dzd: 0,
                memo: memo.map(ToString::to_string),
            });
        }
        self
    }

    /// Adds a CREDIT line if `amount_dzd > 0` (silently skips zero-value optional legs).
    pub fn credit(mut self, account_code: i16, amount_dzd: i64, memo: Option<&str>) -> Self {
        if amount_dzd > 0 {
            self.lines.push(JournalLineInput {
                account_code,
                debit_dzd: 0,
                credit_dzd: amount_dzd,
                memo: memo.map(ToString::to_string),
            });
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Validates double-entry balance and inserts header + lines atomically inside `tx`.
    pub async fn post(self, tx: &mut Transaction<'_, Postgres>) -> Result<Uuid, AppError> {
        if self.lines.len() < 2 {
            return Err(AppError::Internal(format!(
                "قيد محاسبي غير صالح: عدد الأسطر أقل من 2 ({})",
                self.lines.len()
            )));
        }

        let mut total_debit: i128 = 0;
        let mut total_credit: i128 = 0;
        for line in &self.lines {
            if (line.debit_dzd > 0 && line.credit_dzd != 0)
                || (line.credit_dzd > 0 && line.debit_dzd != 0)
                || (line.debit_dzd == 0 && line.credit_dzd == 0)
            {
                return Err(AppError::Internal("سطر قيد محاسبي أحادي الجانب غير صالح".to_string()));
            }
            total_debit += i128::from(line.debit_dzd);
            total_credit += i128::from(line.credit_dzd);
        }

        if total_debit <= 0 || total_debit != total_credit {
            return Err(AppError::Internal(format!(
                "قيد محاسبي غير متوازن: مدين={total_debit} != دائن={total_credit}"
            )));
        }

        let entry_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO journal_entries (
                event_type, description, reference_type, reference_id,
                reversal_of_entry_id, created_by_user_id, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
        )
        .bind(self.event_type)
        .bind(&self.description)
        .bind(&self.reference_type)
        .bind(self.reference_id)
        .bind(self.reversal_of_entry_id)
        .bind(self.created_by_user_id)
        .bind(self.idempotency_key)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        for line in &self.lines {
            sqlx::query(
                r#"
                INSERT INTO journal_lines (journal_entry_id, account_code, debit_dzd, credit_dzd, memo)
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(entry_id)
            .bind(line.account_code)
            .bind(line.debit_dzd)
            .bind(line.credit_dzd)
            .bind(&line.memo)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }

        Ok(entry_id)
    }
}
