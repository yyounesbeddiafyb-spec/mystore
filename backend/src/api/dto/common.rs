use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    measurements::{PositiveCm, StockCentimeters},
    money::{NonNegativeDzd, PositiveDzd},
    roles::{
        CancellationFabricAction, OrderItemKind, OrderStatus, ReadyMadeBatchStatus,
        ReadyMadeStatus, UserRole,
    },
};

// ============================================================================
// Authentication Requests & Responses
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize)]
pub struct AuthTokensResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: i64,
    pub user: AuthUserProfile,
}

#[derive(Debug, Serialize)]
pub struct AuthUserProfile {
    pub id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: UserRole,
}

// ============================================================================
// Fabric Requests (Admin Only for mutations)
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateFabricRequest {
    pub sku: Option<String>,
    pub name: String,
    #[serde(default)]
    pub fabric_group: Option<String>,
    pub color: Option<String>,
    pub supplier_note: Option<String>,
    pub purchase_price_per_meter_dzd: NonNegativeDzd,
    pub sale_price_per_meter_dzd: NonNegativeDzd,
    #[serde(default)]
    pub initial_available_cm: StockCentimeters,
    #[serde(default)]
    pub low_stock_threshold_cm: Option<StockCentimeters>,
    /// If true and initial_available_cm > 0, funds initial stock from Cashbox (1010);
    /// otherwise credits Owner Capital (3000) as opening inventory.
    #[serde(default)]
    pub pay_from_cashbox: bool,
    /// Marks pre-cut Day-0 opening rolls as estimated so later physical adjustments
    /// settle against 3000 OWNER_CAPITAL without distorting True Net Profit.
    #[serde(default)]
    pub is_estimated_stock: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateFabricRequest {
    pub name: Option<String>,
    #[serde(default)]
    pub fabric_group: Option<String>,
    pub color: Option<String>,
    pub supplier_note: Option<String>,
    pub sale_price_per_meter_dzd: Option<NonNegativeDzd>,
    /// Only allowed when `available_cm == 0`! Otherwise returns 422 (use `/revalue` or `/restock`).
    pub purchase_price_per_meter_dzd: Option<NonNegativeDzd>,
    pub low_stock_threshold_cm: Option<StockCentimeters>,
    #[serde(default)]
    pub is_estimated_stock: Option<bool>,
    pub is_active: Option<bool>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestockFabricRequest {
    pub added_cm: PositiveCm,
    pub total_cost_dzd: PositiveDzd,
    pub supplier_name: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RevalueFabricRequest {
    pub new_inventory_value_dzd: NonNegativeDzd,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GammeColorInput {
    pub color: String,
    #[serde(default)]
    pub initial_available_cm: StockCentimeters,
    #[serde(default)]
    pub low_stock_threshold_cm: Option<StockCentimeters>,
    pub sku: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateFabricGammeRequest {
    pub gamme_name: String,
    pub supplier_note: Option<String>,
    pub purchase_price_per_meter_dzd: NonNegativeDzd,
    pub sale_price_per_meter_dzd: NonNegativeDzd,
    #[serde(default)]
    pub pay_from_cashbox: bool,
    #[serde(default)]
    pub is_estimated_stock: bool,
    pub colors: Vec<GammeColorInput>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GammeRestockLineInput {
    pub fabric_id: Uuid,
    pub added_cm: PositiveCm,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestockFabricGammeRequest {
    pub items: Vec<GammeRestockLineInput>,
    pub total_cost_dzd: PositiveDzd,
    pub supplier_name: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AdjustFabricStockRequest {
    pub actual_available_cm: StockCentimeters,
    #[serde(default)]
    pub mark_as_exact: bool,
    pub reason: Option<String>,
}

// ============================================================================
// Orders Requests (Cases 1, 2, 3) & Direct Fabric Sale (Case 5)
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct CustomOrderItemInput {
    pub fabric_id: Uuid,
    pub length_cm: PositiveCm,
    pub tailoring_price_dzd: NonNegativeDzd,
    pub description: String,
    #[serde(default)]
    pub measurements: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateCustomOrderRequest {
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub items: Vec<CustomOrderItemInput>,
    #[serde(default)]
    pub deposit_paid_dzd: NonNegativeDzd,
    pub due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BricoleFabricInput {
    pub fabric_id: Uuid,
    pub length_cm: PositiveCm,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateBricoleOrderRequest {
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub description: String,
    pub tailoring_price_dzd: NonNegativeDzd,
    #[serde(default)]
    pub fabric_items: Vec<BricoleFabricInput>,
    #[serde(default)]
    pub deposit_paid_dzd: NonNegativeDzd,
    #[serde(default)]
    pub delivered_immediately: bool,
    pub due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

/// Case 3 (`TAILORING_ONLY`): worker enters ONLY the total amount and deposit.
/// Shop cut is silently computed and snapshotted on the backend.
#[derive(Debug, Serialize, Deserialize)]
pub struct CreateTailoringOnlyOrderRequest {
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub description: Option<String>,
    pub total_amount_dzd: PositiveDzd,
    #[serde(default)]
    pub deposit_paid_dzd: NonNegativeDzd,
    pub due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

/// Unified Mixed Order item: combines `CUSTOM_SHOP_FABRIC`, `CUSTOMER_OWN_FABRIC`, and `BRICOLE`
/// inside a single customer order with one deposit & one delivery settlement.
#[derive(Debug, Serialize, Deserialize)]
pub struct UnifiedOrderItemInput {
    pub item_kind: OrderItemKind,
    pub description: String,
    pub fabric_id: Option<Uuid>,
    pub length_cm: Option<PositiveCm>,
    #[serde(default)]
    pub tailoring_price_dzd: NonNegativeDzd,
    #[serde(default)]
    pub measurements: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateUnifiedOrderRequest {
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub items: Vec<UnifiedOrderItemInput>,
    #[serde(default)]
    pub deposit_paid_dzd: NonNegativeDzd,
    pub due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AddOrderDepositRequest {
    pub amount_dzd: PositiveDzd,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: OrderStatus,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeliverOrderRequest {
    #[serde(default)]
    pub delivery_cash_paid_dzd: NonNegativeDzd,
    #[serde(default)]
    pub delivery_concession_dzd: NonNegativeDzd,
    pub concession_reason: Option<String>,
    #[serde(default)]
    pub debt_created_dzd: NonNegativeDzd,
    pub debt_due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

/// Partial or full delivery of selected undelivered items in an order (`POST /api/v1/orders/{id}/deliver-items`).
#[derive(Debug, Serialize, Deserialize)]
pub struct DeliverOrderItemsRequest {
    pub item_ids: Vec<Uuid>,
    #[serde(default)]
    pub delivery_cash_paid_dzd: NonNegativeDzd,
    #[serde(default)]
    pub delivery_concession_dzd: NonNegativeDzd,
    pub concession_reason: Option<String>,
    #[serde(default)]
    pub debt_created_dzd: NonNegativeDzd,
    pub debt_due_date: Option<NaiveDate>,
    pub hold_until_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

/// Free alteration / rework request for a READY or DELIVERED item (`POST /api/v1/orders/{id}/items/{item_id}/alteration`).
#[derive(Debug, Serialize, Deserialize)]
pub struct SendItemAlterationRequest {
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DepositCancelAction {
    FullRefund,
    PartialRefund,
    ForfeitAll,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CancelFabricDispositionInput {
    pub order_item_id: Uuid,
    pub action: CancellationFabricAction,
    pub ready_made_title: Option<String>,
    pub ready_made_size: Option<String>,
    pub suggested_sale_price_dzd: Option<PositiveDzd>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CancelOrderRequest {
    pub reason: String,
    pub deposit_action: DepositCancelAction,
    #[serde(default)]
    pub refund_dzd: Option<NonNegativeDzd>,
    #[serde(default)]
    pub tailoring_completed: bool,
    #[serde(default)]
    pub fabric_dispositions: Vec<CancelFabricDispositionInput>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FabricSaleItemInput {
    pub fabric_id: Uuid,
    pub length_cm: PositiveCm,
}

/// Case 5 (`FABRIC_SALE`): NO `agreed_total_dzd` field! Gross total is always computed
/// deterministically from `fabrics.sale_price_per_meter_dzd`; any discount must be explicit.
#[derive(Debug, Serialize, Deserialize)]
pub struct CreateFabricSaleRequest {
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub items: Vec<FabricSaleItemInput>,
    #[serde(default)]
    pub discount_dzd: NonNegativeDzd,
    pub discount_reason: Option<String>,
    #[serde(default)]
    pub cash_paid_dzd: NonNegativeDzd,
    #[serde(default)]
    pub debt_created_dzd: NonNegativeDzd,
    pub debt_due_date: Option<NaiveDate>,
}

// ============================================================================
// Ready-Made Abayas Requests (Case 4)
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct ProduceReadyMadeRequest {
    pub fabric_id: Uuid,
    pub length_cm: PositiveCm,
    pub tailoring_cost_dzd: NonNegativeDzd,
    pub title: String,
    pub size_label: Option<String>,
    pub color: Option<String>,
    pub suggested_sale_price_dzd: Option<PositiveDzd>,
}

/// Day-0 Opening Stock entry for pre-existing Ready-Made Abayas in the shop.
/// Posts `Dr 1220 READY_MADE_INVENTORY / Cr 3000 OWNER_CAPITAL` without touching Cashbox, Fabrics, or Tailors.
#[derive(Debug, Serialize, Deserialize)]
pub struct CreateOpeningReadyMadeRequest {
    pub title: String,
    pub unit_cost_dzd: PositiveDzd,
    #[serde(default = "default_opening_qty")]
    pub quantity: i32,
    pub fabric_label: Option<String>,
    pub size_label: Option<String>,
    pub color: Option<String>,
    pub suggested_sale_price_dzd: Option<PositiveDzd>,
}

fn default_opening_qty() -> i32 {
    1
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SellReadyMadeRequest {
    pub agreed_sale_price_dzd: PositiveDzd,
    #[serde(default)]
    pub cash_paid_dzd: NonNegativeDzd,
    #[serde(default)]
    pub debt_created_dzd: NonNegativeDzd,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub debt_due_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReturnReadyMadeRequest {
    /// Must be `IN_STOCK` (undamaged) or `DAMAGED`.
    pub return_condition: ReadyMadeStatus,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WriteOffReadyMadeRequest {
    pub reason: String,
}

// ============================================================================
// Query Filters
// ============================================================================

#[derive(Debug, Default, Deserialize)]
pub struct OrdersQuery {
    pub status: Option<OrderStatus>,
    pub q: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ReadyMadeQuery {
    pub status: Option<ReadyMadeStatus>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ReadyMadeBatchesQuery {
    pub status: Option<ReadyMadeBatchStatus>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BatchFabricInput {
    pub fabric_id: Uuid,
    pub length_cm: PositiveCm,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OpenReadyMadeBatchRequest {
    pub title: String,
    pub fabrics: Vec<BatchFabricInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AddBatchFabricRequest {
    pub fabrics: Vec<BatchFabricInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReceiveBatchAbayaGroupInput {
    pub batch_fabric_id: Uuid,
    pub title: String,
    pub model_style: Option<String>,
    pub size_label: Option<String>,
    pub color: Option<String>,
    #[serde(default = "default_opening_qty")]
    pub quantity: i32,
    pub length_cm_per_piece: PositiveCm,
    pub tailoring_cost_dzd: NonNegativeDzd,
    pub suggested_sale_price_dzd: Option<PositiveDzd>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReceiveReadyMadeBatchRequest {
    pub items: Vec<ReceiveBatchAbayaGroupInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BatchFabricReturnInput {
    pub batch_fabric_id: Uuid,
    #[serde(default)]
    pub return_cm: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CloseBatchAbayaGroupInput {
    pub batch_fabric_id: Uuid,
    pub title: String,
    pub model_style: Option<String>,
    pub size_label: Option<String>,
    pub color: Option<String>,
    #[serde(default = "default_opening_qty")]
    pub quantity: i32,
    /// Optional estimated meters per piece used solely as weight when splitting consumed fabric cost.
    pub length_cm_per_piece: Option<PositiveCm>,
    pub tailoring_cost_dzd: NonNegativeDzd,
    pub suggested_sale_price_dzd: Option<PositiveDzd>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CloseReadyMadeBatchRequest {
    #[serde(default)]
    pub returns: Vec<BatchFabricReturnInput>,
    #[serde(default)]
    pub final_items: Vec<CloseBatchAbayaGroupInput>,
    pub notes: Option<String>,
}

