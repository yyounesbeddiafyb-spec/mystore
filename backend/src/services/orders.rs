use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::{AdminOrderDto, AdminOrderItemDto},
    common::{
        AddOrderDepositRequest, CreateBricoleOrderRequest, CreateCustomOrderRequest,
        CreateTailoringOnlyOrderRequest, CreateUnifiedOrderRequest, OrdersQuery,
        SendItemAlterationRequest, UpdateOrderStatusRequest,
    },
    worker::{WorkerOrderDto, WorkerOrderItemDto},
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_and_deduct_fabrics_mwac, record_deducted_fabric_movements},
};
use crate::domain::{
    measurements::PositiveCm,
    money::{BasisPoints, NonNegativeDzd},
    pricing::{TailoringCutRule, split_tailoring_only_amount},
    roles::{
        FabricMovementType, JournalEventType, OrderItemKind, OrderItemStatus, OrderStatus,
        OrderType, PaymentKind, TailorLedgerType, TailoringShareMode,
    },
    state_machine::{can_add_order_deposit, can_mark_item_ready, can_send_item_to_alteration},
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::{find_or_create_customer, get_default_tailor_id};

#[derive(Debug, FromRow)]
pub struct OrderRow {
    pub id: Uuid,
    pub order_number: i64,
    pub order_type: OrderType,
    pub status: OrderStatus,
    pub customer_id: Uuid,
    pub customer_name_snapshot: String,
    pub customer_phone_snapshot: Option<String>,
    pub fabric_total_dzd: i64,
    pub tailoring_total_dzd: i64,
    pub total_amount_dzd: i64,
    pub shop_share_total_dzd: i64,
    pub tailor_share_total_dzd: i64,
    pub deposit_paid_dzd: i64,
    pub unapplied_deposit_dzd: i64,
    pub delivered_items_total_dzd: i64,
    pub cancelled_items_total_dzd: i64,
    pub delivery_cash_paid_dzd: i64,
    pub delivery_concession_dzd: i64,
    pub concession_reason: Option<String>,
    pub debt_created_dzd: i64,
    pub due_date: Option<NaiveDate>,
    pub hold_until_date: Option<NaiveDate>,
    pub notes: Option<String>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancellation_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
pub struct OrderItemRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub item_index: i16,
    pub item_kind: OrderItemKind,
    pub item_status: OrderItemStatus,
    pub description: String,
    pub fabric_id: Option<Uuid>,
    pub fabric_name_snapshot: Option<String>,
    pub length_cm: i32,
    pub fabric_purchase_price_snapshot_dzd: i64,
    pub fabric_sale_price_snapshot_dzd: i64,
    pub fabric_cost_total_dzd: i64,
    pub fabric_sale_total_dzd: i64,
    pub tailor_id: Uuid,
    pub tailoring_price_dzd: i64,
    pub shop_share_dzd: i64,
    pub tailor_share_dzd: i64,
    pub wip_tailoring_cost_dzd: i64,
    pub tailoring_accrued_at: Option<DateTime<Utc>>,
    pub ready_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub alteration_count: i32,
    pub last_alteration_note: Option<String>,
    pub last_redelivered_at: Option<DateTime<Utc>>,
}

pub struct OrderWithItems {
    pub order: OrderRow,
    pub items: Vec<OrderItemRow>,
}

impl OrderWithItems {
    fn item_summary_metrics(&self) -> (i64, i32, i32, i32) {
        let remaining_items_total: i64 = self
            .items
            .iter()
            .filter(|i| i.delivered_at.is_none() && i.item_status != OrderItemStatus::Cancelled)
            .map(|i| i.fabric_sale_total_dzd + i.tailoring_price_dzd)
            .sum();
        let ready_count = self
            .items
            .iter()
            .filter(|i| i.delivered_at.is_none() && i.item_status == OrderItemStatus::Ready)
            .count() as i32;
        let delivered_count = self
            .items
            .iter()
            .filter(|i| i.delivered_at.is_some())
            .count() as i32;
        let alteration_count = self
            .items
            .iter()
            .filter(|i| i.item_status == OrderItemStatus::InAlteration)
            .count() as i32;
        (remaining_items_total, ready_count, delivered_count, alteration_count)
    }

    pub fn into_worker_dto(self) -> WorkerOrderDto {
        let (remaining_items_total, ready_count, delivered_count, alteration_count) =
            self.item_summary_metrics();
        let remaining_due = (remaining_items_total - self.order.unapplied_deposit_dzd).max(0);
        WorkerOrderDto {
            id: self.order.id,
            order_number: self.order.order_number,
            order_type: self.order.order_type,
            status: self.order.status,
            customer_id: self.order.customer_id,
            customer_name: self.order.customer_name_snapshot,
            customer_phone: self.order.customer_phone_snapshot,
            fabric_total_dzd: self.order.fabric_total_dzd,
            tailoring_total_dzd: self.order.tailoring_total_dzd,
            total_amount_dzd: self.order.total_amount_dzd,
            deposit_paid_dzd: self.order.deposit_paid_dzd,
            unapplied_deposit_dzd: self.order.unapplied_deposit_dzd,
            delivered_items_total_dzd: self.order.delivered_items_total_dzd,
            remaining_items_total_dzd: remaining_items_total,
            remaining_before_delivery_dzd: remaining_due,
            delivery_cash_paid_dzd: self.order.delivery_cash_paid_dzd,
            delivery_concession_dzd: self.order.delivery_concession_dzd,
            debt_created_dzd: self.order.debt_created_dzd,
            due_date: self.order.due_date,
            hold_until_date: self.order.hold_until_date,
            ready_items_count: ready_count,
            delivered_items_count: delivered_count,
            in_alteration_items_count: alteration_count,
            notes: self.order.notes,
            items: self
                .items
                .into_iter()
                .map(|i| WorkerOrderItemDto {
                    id: i.id,
                    item_index: i.item_index,
                    item_kind: i.item_kind,
                    item_status: i.item_status,
                    is_delivered: i.delivered_at.is_some(),
                    description: i.description,
                    fabric_id: i.fabric_id,
                    fabric_name: i.fabric_name_snapshot,
                    length_cm: i.length_cm,
                    fabric_sale_price_per_meter_dzd: i.fabric_sale_price_snapshot_dzd,
                    fabric_sale_total_dzd: i.fabric_sale_total_dzd,
                    tailoring_price_dzd: i.tailoring_price_dzd,
                    ready_at: i.ready_at,
                    delivered_at: i.delivered_at,
                    alteration_count: i.alteration_count,
                    last_alteration_note: i.last_alteration_note,
                    last_redelivered_at: i.last_redelivered_at,
                })
                .collect(),
            delivered_at: self.order.delivered_at,
            cancelled_at: self.order.cancelled_at,
            created_at: self.order.created_at,
        }
    }

    pub fn into_admin_dto(self) -> AdminOrderDto {
        let (remaining_items_total, ready_count, delivered_count, alteration_count) =
            self.item_summary_metrics();
        let remaining_due = (remaining_items_total - self.order.unapplied_deposit_dzd).max(0);
        let fabric_cogs_dzd: i64 = self.items.iter().map(|i| i.fabric_cost_total_dzd).sum();
        AdminOrderDto {
            id: self.order.id,
            order_number: self.order.order_number,
            order_type: self.order.order_type,
            status: self.order.status,
            customer_id: self.order.customer_id,
            customer_name: self.order.customer_name_snapshot,
            customer_phone: self.order.customer_phone_snapshot,
            fabric_total_dzd: self.order.fabric_total_dzd,
            tailoring_total_dzd: self.order.tailoring_total_dzd,
            total_amount_dzd: self.order.total_amount_dzd,
            shop_share_total_dzd: self.order.shop_share_total_dzd,
            tailor_share_total_dzd: self.order.tailor_share_total_dzd,
            fabric_cogs_dzd,
            deposit_paid_dzd: self.order.deposit_paid_dzd,
            unapplied_deposit_dzd: self.order.unapplied_deposit_dzd,
            delivered_items_total_dzd: self.order.delivered_items_total_dzd,
            remaining_items_total_dzd: remaining_items_total,
            remaining_before_delivery_dzd: remaining_due,
            delivery_cash_paid_dzd: self.order.delivery_cash_paid_dzd,
            delivery_concession_dzd: self.order.delivery_concession_dzd,
            concession_reason: self.order.concession_reason,
            debt_created_dzd: self.order.debt_created_dzd,
            due_date: self.order.due_date,
            hold_until_date: self.order.hold_until_date,
            ready_items_count: ready_count,
            delivered_items_count: delivered_count,
            in_alteration_items_count: alteration_count,
            notes: self.order.notes,
            items: self
                .items
                .into_iter()
                .map(|i| AdminOrderItemDto {
                    id: i.id,
                    item_index: i.item_index,
                    item_kind: i.item_kind,
                    item_status: i.item_status,
                    is_delivered: i.delivered_at.is_some(),
                    description: i.description,
                    fabric_id: i.fabric_id,
                    fabric_name: i.fabric_name_snapshot,
                    length_cm: i.length_cm,
                    fabric_purchase_price_snapshot_dzd: i.fabric_purchase_price_snapshot_dzd,
                    fabric_sale_price_snapshot_dzd: i.fabric_sale_price_snapshot_dzd,
                    fabric_cost_total_dzd: i.fabric_cost_total_dzd,
                    fabric_sale_total_dzd: i.fabric_sale_total_dzd,
                    tailoring_price_dzd: i.tailoring_price_dzd,
                    shop_share_dzd: i.shop_share_dzd,
                    tailor_share_dzd: i.tailor_share_dzd,
                    ready_at: i.ready_at,
                    delivered_at: i.delivered_at,
                    alteration_count: i.alteration_count,
                    last_alteration_note: i.last_alteration_note,
                    last_redelivered_at: i.last_redelivered_at,
                })
                .collect(),
            delivered_at: self.order.delivered_at,
            cancelled_at: self.order.cancelled_at,
            cancellation_reason: self.order.cancellation_reason,
            created_at: self.order.created_at,
        }
    }
}

pub async fn fetch_order_with_items_tx(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
) -> Result<OrderWithItems, AppError> {
    let order: OrderRow = sqlx::query_as(
        r#"
        SELECT id, order_number, order_type, status, customer_id,
               customer_name_snapshot, customer_phone_snapshot,
               fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
               shop_share_total_dzd, tailor_share_total_dzd,
               deposit_paid_dzd, unapplied_deposit_dzd,
               delivered_items_total_dzd, cancelled_items_total_dzd,
               delivery_cash_paid_dzd, delivery_concession_dzd,
               concession_reason, debt_created_dzd, due_date, hold_until_date, notes,
               delivered_at, cancelled_at, cancellation_reason, created_at
        FROM orders WHERE id = $1
        "#,
    )
    .bind(order_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    let items: Vec<OrderItemRow> = sqlx::query_as(
        r#"
        SELECT id, order_id, item_index, item_kind, item_status, description, fabric_id,
               fabric_name_snapshot, length_cm,
               fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
               fabric_cost_total_dzd, fabric_sale_total_dzd, tailor_id,
               tailoring_price_dzd, shop_share_dzd, tailor_share_dzd, wip_tailoring_cost_dzd,
               tailoring_accrued_at, ready_at, delivered_at,
               alteration_count, last_alteration_note, last_redelivered_at
        FROM order_items
        WHERE order_id = $1
        ORDER BY item_index ASC
        "#,
    )
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(OrderWithItems { order, items })
}

pub async fn fetch_order_with_items(
    pool: &PgPool,
    order_id: Uuid,
) -> Result<OrderWithItems, AppError> {
    let mut tx = pool.begin().await.map_err(AppError::from_db_err)?;
    let res = fetch_order_with_items_tx(&mut tx, order_id).await?;
    Ok(res)
}

pub async fn list_orders_with_items(
    pool: &PgPool,
    q: &OrdersQuery,
) -> Result<Vec<OrderWithItems>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let search_pattern = q
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let orders: Vec<OrderRow> = sqlx::query_as(
        r#"
        SELECT id, order_number, order_type, status, customer_id,
               customer_name_snapshot, customer_phone_snapshot,
               fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
               shop_share_total_dzd, tailor_share_total_dzd,
               deposit_paid_dzd, unapplied_deposit_dzd,
               delivered_items_total_dzd, cancelled_items_total_dzd,
               delivery_cash_paid_dzd, delivery_concession_dzd,
               concession_reason, debt_created_dzd, due_date, hold_until_date, notes,
               delivered_at, cancelled_at, cancellation_reason, created_at
        FROM orders
        WHERE ($1::order_status IS NULL OR status = $1)
          AND ($2::TEXT IS NULL OR customer_name_snapshot ILIKE $2 OR COALESCE(customer_phone_snapshot, '') ILIKE $2)
        ORDER BY created_at DESC
        LIMIT $3
        "#,
    )
    .bind(q.status)
    .bind(&search_pattern)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let mut out = Vec::with_capacity(orders.len());
    for order in orders {
        let items: Vec<OrderItemRow> = sqlx::query_as(
            r#"
            SELECT id, order_id, item_index, item_kind, item_status, description, fabric_id,
                   fabric_name_snapshot, length_cm,
                   fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                   fabric_cost_total_dzd, fabric_sale_total_dzd, tailor_id,
                   tailoring_price_dzd, shop_share_dzd, tailor_share_dzd, wip_tailoring_cost_dzd,
                   tailoring_accrued_at, ready_at, delivered_at,
                   alteration_count, last_alteration_note, last_redelivered_at
            FROM order_items
            WHERE order_id = $1
            ORDER BY item_index ASC
            "#,
        )
        .bind(order.id)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;
        out.push(OrderWithItems { order, items });
    }
    Ok(out)
}

/// Derives and persists the exact parent `orders.status` from the current per-item states.
pub async fn recompute_order_status_tx(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
) -> Result<OrderStatus, AppError> {
    let rows: Vec<(OrderItemStatus, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT item_status, delivered_at FROM order_items WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let active_count = rows
        .iter()
        .filter(|(st, _)| *st != OrderItemStatus::Cancelled)
        .count();
    let delivered_count = rows.iter().filter(|(_, d)| d.is_some()).count();
    let undelivered_open_count = rows
        .iter()
        .filter(|(st, d)| d.is_none() && *st != OrderItemStatus::Cancelled)
        .count();
    let undelivered_ready_count = rows
        .iter()
        .filter(|(st, d)| d.is_none() && *st == OrderItemStatus::Ready)
        .count();

    let next_status = if active_count == 0 {
        OrderStatus::Cancelled
    } else if undelivered_open_count == 0 {
        OrderStatus::Delivered
    } else if delivered_count > 0 {
        OrderStatus::PartiallyDelivered
    } else if undelivered_ready_count == undelivered_open_count {
        OrderStatus::ReadyForPickup
    } else {
        OrderStatus::InProgress
    };

    let current_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1")
            .bind(order_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

    if next_status != current_status {
        sqlx::query("UPDATE orders SET status = $2, updated_at = NOW() WHERE id = $1")
            .bind(order_id)
            .bind(next_status)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
    }

    Ok(next_status)
}

/// Case 1 (`CUSTOM_ORDER`): Multi-abaya order with strict Fabric vs Tailoring separation,
/// sequential Zero-Drift MWAC allocation (`1210 -> 1230 WIP`), and deferred deposit (`1010 -> 2100`).
pub async fn create_custom_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateCustomOrderRequest,
) -> Result<OrderWithItems, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation(
            "طلب التفصيل يجب أن يحتوي على عباية واحدة على الأقل",
        ));
    }
    let (customer_id, cust_name, cust_phone) =
        find_or_create_customer(tx, &req.customer_name, req.customer_phone.as_deref()).await?;
    let tailor_id = get_default_tailor_id(tx).await?;

    let demands: Vec<(Uuid, PositiveCm)> = req
        .items
        .iter()
        .map(|i| (i.fabric_id, i.length_cm))
        .collect();
    let deducted = lock_and_deduct_fabrics_mwac(tx, &demands).await?;

    let mut fabric_total: i64 = 0;
    let mut tailoring_total: i64 = 0;
    let mut fabric_cogs_total: i64 = 0;

    for (idx, item) in req.items.iter().enumerate() {
        if item.description.trim().is_empty() {
            return Err(AppError::validation("وصف العباية مطلوب لكل سطر في الطلب"));
        }
        fabric_total = fabric_total
            .checked_add(deducted[idx].fabric_sale_total_dzd.as_i64())
            .ok_or_else(|| AppError::validation("Overflow في إجمالي القماش"))?;
        tailoring_total = tailoring_total
            .checked_add(item.tailoring_price_dzd.as_i64())
            .ok_or_else(|| AppError::validation("Overflow في إجمالي الخياطة"))?;
        fabric_cogs_total = fabric_cogs_total
            .checked_add(deducted[idx].fabric_cogs_dzd.as_i64())
            .ok_or_else(|| AppError::validation("Overflow في تكلفة القماش"))?;
    }

    let total_amount = fabric_total
        .checked_add(tailoring_total)
        .ok_or_else(|| AppError::validation("Overflow في الإجمالي"))?;
    if total_amount <= 0 {
        return Err(AppError::validation("إجمالي الطلب يجب أن يكون أكبر من الصفر"));
    }

    let deposit = req.deposit_paid_dzd.as_i64();
    if deposit > total_amount {
        return Err(AppError::validation(
            "العربون لا يمكن أن يتجاوز إجمالي الطلب",
        ));
    }

    let order_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO orders (
            order_type, status, customer_id, customer_name_snapshot, customer_phone_snapshot,
            fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
            shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
            due_date, notes, created_by_user_id
        )
        VALUES ($1, 'IN_PROGRESS', $2, $3, $4, $5, $6, $7, 0, $6, $8, $8, $9, $10, $11)
        RETURNING id
        "#,
    )
    .bind(OrderType::CustomOrder)
    .bind(customer_id)
    .bind(&cust_name)
    .bind(&cust_phone)
    .bind(fabric_total)
    .bind(tailoring_total)
    .bind(total_amount)
    .bind(deposit)
    .bind(req.due_date)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    for (idx, item) in req.items.iter().enumerate() {
        let d = &deducted[idx];
        let item_index = i16::try_from(idx + 1).map_err(|_| AppError::validation("عدد البنود كبير"))?;
        let measurements = item
            .measurements
            .clone()
            .unwrap_or_else(|| serde_json::json!({}));
        sqlx::query(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, description, measurements,
                fabric_id, fabric_name_snapshot, length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            )
            VALUES ($1, $2, 'CUSTOM_SHOP_FABRIC', $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 0, $13)
            "#,
        )
        .bind(order_id)
        .bind(item_index)
        .bind(item.description.trim())
        .bind(measurements)
        .bind(d.fabric_id)
        .bind(&d.fabric_name)
        .bind(d.length_cm.as_i32())
        .bind(d.purchase_price_per_meter_dzd.as_i64())
        .bind(d.sale_price_per_meter_dzd.as_i64())
        .bind(d.fabric_cogs_dzd.as_i64())
        .bind(d.fabric_sale_total_dzd.as_i64())
        .bind(tailor_id)
        .bind(item.tailoring_price_dzd.as_i64())
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    let jb = JournalEntryBuilder::new(
        JournalEventType::OrderCreatedDeposit,
        format!("إنشاء طلب تفصيل للزبون {cust_name}"),
        "ORDER",
        Some(order_id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, deposit, Some("عربون طلب تفصيل"))
    .credit(coa::DEFERRED_DEPOSITS, deposit, None)
    .debit(coa::WIP_FABRIC, fabric_cogs_total, Some("قماش محجوز للطلب"))
    .credit(coa::FABRIC_INVENTORY, fabric_cogs_total, None);

    if !jb.is_empty() {
        let je_id = jb.post(tx).await?;
        record_deducted_fabric_movements(
            tx,
            &deducted,
            FabricMovementType::OrderAllocation,
            "ORDER",
            Some(order_id),
            je_id,
            actor_user_id,
        )
        .await?;

        if deposit > 0 {
            sqlx::query(
                r#"
                INSERT INTO payment_records (
                    payment_kind, direction, amount_dzd, order_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, 'IN', $2, $3, $4, $5)
                "#,
            )
            .bind(PaymentKind::Deposit)
            .bind(deposit)
            .bind(order_id)
            .bind(je_id)
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "CUSTOM_ORDER_CREATED",
        "ORDER",
        Some(order_id),
        None,
        None,
        Some(serde_json::json!({
            "fabric_total_dzd": fabric_total,
            "tailoring_total_dzd": tailoring_total,
            "deposit_paid_dzd": deposit
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Case 2 (`BRICOLE`): Tailoring/alteration + 0 or more optional fabric pieces.
/// Supports both immediate delivery (`delivered_immediately = true`) and deferred pickup.
pub async fn create_bricole_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateBricoleOrderRequest,
) -> Result<OrderWithItems, AppError> {
    if req.description.trim().chars().count() < 2 {
        return Err(AppError::validation("وصف البريكول مطلوب"));
    }
    let (customer_id, cust_name, cust_phone) =
        find_or_create_customer(tx, &req.customer_name, req.customer_phone.as_deref()).await?;
    let tailor_id = get_default_tailor_id(tx).await?;

    let demands: Vec<(Uuid, PositiveCm)> = req
        .fabric_items
        .iter()
        .map(|f| (f.fabric_id, f.length_cm))
        .collect();
    let deducted = lock_and_deduct_fabrics_mwac(tx, &demands).await?;

    let fabric_total: i64 = deducted.iter().map(|d| d.fabric_sale_total_dzd.as_i64()).sum();
    let fabric_cogs_total: i64 = deducted.iter().map(|d| d.fabric_cogs_dzd.as_i64()).sum();
    let tailoring_total = req.tailoring_price_dzd.as_i64();
    let total_amount = fabric_total
        .checked_add(tailoring_total)
        .ok_or_else(|| AppError::validation("Overflow في الإجمالي"))?;

    if total_amount <= 0 {
        return Err(AppError::validation(
            "إجمالي البريكول يجب أن يكون أكبر من الصفر",
        ));
    }

    if req.delivered_immediately {
        // Immediate delivery: full payment collected now, instant revenue + COGS + tailor payable
        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderDelivered,
            format!("بريكول فوري للزبون {cust_name}"),
            "ORDER",
            None,
            actor_user_id,
            Some(idempotency_key),
        )
        .debit(coa::CASHBOX, total_amount, None)
        .credit(coa::CUSTOM_BRICOLE_FABRIC_REV, fabric_total, None)
        .credit(coa::CUSTOM_BRICOLE_TAILORING_REV, tailoring_total, None)
        .debit(coa::FABRIC_COGS, fabric_cogs_total, None)
        .credit(coa::FABRIC_INVENTORY, fabric_cogs_total, None)
        .debit(coa::TAILORING_COGS, tailoring_total, None)
        .credit(coa::TAILOR_PAYABLE, tailoring_total, None)
        .post(tx)
        .await?;

        let order_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot, customer_phone_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd,
                deposit_paid_dzd, unapplied_deposit_dzd, delivered_items_total_dzd,
                delivery_cash_paid_dzd, delivered_at,
                delivered_by_user_id, delivery_journal_entry_id, notes, created_by_user_id
            )
            VALUES ($1, 'DELIVERED', $2, $3, $4, $5, $6, $7, 0, $6, 0, 0, $7, $7, NOW(), $8, $9, $10, $8)
            RETURNING id
            "#,
        )
        .bind(OrderType::Bricole)
        .bind(customer_id)
        .bind(&cust_name)
        .bind(&cust_phone)
        .bind(fabric_total)
        .bind(tailoring_total)
        .bind(total_amount)
        .bind(actor_user_id)
        .bind(je_id)
        .bind(req.notes.as_deref())
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let primary_item_id = insert_bricole_items(
            tx,
            order_id,
            req.description.trim(),
            tailor_id,
            tailoring_total,
            &req.fabric_items,
            &deducted,
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE order_items
            SET item_status = 'DELIVERED',
                tailoring_accrued_at = NOW(),
                delivered_at = NOW(),
                delivered_by_user_id = $2,
                delivery_journal_entry_id = $3
            WHERE order_id = $1
            "#,
        )
        .bind(order_id)
        .bind(actor_user_id)
        .bind(je_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        sqlx::query(
            r#"
            INSERT INTO order_delivery_events (
                order_id, items_total_dzd, deposit_delta_dzd, cash_paid_dzd,
                concession_dzd, debt_created_dzd, notes, journal_entry_id, delivered_by_user_id
            ) VALUES ($1, $2, 0, $2, 0, 0, $3, $4, $5)
            "#,
        )
        .bind(order_id)
        .bind(total_amount)
        .bind(req.notes.as_deref())
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if !deducted.is_empty() {
            record_deducted_fabric_movements(
                tx,
                &deducted,
                FabricMovementType::OrderAllocation,
                "ORDER",
                Some(order_id),
                je_id,
                actor_user_id,
            )
            .await?;
        }

        if tailoring_total > 0 {
            sqlx::query(
                r#"
                INSERT INTO tailor_ledger_entries (
                    tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(tailor_id)
            .bind(TailorLedgerType::OrderAccrual)
            .bind(tailoring_total)
            .bind(primary_item_id)
            .bind(je_id)
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }

        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, order_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, 'IN', $2, $3, $4, $5)
            "#,
        )
        .bind(PaymentKind::DeliverySettlement)
        .bind(total_amount)
        .bind(order_id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        return fetch_order_with_items_tx(tx, order_id).await;
    }

    // Open bricole order (deposit + optional WIP fabric)
    let deposit = req.deposit_paid_dzd.as_i64();
    if deposit > total_amount {
        return Err(AppError::validation("العربون لا يمكن أن يتجاوز الإجمالي"));
    }

    let order_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO orders (
            order_type, status, customer_id, customer_name_snapshot, customer_phone_snapshot,
            fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
            shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
            due_date, notes, created_by_user_id
        )
        VALUES ($1, 'IN_PROGRESS', $2, $3, $4, $5, $6, $7, 0, $6, $8, $8, $9, $10, $11)
        RETURNING id
        "#,
    )
    .bind(OrderType::Bricole)
    .bind(customer_id)
    .bind(&cust_name)
    .bind(&cust_phone)
    .bind(fabric_total)
    .bind(tailoring_total)
    .bind(total_amount)
    .bind(deposit)
    .bind(req.due_date)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let _ = insert_bricole_items(
        tx,
        order_id,
        req.description.trim(),
        tailor_id,
        tailoring_total,
        &req.fabric_items,
        &deducted,
    )
    .await?;

    let jb = JournalEntryBuilder::new(
        JournalEventType::OrderCreatedDeposit,
        format!("إنشاء طلب بريكول للزبون {cust_name}"),
        "ORDER",
        Some(order_id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, deposit, None)
    .credit(coa::DEFERRED_DEPOSITS, deposit, None)
    .debit(coa::WIP_FABRIC, fabric_cogs_total, None)
    .credit(coa::FABRIC_INVENTORY, fabric_cogs_total, None);

    if !jb.is_empty() {
        let je_id = jb.post(tx).await?;
        if !deducted.is_empty() {
            record_deducted_fabric_movements(
                tx,
                &deducted,
                FabricMovementType::OrderAllocation,
                "ORDER",
                Some(order_id),
                je_id,
                actor_user_id,
            )
            .await?;
        }
        if deposit > 0 {
            sqlx::query(
                r#"
                INSERT INTO payment_records (
                    payment_kind, direction, amount_dzd, order_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, 'IN', $2, $3, $4, $5)
                "#,
            )
            .bind(PaymentKind::Deposit)
            .bind(deposit)
            .bind(order_id)
            .bind(je_id)
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    fetch_order_with_items_tx(tx, order_id).await
}

async fn insert_bricole_items(
    tx: &mut Transaction<'_, Postgres>,
    order_id: Uuid,
    description: &str,
    tailor_id: Uuid,
    tailoring_total: i64,
    fabric_inputs: &[crate::api::dto::common::BricoleFabricInput],
    deducted: &[crate::db::locking::DeductedFabricLine],
) -> Result<Uuid, AppError> {
    if deducted.is_empty() {
        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, description, tailor_id,
                tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 1, 'BRICOLE', $2, $3, $4, 0, $4)
            RETURNING id
            "#,
        )
        .bind(order_id)
        .bind(description)
        .bind(tailor_id)
        .bind(tailoring_total)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        return Ok(id);
    }

    let mut first_id = None;
    for (idx, d) in deducted.iter().enumerate() {
        let item_index = i16::try_from(idx + 1).map_err(|_| AppError::validation("عدد البنود كبير"))?;
        let line_tailoring = if idx == 0 { tailoring_total } else { 0 };
        let desc = fabric_inputs[idx]
            .description
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(description);

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, description,
                fabric_id, fabric_name_snapshot, length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            )
            VALUES ($1, $2, 'BRICOLE', $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 0, $12)
            RETURNING id
            "#,
        )
        .bind(order_id)
        .bind(item_index)
        .bind(desc)
        .bind(d.fabric_id)
        .bind(&d.fabric_name)
        .bind(d.length_cm.as_i32())
        .bind(d.purchase_price_per_meter_dzd.as_i64())
        .bind(d.sale_price_per_meter_dzd.as_i64())
        .bind(d.fabric_cogs_dzd.as_i64())
        .bind(d.fabric_sale_total_dzd.as_i64())
        .bind(tailor_id)
        .bind(line_tailoring)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if first_id.is_none() {
            first_id = Some(id);
        }
    }
    Ok(first_id.expect("non-empty deducted items"))
}

/// Case 3 (`TAILORING_ONLY`): Customer brings own fabric. Worker submits ONLY total amount.
/// Backend silently snapshots current `shop_settings` cut rule (`FIXED_DZD` or `PERCENTAGE_BPS`)
/// into `shop_share_total_dzd` and `tailor_share_total_dzd` (100% hidden from Worker DTO!).
pub async fn create_tailoring_only_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateTailoringOnlyOrderRequest,
) -> Result<OrderWithItems, AppError> {
    let (customer_id, cust_name, cust_phone) =
        find_or_create_customer(tx, &req.customer_name, req.customer_phone.as_deref()).await?;
    let tailor_id = get_default_tailor_id(tx).await?;

    let total_amount = req.total_amount_dzd.as_i64();
    let deposit = req.deposit_paid_dzd.as_i64();
    if deposit > total_amount {
        return Err(AppError::validation("العربون لا يمكن أن يتجاوز الإجمالي"));
    }

    let (share_mode, fixed_dzd, share_bps): (TailoringShareMode, i64, i32) = sqlx::query_as(
        r#"
        SELECT tailoring_only_share_mode, tailoring_only_share_fixed_dzd, tailoring_only_share_bps
        FROM shop_settings WHERE id = 1
        "#,
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (rule, param_snapshot) = match share_mode {
        TailoringShareMode::FixedDzd => (
            TailoringCutRule::FixedDzd(NonNegativeDzd::new(fixed_dzd).map_err(AppError::validation)?),
            i32::try_from(fixed_dzd).unwrap_or(i32::MAX),
        ),
        TailoringShareMode::PercentageBps => (
            TailoringCutRule::PercentageBps(BasisPoints::new(share_bps).map_err(AppError::validation)?),
            share_bps,
        ),
    };

    let (shop_share, tailor_share) = split_tailoring_only_amount(
        req.total_amount_dzd.as_non_negative(),
        rule,
    )
    .map_err(AppError::validation)?;

    let order_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO orders (
            order_type, status, customer_id, customer_name_snapshot, customer_phone_snapshot,
            fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
            shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
            due_date, notes, created_by_user_id
        )
        VALUES ($1, 'IN_PROGRESS', $2, $3, $4, 0, $5, $5, $6, $7, $8, $8, $9, $10, $11)
        RETURNING id
        "#,
    )
    .bind(OrderType::TailoringOnly)
    .bind(customer_id)
    .bind(&cust_name)
    .bind(&cust_phone)
    .bind(total_amount)
    .bind(shop_share.as_i64())
    .bind(tailor_share.as_i64())
    .bind(deposit)
    .bind(req.due_date)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let desc = req
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("خياطة فقط (قماش الزبون)");

    sqlx::query(
        r#"
        INSERT INTO order_items (
            order_id, item_index, item_kind, description, tailor_id, tailoring_price_dzd,
            shop_share_mode_snapshot, shop_share_param_snapshot, shop_share_dzd, tailor_share_dzd
        )
        VALUES ($1, 1, 'CUSTOMER_OWN_FABRIC', $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(order_id)
    .bind(desc)
    .bind(tailor_id)
    .bind(total_amount)
    .bind(share_mode)
    .bind(param_snapshot)
    .bind(shop_share.as_i64())
    .bind(tailor_share.as_i64())
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if deposit > 0 {
        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderCreatedDeposit,
            format!("عربون طلب خياطة فقط للزبون {cust_name}"),
            "ORDER",
            Some(order_id),
            actor_user_id,
            Some(idempotency_key),
        )
        .debit(coa::CASHBOX, deposit, None)
        .credit(coa::DEFERRED_DEPOSITS, deposit, None)
        .post(tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, order_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, 'IN', $2, $3, $4, $5)
            "#,
        )
        .bind(PaymentKind::Deposit)
        .bind(deposit)
        .bind(order_id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "TAILORING_ONLY_ORDER_CREATED",
        "ORDER",
        Some(order_id),
        None,
        None,
        Some(serde_json::json!({
            "total_amount_dzd": total_amount,
            "deposit_paid_dzd": deposit
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Unified Mixed Order (`CUSTOM_SHOP_FABRIC` + `CUSTOMER_OWN_FABRIC` + `BRICOLE` in ONE order):
/// - Deducts all shop fabrics in a single sorted Zero-Drift MWAC lock batch (`1210 -> 1230 WIP`).
/// - Applies the hidden Case 3 shop cut independently per `CUSTOMER_OWN_FABRIC` item.
/// - Derives header `order_type` automatically (`MIXED` whenever 2+ kinds are combined).
/// - Posts a single deposit (`1010 -> 2100`) and delivers with per-item revenue split (`4020/4025/4030`).
pub async fn create_unified_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    req: &CreateUnifiedOrderRequest,
) -> Result<OrderWithItems, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation(
            "يجب إضافة قطعة واحدة على الأقل داخل الطلب",
        ));
    }

    // 1. Validate every line item against its item_kind & collect fabric demands
    let mut demands: Vec<(Uuid, PositiveCm)> = Vec::new();
    let mut demand_idx_for_item: Vec<Option<usize>> = Vec::with_capacity(req.items.len());
    let mut has_custom = false;
    let mut has_own_fabric = false;
    let mut has_bricole = false;

    for (idx, item) in req.items.iter().enumerate() {
        let line_no = idx + 1;
        if item.description.trim().chars().count() < 2 {
            return Err(AppError::validation(format!(
                "وصف القطعة #{line_no} يجب أن يحتوي على حرفين على الأقل"
            )));
        }

        match item.item_kind {
            OrderItemKind::CustomShopFabric => {
                has_custom = true;
                let (fid, len) = match (item.fabric_id, item.length_cm) {
                    (Some(f), Some(l)) => (f, l),
                    _ => {
                        return Err(AppError::validation(format!(
                            "القطعة #{line_no} (قماش المحل) تتطلب اختيار القماش وتحديد الأمتار"
                        )));
                    }
                };
                let d_idx = demands.len();
                demands.push((fid, len));
                demand_idx_for_item.push(Some(d_idx));
            }
            OrderItemKind::CustomerOwnFabric => {
                has_own_fabric = true;
                if item.fabric_id.is_some() || item.length_cm.is_some() {
                    return Err(AppError::validation(format!(
                        "القطعة #{line_no} (قماش الزبون) لا تخصم قماشاً من مخزون المحل"
                    )));
                }
                if item.tailoring_price_dzd.as_i64() <= 0 {
                    return Err(AppError::validation(format!(
                        "القطعة #{line_no} (قماش الزبون) تتطلب سعر خياطة أكبر من الصفر"
                    )));
                }
                demand_idx_for_item.push(None);
            }
            OrderItemKind::Bricole => {
                has_bricole = true;
                match (item.fabric_id, item.length_cm) {
                    (Some(f), Some(l)) => {
                        let d_idx = demands.len();
                        demands.push((f, l));
                        demand_idx_for_item.push(Some(d_idx));
                    }
                    (None, None) => {
                        if item.tailoring_price_dzd.as_i64() <= 0 {
                            return Err(AppError::validation(format!(
                                "البريكول #{line_no} يجب أن يحتوي على تكلفة عمل أو قطعة قماش"
                            )));
                        }
                        demand_idx_for_item.push(None);
                    }
                    _ => {
                        return Err(AppError::validation(format!(
                            "البريكول #{line_no}: يجب تحديد القماش والأمتار معاً أو تركهما فارغين"
                        )));
                    }
                }
            }
        }
    }

    let (customer_id, cust_name, cust_phone) =
        find_or_create_customer(tx, &req.customer_name, req.customer_phone.as_deref()).await?;
    let tailor_id = get_default_tailor_id(tx).await?;

    // 2. Load hidden Case 3 shop cut rule if any CUSTOMER_OWN_FABRIC item exists
    let cut_rule_opt: Option<(TailoringShareMode, TailoringCutRule, i32)> = if has_own_fabric {
        let (share_mode, fixed_dzd, share_bps): (TailoringShareMode, i64, i32) = sqlx::query_as(
            r#"
            SELECT tailoring_only_share_mode, tailoring_only_share_fixed_dzd, tailoring_only_share_bps
            FROM shop_settings WHERE id = 1
            "#,
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let (rule, param_snapshot) = match share_mode {
            TailoringShareMode::FixedDzd => (
                TailoringCutRule::FixedDzd(
                    NonNegativeDzd::new(fixed_dzd).map_err(AppError::validation)?,
                ),
                i32::try_from(fixed_dzd).unwrap_or(i32::MAX),
            ),
            TailoringShareMode::PercentageBps => (
                TailoringCutRule::PercentageBps(
                    BasisPoints::new(share_bps).map_err(AppError::validation)?,
                ),
                share_bps,
            ),
        };
        Some((share_mode, rule, param_snapshot))
    } else {
        None
    };

    // 3. Deduct all shop fabrics in ONE sorted atomic batch (prevents deadlocks & 1-DZD drift)
    let deducted = if demands.is_empty() {
        Vec::new()
    } else {
        lock_and_deduct_fabrics_mwac(tx, &demands).await?
    };

    // 4. Compute exact integer totals & per-item hidden shop cuts
    let mut fabric_total: i64 = 0;
    let mut tailoring_total: i64 = 0;
    let mut shop_share_total: i64 = 0;
    let mut tailor_share_total: i64 = 0;
    let mut fabric_cogs_total: i64 = 0;
    let mut item_splits: Vec<(Option<TailoringShareMode>, Option<i32>, i64, i64)> =
        Vec::with_capacity(req.items.len());

    for (idx, item) in req.items.iter().enumerate() {
        if let Some(d_idx) = demand_idx_for_item[idx] {
            let d = &deducted[d_idx];
            fabric_total = fabric_total
                .checked_add(d.fabric_sale_total_dzd.as_i64())
                .ok_or_else(|| AppError::validation("Overflow في إجمالي القماش"))?;
            fabric_cogs_total = fabric_cogs_total
                .checked_add(d.fabric_cogs_dzd.as_i64())
                .ok_or_else(|| AppError::validation("Overflow في تكلفة القماش"))?;
        }

        let tail_amt = item.tailoring_price_dzd.as_i64();
        tailoring_total = tailoring_total
            .checked_add(tail_amt)
            .ok_or_else(|| AppError::validation("Overflow في إجمالي الخياطة"))?;

        if item.item_kind == OrderItemKind::CustomerOwnFabric {
            let (mode, rule, param_snap) =
                cut_rule_opt.expect("cut_rule_opt loaded when has_own_fabric is true");
            let (shop_s, tailor_s) = split_tailoring_only_amount(item.tailoring_price_dzd, rule)
                .map_err(AppError::validation)?;
            let s_val = shop_s.as_i64();
            let t_val = tailor_s.as_i64();
            shop_share_total = shop_share_total
                .checked_add(s_val)
                .ok_or_else(|| AppError::validation("Overflow في حصة المحل"))?;
            tailor_share_total = tailor_share_total
                .checked_add(t_val)
                .ok_or_else(|| AppError::validation("Overflow في حصة الخياطة"))?;
            item_splits.push((Some(mode), Some(param_snap), s_val, t_val));
        } else {
            tailor_share_total = tailor_share_total
                .checked_add(tail_amt)
                .ok_or_else(|| AppError::validation("Overflow في حصة الخياطة"))?;
            item_splits.push((None, None, 0, tail_amt));
        }
    }

    let total_amount = fabric_total
        .checked_add(tailoring_total)
        .ok_or_else(|| AppError::validation("Overflow في الإجمالي"))?;
    if total_amount <= 0 {
        return Err(AppError::validation(
            "إجمالي الطلب يجب أن يكون أكبر من الصفر",
        ));
    }

    let deposit = req.deposit_paid_dzd.as_i64();
    if deposit > total_amount {
        return Err(AppError::validation(
            "العربون لا يمكن أن يتجاوز إجمالي الطلب",
        ));
    }

    let kinds_count = u8::from(has_custom) + u8::from(has_own_fabric) + u8::from(has_bricole);
    let header_order_type = if kinds_count > 1 {
        OrderType::Mixed
    } else if has_custom {
        OrderType::CustomOrder
    } else if has_own_fabric {
        OrderType::TailoringOnly
    } else {
        OrderType::Bricole
    };

    let order_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO orders (
            order_type, status, customer_id, customer_name_snapshot, customer_phone_snapshot,
            fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
            shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
            due_date, notes, created_by_user_id
        )
        VALUES ($1, 'IN_PROGRESS', $2, $3, $4, $5, $6, $7, $8, $9, $10, $10, $11, $12, $13)
        RETURNING id
        "#,
    )
    .bind(header_order_type)
    .bind(customer_id)
    .bind(&cust_name)
    .bind(&cust_phone)
    .bind(fabric_total)
    .bind(tailoring_total)
    .bind(total_amount)
    .bind(shop_share_total)
    .bind(tailor_share_total)
    .bind(deposit)
    .bind(req.due_date)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    for (idx, item) in req.items.iter().enumerate() {
        let item_index =
            i16::try_from(idx + 1).map_err(|_| AppError::validation("عدد البنود كبير"))?;
        let measurements = item
            .measurements
            .clone()
            .unwrap_or_else(|| serde_json::json!({}));
        let (mode_snap, param_snap, shop_s, tailor_s) = item_splits[idx];

        let (fid, fname, len_cm, buy_snap, sell_snap, cost_tot, sale_tot) =
            if let Some(d_idx) = demand_idx_for_item[idx] {
                let d = &deducted[d_idx];
                (
                    Some(d.fabric_id),
                    Some(d.fabric_name.as_str()),
                    d.length_cm.as_i32(),
                    d.purchase_price_per_meter_dzd.as_i64(),
                    d.sale_price_per_meter_dzd.as_i64(),
                    d.fabric_cogs_dzd.as_i64(),
                    d.fabric_sale_total_dzd.as_i64(),
                )
            } else {
                (None, None, 0, 0, 0, 0, 0)
            };

        sqlx::query(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, description, measurements,
                fabric_id, fabric_name_snapshot, length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd,
                shop_share_mode_snapshot, shop_share_param_snapshot, shop_share_dzd, tailor_share_dzd
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            "#,
        )
        .bind(order_id)
        .bind(item_index)
        .bind(item.item_kind)
        .bind(item.description.trim())
        .bind(measurements)
        .bind(fid)
        .bind(fname)
        .bind(len_cm)
        .bind(buy_snap)
        .bind(sell_snap)
        .bind(cost_tot)
        .bind(sale_tot)
        .bind(tailor_id)
        .bind(item.tailoring_price_dzd.as_i64())
        .bind(mode_snap)
        .bind(param_snap)
        .bind(shop_s)
        .bind(tailor_s)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    let jb = JournalEntryBuilder::new(
        JournalEventType::OrderCreatedDeposit,
        format!("إنشاء طلب شامل للزبون {cust_name}"),
        "ORDER",
        Some(order_id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, deposit, Some("عربون طلب شامل"))
    .credit(coa::DEFERRED_DEPOSITS, deposit, None)
    .debit(coa::WIP_FABRIC, fabric_cogs_total, Some("قماش محجوز للطلب الشامل"))
    .credit(coa::FABRIC_INVENTORY, fabric_cogs_total, None);

    if !jb.is_empty() {
        let je_id = jb.post(tx).await?;
        if !deducted.is_empty() {
            record_deducted_fabric_movements(
                tx,
                &deducted,
                FabricMovementType::OrderAllocation,
                "ORDER",
                Some(order_id),
                je_id,
                actor_user_id,
            )
            .await?;
        }
        if deposit > 0 {
            sqlx::query(
                r#"
                INSERT INTO payment_records (
                    payment_kind, direction, amount_dzd, order_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, 'IN', $2, $3, $4, $5)
                "#,
            )
            .bind(PaymentKind::Deposit)
            .bind(deposit)
            .bind(order_id)
            .bind(je_id)
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "UNIFIED_ORDER_CREATED",
        "ORDER",
        Some(order_id),
        None,
        None,
        Some(serde_json::json!({
            "order_type": header_order_type,
            "items_count": req.items.len(),
            "fabric_total_dzd": fabric_total,
            "tailoring_total_dzd": tailoring_total,
            "total_amount_dzd": total_amount,
            "deposit_paid_dzd": deposit
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Adds an additional deposit payment to an open order (`IN_PROGRESS | READY_FOR_PICKUP | PARTIALLY_DELIVERED`).
pub async fn add_order_deposit_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &AddOrderDepositRequest,
) -> Result<OrderWithItems, AppError> {
    let (status, total_amount, current_deposit, current_unapplied, delivered_total, cancelled_total, cust_name): (
        OrderStatus,
        i64,
        i64,
        i64,
        i64,
        i64,
        String,
    ) = sqlx::query_as(
        r#"
        SELECT status, total_amount_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
               delivered_items_total_dzd, cancelled_items_total_dzd, customer_name_snapshot
        FROM orders WHERE id = $1 FOR UPDATE
        "#,
    )
    .bind(order_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if !can_add_order_deposit(status) {
        return Err(AppError::invalid_transition(
            "لا يمكن إضافة عربون لطلب مُسلّم بالكامل أو ملغى",
        ));
    }

    let added = req.amount_dzd.as_i64();
    let new_deposit = current_deposit
        .checked_add(added)
        .ok_or_else(|| AppError::validation("Overflow في العربون"))?;
    let new_unapplied = current_unapplied
        .checked_add(added)
        .ok_or_else(|| AppError::validation("Overflow في رصيد العربون"))?;

    let remaining_undelivered_total = total_amount - delivered_total - cancelled_total;
    if new_unapplied > remaining_undelivered_total {
        return Err(AppError::validation(format!(
            "رصيد العربون بعد الدفعة ({new_unapplied} دج) يتجاوز قيمة القطع المتبقية ({remaining_undelivered_total} دج)"
        )));
    }
    if new_deposit > total_amount {
        return Err(AppError::validation(format!(
            "مجموع العربون ({new_deposit} دج) يتجاوز إجمالي الطلب ({total_amount} دج)"
        )));
    }

    let je_id = JournalEntryBuilder::new(
        JournalEventType::OrderAdditionalDeposit,
        format!("دفعة عربون إضافية للطلب ({cust_name})"),
        "ORDER",
        Some(order_id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, added, req.notes.as_deref())
    .credit(coa::DEFERRED_DEPOSITS, added, None)
    .post(tx)
    .await?;

    sqlx::query(
        "UPDATE orders SET deposit_paid_dzd = $2, unapplied_deposit_dzd = $3, updated_at = NOW() WHERE id = $1",
    )
    .bind(order_id)
    .bind(new_deposit)
    .bind(new_unapplied)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO payment_records (
            payment_kind, direction, amount_dzd, order_id, journal_entry_id, notes, created_by_user_id
        ) VALUES ($1, 'IN', $2, $3, $4, $5, $6)
        "#,
    )
    .bind(PaymentKind::AdditionalDeposit)
    .bind(added)
    .bind(order_id)
    .bind(je_id)
    .bind(req.notes.as_deref())
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Marks all remaining unfinished (`IN_PROGRESS` or `IN_ALTERATION`) items of an open order as `READY`.
/// Accrues tailoring share into `1235 WIP_TAILORING` / `2200 TAILOR_PAYABLE` ONLY for items
/// whose tailoring has NOT yet been accrued (`tailoring_accrued_at IS NULL`) — guaranteed idempotent!
pub async fn update_order_status_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &UpdateOrderStatusRequest,
) -> Result<OrderWithItems, AppError> {
    if req.status != OrderStatus::ReadyForPickup {
        return Err(AppError::validation(
            "لتسليم الطلب استخدم /deliver أو /deliver-items وللإلغاء استخدم /cancel؛ هذا المسار ينقل القطع المتبقية إلى جاهز فقط",
        ));
    }

    let current: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if matches!(current, OrderStatus::Delivered | OrderStatus::Cancelled) {
        return Err(AppError::invalid_transition(
            "لا يمكن تجهيز طلب مُسلّم بالكامل أو ملغى",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let pending_items: Vec<&OrderItemRow> = order_full
        .items
        .iter()
        .filter(|i| can_mark_item_ready(i.item_status))
        .collect();

    if pending_items.is_empty() {
        return Err(AppError::invalid_transition(
            "لا توجد قطع قيد التنفيذ أو قيد التعديل لتجهيزها في هذا الطلب",
        ));
    }

    // Only accrue 1235/2200 for items not yet accrued!
    let unaccrued_items: Vec<&OrderItemRow> = pending_items
        .iter()
        .copied()
        .filter(|i| i.tailoring_accrued_at.is_none() && i.tailor_share_dzd > 0)
        .collect();
    let newly_accrued_tailor_total: i64 = unaccrued_items.iter().map(|i| i.tailor_share_dzd).sum();

    let mut ready_je_id: Option<Uuid> = None;
    if newly_accrued_tailor_total > 0 {
        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderMarkedReady,
            format!(
                "جاهزية الطلب #{} ({}) — ترحيل الخياطة للتوزيع",
                order_full.order.order_number, order_full.order.customer_name_snapshot
            ),
            "ORDER",
            Some(order_id),
            actor_user_id,
            Some(idempotency_key),
        )
        .debit(coa::WIP_TAILORING, newly_accrued_tailor_total, None)
        .credit(coa::TAILOR_PAYABLE, newly_accrued_tailor_total, None)
        .post(tx)
        .await?;

        for item in &unaccrued_items {
            sqlx::query(
                r#"
                INSERT INTO tailor_ledger_entries (
                    tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(item.tailor_id)
            .bind(TailorLedgerType::OrderAccrual)
            .bind(item.tailor_share_dzd)
            .bind(item.id)
            .bind(je_id)
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
        ready_je_id = Some(je_id);
    }

    for item in &pending_items {
        let was_alteration = item.item_status == OrderItemStatus::InAlteration;
        let newly_accrued = item.tailoring_accrued_at.is_none();

        sqlx::query(
            r#"
            UPDATE order_items
            SET item_status = 'READY',
                wip_tailoring_cost_dzd = CASE WHEN $2 THEN tailor_share_dzd ELSE wip_tailoring_cost_dzd END,
                tailoring_accrued_at = COALESCE(tailoring_accrued_at, NOW()),
                ready_at = COALESCE(ready_at, NOW()),
                ready_journal_entry_id = COALESCE(ready_journal_entry_id, $3)
            WHERE id = $1
            "#,
        )
        .bind(item.id)
        .bind(newly_accrued)
        .bind(ready_je_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if was_alteration {
            sqlx::query(
                r#"
                INSERT INTO order_item_alteration_logs (
                    order_id, order_item_id, event_kind, was_delivered_before, reason_note, actor_user_id
                ) VALUES ($1, $2, 'ALTERATION_FINISHED', $3, NULL, $4)
                "#,
            )
            .bind(order_id)
            .bind(item.id)
            .bind(item.delivered_at.is_some())
            .bind(actor_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    sqlx::query(
        r#"
        UPDATE orders
        SET tailoring_accrued_at = CASE WHEN $2::UUID IS NOT NULL THEN COALESCE(tailoring_accrued_at, NOW()) ELSE tailoring_accrued_at END,
            ready_journal_entry_id = COALESCE(ready_journal_entry_id, $2)
        WHERE id = $1
        "#,
    )
    .bind(order_id)
    .bind(ready_je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let next_status = recompute_order_status_tx(tx, order_id).await?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "ORDER_MARKED_READY",
        "ORDER",
        Some(order_id),
        None,
        Some(serde_json::json!({ "status": current })),
        Some(serde_json::json!({
            "status": next_status,
            "items_marked_ready": pending_items.len(),
            "wip_tailoring_accrued_dzd": newly_accrued_tailor_total
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Marks a SINGLE piece (`order_items`) as `READY` independently of sibling pieces.
/// - From `IN_PROGRESS`: accrues ONLY this piece's `tailor_share_dzd` into `1235 WIP_TAILORING / 2200 TAILOR_PAYABLE`
///   so Admin can allocate & pay the tailor immediately at settlement time without waiting for unfinished sibling pieces!
/// - From `IN_ALTERATION`: finishes the free rework cycle with ZERO duplicate financial entry (`tailoring_accrued_at` already set).
pub async fn mark_order_item_ready_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    order_id: Uuid,
    item_id: Uuid,
) -> Result<OrderWithItems, AppError> {
    // Global Lock Order Level 2: lock parent order FOR UPDATE
    let order_exists: Option<OrderStatus> =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

    let order_status =
        order_exists.ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;
    if order_status == OrderStatus::Cancelled {
        return Err(AppError::invalid_transition(
            "الطلب ملغى ولا يمكن تجهيز قطعه",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let item = order_full
        .items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::NotFound("القطعة غير موجودة داخل هذا الطلب".to_string()))?;

    if !can_mark_item_ready(item.item_status) {
        return Err(AppError::invalid_transition(
            "هذه القطعة جاهزة أو مُسلّمة مسبقاً ولا يمكن تجهيزها مرة أخرى",
        ));
    }

    let was_alteration = item.item_status == OrderItemStatus::InAlteration;
    let needs_accrual = item.tailoring_accrued_at.is_none();
    let mut ready_je_id: Option<Uuid> = None;

    if needs_accrual && item.tailor_share_dzd > 0 {
        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderItemReady,
            format!(
                "جاهزية قطعة #{} من الطلب #{} ({}): {}",
                item.item_index,
                order_full.order.order_number,
                order_full.order.customer_name_snapshot,
                item.description
            ),
            "ORDER_ITEM",
            Some(item.id),
            actor_user_id,
            Some(idempotency_key),
        )
        .debit(coa::WIP_TAILORING, item.tailor_share_dzd, None)
        .credit(coa::TAILOR_PAYABLE, item.tailor_share_dzd, None)
        .post(tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (
                tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(item.tailor_id)
        .bind(TailorLedgerType::OrderAccrual)
        .bind(item.tailor_share_dzd)
        .bind(item.id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        ready_je_id = Some(je_id);
    }

    sqlx::query(
        r#"
        UPDATE order_items
        SET item_status = 'READY',
            wip_tailoring_cost_dzd = CASE WHEN $2 THEN tailor_share_dzd ELSE wip_tailoring_cost_dzd END,
            tailoring_accrued_at = COALESCE(tailoring_accrued_at, NOW()),
            ready_at = COALESCE(ready_at, NOW()),
            ready_journal_entry_id = COALESCE(ready_journal_entry_id, $3)
        WHERE id = $1
        "#,
    )
    .bind(item.id)
    .bind(needs_accrual)
    .bind(ready_je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if was_alteration {
        sqlx::query(
            r#"
            INSERT INTO order_item_alteration_logs (
                order_id, order_item_id, event_kind, was_delivered_before, reason_note, actor_user_id
            ) VALUES ($1, $2, 'ALTERATION_FINISHED', $3, NULL, $4)
            "#,
        )
        .bind(order_id)
        .bind(item.id)
        .bind(item.delivered_at.is_some())
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    let next_order_status = recompute_order_status_tx(tx, order_id).await?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        if was_alteration {
            "ORDER_ITEM_ALTERATION_FINISHED"
        } else {
            "ORDER_ITEM_MARKED_READY"
        },
        "ORDER_ITEM",
        Some(item.id),
        None,
        Some(serde_json::json!({ "item_status": item.item_status })),
        Some(serde_json::json!({
            "item_status": "READY",
            "order_status": next_order_status,
            "wip_tailoring_accrued_dzd": if needs_accrual { item.tailor_share_dzd } else { 0 }
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Sends a `READY` (pre-delivery fitting) or `DELIVERED` (post-delivery return) item back
/// to the workshop for free alteration (`IN_ALTERATION`).
/// Strictly ZERO financial mutation — preserves all revenue, COGS, WIP, and tailor balances!
pub async fn send_item_to_alteration_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    order_id: Uuid,
    item_id: Uuid,
    req: &SendItemAlterationRequest,
) -> Result<OrderWithItems, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation(
            "سبب التعديل إجباري (3 أحرف على الأقل، مثلاً: تقصير أو تضييق)",
        ));
    }

    let order_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if order_status == OrderStatus::Cancelled {
        return Err(AppError::invalid_transition(
            "لا يمكن إرجاع قطعة للتعديل في طلب ملغى",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let item = order_full
        .items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::NotFound("القطعة غير موجودة داخل هذا الطلب".to_string()))?;

    if !can_send_item_to_alteration(item.item_status) {
        return Err(AppError::invalid_transition(
            "يمكن إرجاع القطعة للتعديل فقط عندما تكون جاهزة أو مُسلّمة",
        ));
    }

    let was_delivered_before = item.delivered_at.is_some();

    sqlx::query(
        r#"
        UPDATE order_items
        SET item_status = 'IN_ALTERATION',
            alteration_count = alteration_count + 1,
            last_alteration_note = $2
        WHERE id = $1
        "#,
    )
    .bind(item.id)
    .bind(clean_reason)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO order_item_alteration_logs (
            order_id, order_item_id, event_kind, was_delivered_before, reason_note, actor_user_id
        ) VALUES ($1, $2, 'SENT_TO_ALTERATION', $3, $4, $5)
        "#,
    )
    .bind(order_id)
    .bind(item.id)
    .bind(was_delivered_before)
    .bind(clean_reason)
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let next_order_status = recompute_order_status_tx(tx, order_id).await?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "ORDER_ITEM_SENT_TO_ALTERATION",
        "ORDER_ITEM",
        Some(item.id),
        Some(clean_reason),
        Some(serde_json::json!({ "item_status": item.item_status })),
        Some(serde_json::json!({
            "item_status": "IN_ALTERATION",
            "was_delivered_before": was_delivered_before,
            "order_status": next_order_status
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

/// Hands back an ALREADY-DELIVERED item after its post-delivery alteration finished (`READY -> DELIVERED`).
/// Strictly ZERO financial mutation — financial settlement happened on initial delivery!
pub async fn redeliver_altered_item_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    order_id: Uuid,
    item_id: Uuid,
) -> Result<OrderWithItems, AppError> {
    let _order_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let item = order_full
        .items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::NotFound("القطعة غير موجودة داخل هذا الطلب".to_string()))?;

    if item.delivered_at.is_none() || item.item_status != OrderItemStatus::Ready {
        return Err(AppError::invalid_transition(
            "إعادة التسليم بعد التعديل تخص فقط قطعة مُسلّمة سابقاً وجاهزة بعد التعديل",
        ));
    }

    sqlx::query(
        r#"
        UPDATE order_items
        SET item_status = 'DELIVERED',
            last_redelivered_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(item.id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO order_item_alteration_logs (
            order_id, order_item_id, event_kind, was_delivered_before, reason_note, actor_user_id
        ) VALUES ($1, $2, 'REDELIVERED_AFTER_ALTERATION', TRUE, NULL, $3)
        "#,
    )
    .bind(order_id)
    .bind(item.id)
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "ORDER_ITEM_REDELIVERED_AFTER_ALTERATION",
        "ORDER_ITEM",
        Some(item.id),
        None,
        Some(serde_json::json!({ "item_status": "READY" })),
        Some(serde_json::json!({ "item_status": "DELIVERED" })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}

