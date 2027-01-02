use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::domain::roles::{
    OrderItemKind, OrderItemStatus, OrderStatus, OrderType, ReadyMadeStatus,
};

/// Worker-safe Fabric view: STRUCTURALLY strips `purchase_price_per_meter_dzd` and `inventory_value_dzd`.
#[derive(Debug, Serialize)]
pub struct WorkerFabricDto {
    pub id: Uuid,
    pub sku: Option<String>,
    pub name: String,
    pub fabric_group: Option<String>,
    pub color: Option<String>,
    pub sale_price_per_meter_dzd: i64,
    pub available_cm: i64,
    pub is_low_stock: bool,
    pub is_active: bool,
}

/// Worker-safe Order Item view: STRUCTURALLY strips purchase price, fabric cost, shop share, and tailor share.
#[derive(Debug, Serialize)]
pub struct WorkerOrderItemDto {
    pub id: Uuid,
    pub item_index: i16,
    pub item_kind: OrderItemKind,
    pub item_status: OrderItemStatus,
    pub is_delivered: bool,
    pub description: String,
    pub fabric_id: Option<Uuid>,
    pub fabric_name: Option<String>,
    pub length_cm: i32,
    pub fabric_sale_price_per_meter_dzd: i64,
    pub fabric_sale_total_dzd: i64,
    pub tailoring_price_dzd: i64,
    pub ready_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub alteration_count: i32,
    pub last_alteration_note: Option<String>,
    pub last_redelivered_at: Option<DateTime<Utc>>,
}

/// Worker-safe Order view: STRUCTURALLY strips Case 3 hidden shop share, tailor share, and fabric COGS.
#[derive(Debug, Serialize)]
pub struct WorkerOrderDto {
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
    pub deposit_paid_dzd: i64,
    pub unapplied_deposit_dzd: i64,
    pub delivered_items_total_dzd: i64,
    pub remaining_items_total_dzd: i64,
    pub remaining_before_delivery_dzd: i64,
    pub delivery_cash_paid_dzd: i64,
    pub delivery_concession_dzd: i64,
    pub debt_created_dzd: i64,
    pub due_date: Option<NaiveDate>,
    pub hold_until_date: Option<NaiveDate>,
    pub ready_items_count: i32,
    pub delivered_items_count: i32,
    pub in_alteration_items_count: i32,
    pub notes: Option<String>,
    pub items: Vec<WorkerOrderItemDto>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Worker-safe Direct Fabric Sale view: NO purchase price, NO COGS, NO profit.
#[derive(Debug, Serialize)]
pub struct WorkerFabricSaleDto {
    pub id: Uuid,
    pub sale_number: i64,
    pub customer_id: Option<Uuid>,
    pub gross_sale_total_dzd: i64,
    pub discount_dzd: i64,
    pub net_sale_total_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub created_at: DateTime<Utc>,
}

/// Worker-safe Ready-Made Abaya view: STRUCTURALLY strips fabric cost, tailoring cost, unit cost, and profit.
#[derive(Debug, Serialize)]
pub struct WorkerReadyMadeDto {
    pub id: Uuid,
    pub sku: Option<String>,
    pub title: String,
    pub model_style: Option<String>,
    pub size_label: Option<String>,
    pub color: Option<String>,
    pub status: ReadyMadeStatus,
    pub fabric_id: Option<Uuid>,
    pub fabric_name: String,
    pub fabric_length_cm: Option<i32>,
    pub suggested_sale_price_dzd: Option<i64>,
    pub created_at: DateTime<Utc>,
}

/// Worker-safe Ready-Made Sale response: NO unit cost and NO realized profit.
#[derive(Debug, Serialize)]
pub struct WorkerReadyMadeSaleDto {
    pub sale_id: Uuid,
    pub sale_number: i64,
    pub ready_made_abaya_id: Uuid,
    pub agreed_sale_price_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub created_at: DateTime<Utc>,
}

/// Worker-safe Tailor selector for giving cash advances:
/// STRUCTURALLY strips salary, payable balance, advances total, and atelier margins.
#[derive(Debug, Serialize)]
pub struct WorkerTailorDto {
    pub id: Uuid,
    pub full_name: String,
}
