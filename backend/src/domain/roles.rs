use serde::{Deserialize, Serialize};
use sqlx::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "user_role", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserRole {
    Admin,
    Worker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "order_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderType {
    CustomOrder,
    Bricole,
    TailoringOnly,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "order_item_kind", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderItemKind {
    CustomShopFabric,
    CustomerOwnFabric,
    Bricole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "order_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    InProgress,
    ReadyForPickup,
    PartiallyDelivered,
    Delivered,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "order_item_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderItemStatus {
    InProgress,
    Ready,
    InAlteration,
    Delivered,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "tailoring_share_mode", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TailoringShareMode {
    FixedDzd,
    PercentageBps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(
    type_name = "cancellation_fabric_action",
    rename_all = "SCREAMING_SNAKE_CASE"
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CancellationFabricAction {
    None,
    ReturnToStock,
    SpoiledCutLoss,
    ConvertedToReadyMade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "ready_made_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadyMadeStatus {
    InStock,
    Sold,
    Damaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(
    type_name = "ready_made_batch_status",
    rename_all = "SCREAMING_SNAKE_CASE"
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadyMadeBatchStatus {
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "fabric_movement_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FabricMovementType {
    Opening,
    Restock,
    FabricSale,
    OrderAllocation,
    OrderCancelReturn,
    ReadyMadeProduction,
    ReadyMadeBatchReturn,
    AdjustmentIn,
    AdjustmentOut,
    Reversal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "debt_source_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DebtSourceType {
    Order,
    ReadyMadeSale,
    FabricSale,
    OpeningBalance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "debt_status", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DebtStatus {
    Open,
    PartiallyPaid,
    Paid,
    WrittenOff,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "payment_kind", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentKind {
    Deposit,
    AdditionalDeposit,
    DeliverySettlement,
    DepositRefund,
    DebtRepayment,
    FabricSalePayment,
    ReadyMadePayment,
    ReadyMadeRefund,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "tailor_comp_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TailorCompType {
    UnifiedPool,
    PieceRate,
    MonthlySalary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "tailor_ledger_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TailorLedgerType {
    Opening,
    OrderAccrual,
    ReadyMadeAccrual,
    MonthlySalaryAccrual,
    AllocationIn,
    AllocationOut,
    Advance,
    Payout,
    Reversal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "expense_category", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpenseCategory {
    SuppliesThreadButtons,
    Rent,
    UtilitiesElectricityWater,
    SalariesStaff,
    Maintenance,
    Transport,
    Marketing,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(
    type_name = "reconciliation_status",
    rename_all = "SCREAMING_SNAKE_CASE"
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReconciliationStatus {
    Balanced,
    Shortage,
    Overage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(type_name = "journal_event_type", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum JournalEventType {
    OpeningBalance,
    OpeningReadyMade,
    OwnerInjection,
    OwnerDraw,
    FabricRestock,
    InventoryRevaluation,
    FabricStockAdjustment,
    FabricSale,
    OrderCreatedDeposit,
    OrderAdditionalDeposit,
    OrderMarkedReady,
    OrderItemReady,
    OrderPartialDelivered,
    OrderDelivered,
    OrderCancelled,
    ReadyMadeProduced,
    ReadyMadeBatchOpened,
    ReadyMadeBatchFabricAdded,
    ReadyMadeBatchReceived,
    ReadyMadeBatchClosed,
    ReadyMadeSold,
    ReadyMadeDamaged,
    ReadyMadeReturned,
    DebtRepayment,
    DebtWriteoff,
    OperatingExpense,
    TailorWorkAllocated,
    TailorSalaryAccrual,
    TailorAdvance,
    TailorPayout,
    CashboxShortage,
    CashboxOverage,
    Reversal,
}
