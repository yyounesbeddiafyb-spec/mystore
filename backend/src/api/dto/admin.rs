use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::domain::roles::{
    OrderItemKind, OrderItemStatus, OrderStatus, OrderType, ReadyMadeStatus,
};

#[derive(Debug, Serialize)]
pub struct AdminFabricDto {
    pub id: Uuid,
    pub sku: Option<String>,
    pub name: String,
    pub fabric_group: Option<String>,
    pub color: Option<String>,
    pub supplier_note: Option<String>,
    pub purchase_price_per_meter_dzd: i64,
    pub sale_price_per_meter_dzd: i64,
    pub available_cm: i64,
    pub inventory_value_dzd: i64,
    pub low_stock_threshold_cm: i64,
    pub is_estimated_stock: bool,
    pub is_low_stock: bool,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
pub struct AdminOrderItemDto {
    pub id: Uuid,
    pub item_index: i16,
    pub item_kind: OrderItemKind,
    pub item_status: OrderItemStatus,
    pub is_delivered: bool,
    pub description: String,
    pub fabric_id: Option<Uuid>,
    pub fabric_name: Option<String>,
    pub length_cm: i32,
    pub fabric_purchase_price_snapshot_dzd: i64,
    pub fabric_sale_price_snapshot_dzd: i64,
    pub fabric_cost_total_dzd: i64,
    pub fabric_sale_total_dzd: i64,
    pub tailoring_price_dzd: i64,
    pub shop_share_dzd: i64,
    pub tailor_share_dzd: i64,
    pub ready_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub alteration_count: i32,
    pub last_alteration_note: Option<String>,
    pub last_redelivered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct AdminOrderDto {
    pub id: Uuid,
    pub order_number: i64,
    pub order_type: OrderType,
    pub status: OrderStatus,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub fabric_total_dzd: i64,
    pub tailoring_total_dzd: i64,
    pub total_amount_dzd: i64,
    pub shop_share_total_dzd: i64,
    pub tailor_share_total_dzd: i64,
    pub fabric_cogs_dzd: i64,
    pub deposit_paid_dzd: i64,
    pub unapplied_deposit_dzd: i64,
    pub delivered_items_total_dzd: i64,
    pub remaining_items_total_dzd: i64,
    pub remaining_before_delivery_dzd: i64,
    pub delivery_cash_paid_dzd: i64,
    pub delivery_concession_dzd: i64,
    pub concession_reason: Option<String>,
    pub debt_created_dzd: i64,
    pub due_date: Option<NaiveDate>,
    pub hold_until_date: Option<NaiveDate>,
    pub ready_items_count: i32,
    pub delivered_items_count: i32,
    pub in_alteration_items_count: i32,
    pub notes: Option<String>,
    pub items: Vec<AdminOrderItemDto>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancellation_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AdminFabricSaleDto {
    pub id: Uuid,
    pub sale_number: i64,
    pub customer_id: Option<Uuid>,
    pub fabric_cost_total_dzd: i64,
    pub gross_sale_total_dzd: i64,
    pub discount_dzd: i64,
    pub discount_reason: Option<String>,
    pub net_sale_total_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub realized_profit_dzd: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AdminReadyMadeDto {
    pub id: Uuid,
    pub sku: Option<String>,
    pub title: String,
    pub size_label: Option<String>,
    pub color: Option<String>,
    pub status: ReadyMadeStatus,
    pub is_opening_stock: bool,
    pub batch_id: Option<Uuid>,
    pub model_style: Option<String>,
    pub fabric_id: Option<Uuid>,
    pub fabric_name: String,
    pub fabric_length_cm: Option<i32>,
    pub fabric_cost_dzd: i64,
    pub fabric_cost_adjustment_dzd: i64,
    pub tailoring_cost_dzd: i64,
    pub atelier_retained_dzd: i64,
    pub unit_cost_dzd: i64,
    pub suggested_sale_price_dzd: Option<i64>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AdminReadyMadeBatchFabricDto {
    pub id: Uuid,
    pub fabric_id: Uuid,
    pub fabric_name: String,
    pub initial_cm: i64,
    pub remaining_cm: i64,
    pub returned_cm: i64,
    pub consumed_cm: i64,
    pub initial_cost_dzd: i64,
    pub remaining_cost_dzd: i64,
    pub returned_cost_dzd: i64,
    pub purchase_price_snapshot_dzd: i64,
    pub produced_count: i64,
}

#[derive(Debug, Serialize)]
pub struct AdminReadyMadeBatchDto {
    pub id: Uuid,
    pub batch_number: i64,
    pub title: String,
    pub status: crate::domain::roles::ReadyMadeBatchStatus,
    pub notes: Option<String>,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub total_initial_cm: i64,
    pub total_remaining_cm: i64,
    pub total_returned_cm: i64,
    pub total_initial_cost_dzd: i64,
    pub total_remaining_cost_dzd: i64,
    pub total_produced_count: i64,
    pub total_tailoring_cost_dzd: i64,
    pub fabrics: Vec<AdminReadyMadeBatchFabricDto>,
    pub abayas: Vec<AdminReadyMadeDto>,
}

#[derive(Debug, Serialize)]
pub struct AdminReadyMadeSaleDto {
    pub sale_id: Uuid,
    pub sale_number: i64,
    pub ready_made_abaya_id: Uuid,
    pub unit_cost_snapshot_dzd: i64,
    pub agreed_sale_price_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub realized_profit_dzd: i64,
    pub created_at: DateTime<Utc>,
}
