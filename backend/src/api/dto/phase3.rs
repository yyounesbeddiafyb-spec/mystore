use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    money::{BasisPoints, NonNegativeDzd, PositiveDzd},
    roles::{
        DebtSourceType, DebtStatus, ExpenseCategory, JournalEventType, ReconciliationStatus,
        TailorCompType, TailoringShareMode, UserRole,
    },
};

// ============================================================================
// Customer Debts DTOs
// ============================================================================

#[derive(Debug, Default, Deserialize)]
pub struct DebtsQuery {
    pub status: Option<DebtStatus>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CustomerDebtDto {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub source_type: DebtSourceType,
    pub source_id: Uuid,
    pub original_amount_dzd: i64,
    pub paid_amount_dzd: i64,
    pub written_off_amount_dzd: i64,
    pub cancelled_amount_dzd: i64,
    pub remaining_amount_dzd: i64,
    pub status: DebtStatus,
    pub due_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RepayDebtRequest {
    pub paid_dzd: PositiveDzd,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WriteOffDebtRequest {
    pub reason: String,
}

// ============================================================================
// Expenses, Owner Equity, Tailor Payouts, Reconciliation & Reversals DTOs
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateExpenseRequest {
    pub category: ExpenseCategory,
    pub amount_dzd: PositiveDzd,
    pub description: String,
}

#[derive(Debug, Serialize)]
pub struct ExpenseDto {
    pub id: Uuid,
    pub category: ExpenseCategory,
    pub amount_dzd: i64,
    pub description: String,
    pub expense_date: NaiveDate,
    pub created_by_user_id: Uuid,
    pub created_by_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OwnerEquityRequest {
    pub amount_dzd: PositiveDzd,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OpeningBalanceRequest {
    pub opening_cash_dzd: PositiveDzd,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OwnerEquityDto {
    pub id: Uuid,
    pub transaction_type: String,
    pub owner_user_id: Uuid,
    pub amount_dzd: i64,
    pub reason: String,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TailorPayoutRequest {
    pub amount_dzd: PositiveDzd,
    pub tailor_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TailorBalanceDto {
    pub tailor_id: Uuid,
    pub full_name: String,
    pub compensation_type: TailorCompType,
    pub is_default_pool: bool,
    pub total_accrued_dzd: i64,
    pub total_paid_or_reversed_dzd: i64,
    pub current_payable_dzd: i64,
}

#[derive(Debug, Serialize)]
pub struct TailorPayoutDto {
    pub id: Uuid,
    pub tailor_id: Uuid,
    pub amount_dzd: i64,
    pub notes: Option<String>,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CashboxReconciliationRequest {
    pub counted_cash_dzd: NonNegativeDzd,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CashboxReconciliationDto {
    pub id: Uuid,
    pub reconciliation_date: NaiveDate,
    pub expected_book_dzd: i64,
    pub actual_counted_dzd: i64,
    pub variance_dzd: i64,
    pub status: ReconciliationStatus,
    pub notes: Option<String>,
    pub adjustment_journal_entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReverseJournalEntryRequest {
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct ReverseJournalEntryResponse {
    pub original_entry_id: Uuid,
    pub reversal_entry_id: Uuid,
    pub event_type: JournalEventType,
}

#[derive(Debug, Default, Deserialize)]
pub struct LedgerQuery {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct JournalLineDto {
    pub account_code: i16,
    pub account_name_ar: String,
    pub debit_dzd: i64,
    pub credit_dzd: i64,
    pub memo: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct JournalEntryDto {
    pub id: Uuid,
    pub entry_number: i64,
    pub event_type: JournalEventType,
    pub entry_date: DateTime<Utc>,
    pub description: String,
    pub reference_type: String,
    pub reference_id: Option<Uuid>,
    pub reversal_of_entry_id: Option<Uuid>,
    pub created_by_name: String,
    pub lines: Vec<JournalLineDto>,
}

// ============================================================================
// Admin Users, Settings & Audit Logs DTOs
// ============================================================================

#[derive(Debug, Serialize)]
pub struct ShopSettingsDto {
    pub shop_name: String,
    pub currency_code: String,
    pub tailoring_only_share_mode: TailoringShareMode,
    pub tailoring_only_share_fixed_dzd: i64,
    pub tailoring_only_share_bps: i32,
    pub max_worker_concession_bps: Option<i32>,
    pub max_worker_expense_dzd: Option<i64>,
    pub max_worker_tailor_advance_dzd: Option<i64>,
    pub allow_credit_on_fabric_sale: bool,
    pub allow_credit_on_ready_made: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateTailoringCutSettingsRequest {
    pub mode: TailoringShareMode,
    pub fixed_dzd: Option<NonNegativeDzd>,
    pub percentage_bps: Option<BasisPoints>,
    pub max_worker_concession_bps: Option<Option<BasisPoints>>,
    pub max_worker_expense_dzd: Option<Option<PositiveDzd>>,
    pub max_worker_tailor_advance_dzd: Option<Option<PositiveDzd>>,
    pub allow_credit_on_fabric_sale: Option<bool>,
    pub allow_credit_on_ready_made: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AdminUserDto {
    pub id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: UserRole,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub full_name: String,
    pub password: String,
    pub role: UserRole,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateUserStatusRequest {
    pub is_active: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResetUserPasswordRequest {
    pub new_password: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AuditLogsQuery {
    pub entity_type: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct AuditLogDto {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub reason: Option<String>,
    pub before_state: Option<serde_json::Value>,
    pub after_state: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

// ============================================================================
// Admin Analytics & Reports DTOs (Africa/Algiers)
// ============================================================================

#[derive(Debug, Default, Deserialize)]
pub struct DashboardReportQuery {
    /// `daily` | `weekly` | `monthly` | `yearly` | `custom`
    pub period: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct WorkerConcessionSummaryDto {
    pub user_id: Uuid,
    pub full_name: String,
    pub concession_count: i64,
    pub total_concession_dzd: i64,
}

#[derive(Debug, Serialize)]
pub struct DailyTrendPointDto {
    pub date: NaiveDate,
    pub cash_in_dzd: i64,
    pub cash_out_dzd: i64,
    pub net_profit_dzd: i64,
}

#[derive(Debug, Serialize)]
pub struct AdminDashboardReportDto {
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    // Live Point-in-Time Snapshot (All-Time Balances)
    pub cashbox_balance_dzd: i64,
    pub fabric_inventory_value_dzd: i64,
    pub fabric_remaining_cm: i64,
    pub ready_made_in_stock_count: i64,
    pub ready_made_inventory_value_dzd: i64,
    pub wip_fabric_value_dzd: i64,
    pub wip_ready_made_fabric_value_dzd: i64,
    pub open_deposits_liability_dzd: i64,
    pub open_customer_debts_dzd: i64,
    pub tailor_payable_liability_dzd: i64,
    pub balance_sheet_discrepancy_dzd: i64,
    // Selected Period Metrics [from_date, to_date] in Africa/Algiers
    pub period_cash_in_dzd: i64,
    pub period_cash_out_dzd: i64,
    pub period_fabric_consumed_cm: i64,
    pub period_gross_revenue_dzd: i64,
    pub period_concessions_dzd: i64,
    pub period_returns_dzd: i64,
    pub period_net_revenue_dzd: i64,
    pub period_cogs_and_losses_dzd: i64,
    pub period_operating_expenses_dzd: i64,
    pub period_true_net_profit_dzd: i64,
    pub period_owner_draws_dzd: i64,
    // Breakdowns for Charts & Fraud Control
    pub concessions_by_worker: Vec<WorkerConcessionSummaryDto>,
    pub daily_trend: Vec<DailyTrendPointDto>,
}

#[derive(Debug, Serialize)]
pub struct IntegrityCheckDto {
    pub check_name: String,
    pub discrepancy_dzd: i64,
    pub ok: bool,
}
