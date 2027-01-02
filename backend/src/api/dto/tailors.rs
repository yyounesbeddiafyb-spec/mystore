use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    money::{NonNegativeDzd, PositiveDzd},
    roles::{OrderItemKind, OrderType, TailorCompType},
};

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateTailorRequest {
    pub full_name: String,
    pub phone: Option<String>,
    pub compensation_type: TailorCompType,
    pub monthly_salary_dzd: Option<PositiveDzd>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateTailorRequest {
    pub full_name: Option<String>,
    pub phone: Option<Option<String>>,
    pub compensation_type: Option<TailorCompType>,
    pub monthly_salary_dzd: Option<Option<PositiveDzd>>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AdminTailorSummaryDto {
    pub tailor_id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub compensation_type: TailorCompType,
    pub monthly_salary_dzd: Option<i64>,
    pub is_default_pool: bool,
    pub is_active: bool,
    pub total_accrued_dzd: i64,
    pub total_paid_or_reversed_dzd: i64,
    pub net_balance_dzd: i64,
    pub current_payable_dzd: i64,
    pub current_advance_dzd: i64,
    pub pieces_worked_count: i64,
    pub total_productivity_dzd: i64,
}

#[derive(Debug, Serialize)]
pub struct UnallocatedTailorWorkDto {
    pub source_type: String,
    pub source_id: Uuid,
    /// Isolated Atelier category: `TAILORING` | `BRICOLE` | `READY_MADE`.
    pub work_category: String,
    pub item_kind: Option<OrderItemKind>,
    pub title: String,
    pub order_number: Option<i64>,
    pub order_type: Option<OrderType>,
    pub customer_name: Option<String>,
    pub batch_id: Option<Uuid>,
    pub batch_number: Option<i64>,
    pub batch_title: Option<String>,
    pub model_style: Option<String>,
    pub size_label: Option<String>,
    pub status_label: String,
    pub pool_amount_dzd: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AllocateWorkLineInput {
    pub tailor_id: Uuid,
    #[serde(default)]
    pub payable_amount_dzd: NonNegativeDzd,
    pub productivity_value_dzd: Option<NonNegativeDzd>,
    pub role_note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AllocateTailorWorkRequest {
    pub source_type: String,
    pub source_id: Uuid,
    pub lines: Vec<AllocateWorkLineInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BulkAllocateTargetInput {
    pub source_type: String,
    pub source_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BulkAllocateTailorWorkRequest {
    pub items: Vec<BulkAllocateTargetInput>,
    /// Per-piece allocation lines applied to each selected item in the batch.
    pub lines: Vec<AllocateWorkLineInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BulkTailorWorkAllocationDto {
    pub allocated_count: usize,
    pub total_pool_dzd: i64,
    pub total_piece_rate_dzd: i64,
    pub total_atelier_retained_dzd: i64,
}

#[derive(Debug, Serialize)]
pub struct TailorWorkAllocationDto {
    pub id: Uuid,
    pub source_type: String,
    pub source_id: Uuid,
    pub pool_amount_dzd: i64,
    pub piece_rate_total_dzd: i64,
    pub atelier_retained_dzd: i64,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TailorAdvanceRequest {
    pub amount_dzd: PositiveDzd,
    pub notes: Option<String>,
}

/// Safe for both Worker and Admin responses (never exposes salary or total balance).
#[derive(Debug, Serialize)]
pub struct TailorAdvanceDto {
    pub id: Uuid,
    pub tailor_id: Uuid,
    pub tailor_name: String,
    pub amount_dzd: i64,
    pub notes: Option<String>,
    pub given_by_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AccrueMonthlySalaryRequest {
    /// Format `YYYY-MM`, e.g. `2027-01`.
    pub salary_month: String,
    /// Optional override; defaults to tailor's configured `monthly_salary_dzd`.
    pub gross_salary_dzd: Option<PositiveDzd>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TailorMonthlySalaryDto {
    pub id: Uuid,
    pub tailor_id: Uuid,
    pub salary_month: String,
    pub gross_salary_dzd: i64,
    pub advances_offset_dzd: i64,
    pub net_payable_added_dzd: i64,
    pub new_net_balance_dzd: i64,
    pub notes: Option<String>,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TailorWorkLineHistoryDto {
    pub allocation_id: Uuid,
    pub source_type: String,
    pub source_id: Uuid,
    pub work_category: String,
    pub title: String,
    pub pool_amount_dzd: i64,
    pub payable_amount_dzd: i64,
    pub productivity_value_dzd: i64,
    pub atelier_retained_dzd: i64,
    pub role_note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TailorPayoutHistoryDto {
    pub id: Uuid,
    pub payout_kind: String,
    pub amount_dzd: i64,
    pub notes: Option<String>,
    pub paid_by_name: String,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TailorStatementDto {
    pub tailor: AdminTailorSummaryDto,
    pub work_lines: Vec<TailorWorkLineHistoryDto>,
    pub payouts_and_advances: Vec<TailorPayoutHistoryDto>,
    pub monthly_salaries: Vec<TailorMonthlySalaryDto>,
}

#[derive(Debug, Serialize)]
pub struct AtelierSummaryDto {
    pub unallocated_pool_dzd: i64,
    pub unallocated_items_count: i64,
    pub total_allocated_pool_dzd: i64,
    pub total_piece_rate_allocated_dzd: i64,
    pub total_atelier_retained_dzd: i64,
    pub total_monthly_salaries_dzd: i64,
    pub atelier_net_profit_dzd: i64,
    pub named_tailors_payable_dzd: i64,
    pub total_tailor_advances_dzd: i64,
    // Category breakdowns (TAILORING vs BRICOLE vs READY_MADE)
    pub tailoring_allocated_pool_dzd: i64,
    pub tailoring_atelier_retained_dzd: i64,
    pub tailoring_allocated_count: i64,
    pub bricole_allocated_pool_dzd: i64,
    pub bricole_atelier_retained_dzd: i64,
    pub bricole_allocated_count: i64,
    pub ready_made_allocated_pool_dzd: i64,
    pub ready_made_atelier_retained_dzd: i64,
    pub ready_made_allocated_count: i64,
    pub open_ready_made_batches_count: i64,
    pub wip_ready_made_fabric_dzd: i64,
}
