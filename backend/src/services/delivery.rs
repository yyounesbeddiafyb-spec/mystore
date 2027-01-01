use std::collections::HashSet;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::common::{DeliverOrderItemsRequest, DeliverOrderRequest};
use crate::db::audit::record_audit_log;
use crate::domain::{
    money::{BasisPoints, NonNegativeDzd},
    pricing::calc_max_worker_concession_dzd,
    roles::{
        DebtSourceType, DebtStatus, JournalEventType, OrderItemKind, OrderItemStatus, OrderStatus,
        PaymentKind, TailorLedgerType, UserRole,
    },
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::orders::{OrderItemRow, OrderWithItems, fetch_order_with_items_tx};

/// Delivers & settles ALL remaining undelivered items of an open Order.
/// Delegates directly to `deliver_order_items_tx` so full and partial deliveries share
/// one exact, zero-error double-entry accounting engine.
pub async fn deliver_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &DeliverOrderRequest,
) -> Result<OrderWithItems, AppError> {
    let locked_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if matches!(locked_status, OrderStatus::Delivered | OrderStatus::Cancelled) {
        return Err(AppError::invalid_transition(
            "الطلب مُسلّم أو ملغى مسبقاً ولا يمكن تسليمه مرة أخرى",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let remaining_ids: Vec<Uuid> = order_full
        .items
        .iter()
        .filter(|i| i.delivered_at.is_none() && i.item_status != OrderItemStatus::Cancelled)
        .map(|i| i.id)
        .collect();

    if remaining_ids.is_empty() {
        return Err(AppError::invalid_transition(
            "لا توجد قطع متبقية للتسليم في هذا الطلب",
        ));
    }

    let unified_req = DeliverOrderItemsRequest {
        item_ids: remaining_ids,
        delivery_cash_paid_dzd: req.delivery_cash_paid_dzd,
        delivery_concession_dzd: req.delivery_concession_dzd,
        concession_reason: req.concession_reason.clone(),
        debt_created_dzd: req.debt_created_dzd,
        debt_due_date: req.debt_due_date,
        hold_until_date: None,
        notes: req.notes.clone(),
    };

    deliver_order_items_tx(
        tx,
        actor_user_id,
        actor_role,
        idempotency_key,
        order_id,
        &unified_req,
    )
    .await
}

/// Partial OR Final delivery of selected undelivered items (`POST /api/v1/orders/{id}/deliver-items`):
/// - Recognizes Revenue (`4020/4025/4030`) and COGS (`5010/5015`) strictly for the SELECTED items handed over.
/// - Preserves any unused/excess customer deposit in `2100 DEFERRED_DEPOSITS` (`unapplied_deposit_dzd`)
///   for the remaining held pieces (`PARTIALLY_DELIVERED`).
/// - Allows credit (`1100`) on partial pickup when `(unapplied_deposit + cash + concession) < selected_total`,
///   enforcing zero-sum settlement with `unapplied_deposit = 0`.
/// - Prevents delivering items currently `IN_ALTERATION`, `DELIVERED`, or `CANCELLED`.
/// - Anti-Oracle cap: `max_worker_concession_bps` is computed strictly on public `selected_total`.
pub async fn deliver_order_items_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &DeliverOrderItemsRequest,
) -> Result<OrderWithItems, AppError> {
    if req.item_ids.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار قطعة واحدة على الأقل للتسليم",
        ));
    }

    // Global Lock Order Level 2: lock orders FOR UPDATE
    let locked_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if matches!(locked_status, OrderStatus::Delivered | OrderStatus::Cancelled) {
        return Err(AppError::invalid_transition(
            "الطلب مُسلّم بالكامل أو ملغى ولا يمكن تسليم قطع منه",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let order = &order_full.order;

    let mut seen_ids = HashSet::with_capacity(req.item_ids.len());
    for id in &req.item_ids {
        if !seen_ids.insert(*id) {
            return Err(AppError::validation("تم تكرار نفس القطعة في طلب التسليم"));
        }
    }

    let undelivered_items: Vec<&OrderItemRow> = order_full
        .items
        .iter()
        .filter(|i| i.delivered_at.is_none() && i.item_status != OrderItemStatus::Cancelled)
        .collect();

    let mut selected_items: Vec<&OrderItemRow> = Vec::with_capacity(req.item_ids.len());
    for req_id in &req.item_ids {
        let item = order_full
            .items
            .iter()
            .find(|i| i.id == *req_id)
            .ok_or_else(|| AppError::NotFound("إحدى القطع المختارة غير موجودة في هذا الطلب".to_string()))?;

        if item.delivered_at.is_some() || item.item_status == OrderItemStatus::Delivered {
            return Err(AppError::invalid_transition(format!(
                "القطعة #{} ({}) مُسلّمة مسبقاً",
                item.item_index, item.description
            )));
        }
        if item.item_status == OrderItemStatus::Cancelled {
            return Err(AppError::invalid_transition(format!(
                "القطعة #{} ({}) ملغاة ولا يمكن تسليمها",
                item.item_index, item.description
            )));
        }
        if item.item_status == OrderItemStatus::InAlteration {
            return Err(AppError::invalid_transition(format!(
                "القطعة #{} ({}) قيد التعديل حالياً؛ انقلها إلى جاهزة قبل التسليم",
                item.item_index, item.description
            )));
        }
        selected_items.push(item);
    }

    let selected_total: i64 = selected_items
        .iter()
        .map(|i| i.fabric_sale_total_dzd + i.tailoring_price_dzd)
        .sum();
    let all_undelivered_total: i64 = undelivered_items
        .iter()
        .map(|i| i.fabric_sale_total_dzd + i.tailoring_price_dzd)
        .sum();
    let remaining_held_total = all_undelivered_total - selected_total;
    let is_final_delivery = selected_items.len() == undelivered_items.len();

    let old_unapplied = order.unapplied_deposit_dzd;
    let cash = req.delivery_cash_paid_dzd.as_i64();
    let concession = req.delivery_concession_dzd.as_i64();
    let debt = req.debt_created_dzd.as_i64();

    if concession > selected_total {
        return Err(AppError::validation(format!(
            "التخفيض ({concession} دج) لا يمكن أن يتجاوز قيمة القطع المُسلّمة ({selected_total} دج)"
        )));
    }

    let clean_concession_reason = req
        .concession_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if concession > 0 {
        if clean_concession_reason
            .as_deref()
            .map(|s| s.chars().count())
            .unwrap_or(0)
            < 3
        {
            return Err(AppError::validation(
                "سبب التخفيض عند التسليم إجباري (3 أحرف على الأقل)",
            ));
        }

        if actor_role == UserRole::Worker {
            let cap_bps_opt: Option<i32> =
                sqlx::query_scalar("SELECT max_worker_concession_bps FROM shop_settings WHERE id = 1")
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(AppError::from_db_err)?;

            if let Some(cap_bps) = cap_bps_opt {
                // Anti-Oracle: strictly tied to public selected_total, NEVER shop_share_dzd!
                let max_allowed = calc_max_worker_concession_dzd(
                    NonNegativeDzd::new(selected_total).map_err(AppError::validation)?,
                    BasisPoints::new(cap_bps).map_err(AppError::validation)?,
                )
                .map_err(AppError::validation)?
                .as_i64();
                if concession > max_allowed {
                    return Err(AppError::Unprocessable {
                        code: "CONCESSION_LIMIT_EXCEEDED",
                        message: format!(
                            "التخفيض المطلوب ({concession} دج) يتجاوز الحد الأقصى المسموح للعامل ({max_allowed} دج)"
                        ),
                    });
                }
            }
        }
    }

    // Exact settlement math across Final vs Partial Delivery
    let new_unapplied: i64 = if is_final_delivery {
        let remaining = selected_total - old_unapplied;
        if cash + concession + debt != remaining {
            return Err(AppError::validation(format!(
                "مجموع المقبوض ({cash}) + التخفيض ({concession}) + الدين ({debt}) يجب أن يساوي المتبقي ({remaining} دج)"
            )));
        }
        0
    } else if debt > 0 {
        // Shortfall settled via credit: unapplied deposit must be fully consumed (cannot hold deposit & debt simultaneously)
        if old_unapplied + cash + concession + debt != selected_total {
            return Err(AppError::validation(format!(
                "عند تسجيل دين في التسليم الجزئي يجب أن يساوي العربون ({old_unapplied}) + المقبوض ({cash}) + التخفيض ({concession}) + الدين ({debt}) قيمة القطع المختارة ({selected_total} دج)"
            )));
        }
        0
    } else {
        let available = old_unapplied + cash + concession;
        if available < selected_total {
            let shortfall = selected_total - available;
            return Err(AppError::validation(format!(
                "المبلغ المغطى ({available} دج) أقل من قيمة القطع المختارة ({selected_total} دج) بفارق {shortfall} دج؛ أكمل المقبوض أو سجّل الفارق كدين/تخفيض"
            )));
        }
        let leftover = available - selected_total;
        if leftover > remaining_held_total {
            return Err(AppError::validation(format!(
                "الفائض المرحّل كعربون ({leftover} دج) يتجاوز قيمة القطع المتبقية في المحل ({remaining_held_total} دج)"
            )));
        }
        leftover
    };

    // Net change in 2100 DEFERRED_DEPOSITS:
    // negative => deposit consumed (Debit 2100); positive => extra cash parked as deposit (Credit 2100)
    let deposit_delta = new_unapplied - old_unapplied;

    // Per-item Revenue & COGS for SELECTED items only
    let rev_4020_fabric: i64 = selected_items.iter().map(|i| i.fabric_sale_total_dzd).sum();
    let rev_4025_custom_bricole_tailoring: i64 = selected_items
        .iter()
        .filter(|i| i.item_kind != OrderItemKind::CustomerOwnFabric)
        .map(|i| i.tailoring_price_dzd)
        .sum();
    let rev_4030_tailoring_only: i64 = selected_items
        .iter()
        .filter(|i| i.item_kind == OrderItemKind::CustomerOwnFabric)
        .map(|i| i.tailoring_price_dzd)
        .sum();
    let fabric_cogs: i64 = selected_items.iter().map(|i| i.fabric_cost_total_dzd).sum();

    let wip_tailoring_cleared: i64 = selected_items
        .iter()
        .filter(|i| i.tailoring_accrued_at.is_some())
        .map(|i| i.wip_tailoring_cost_dzd)
        .sum();
    let direct_tailoring_items: Vec<&OrderItemRow> = selected_items
        .iter()
        .copied()
        .filter(|i| i.tailoring_accrued_at.is_none() && i.tailor_share_dzd > 0)
        .collect();
    let direct_tailoring_accrual: i64 = direct_tailoring_items
        .iter()
        .map(|i| i.tailor_share_dzd)
        .sum();

    let event_type = if is_final_delivery {
        JournalEventType::OrderDelivered
    } else {
        JournalEventType::OrderPartialDelivered
    };
    let desc = if is_final_delivery {
        format!(
            "تسليم الطلب #{} ({})",
            order.order_number, order.customer_name_snapshot
        )
    } else {
        format!(
            "تسليم جزئي ({} قطعة) للطلب #{} ({})",
            selected_items.len(),
            order.order_number,
            order.customer_name_snapshot
        )
    };

    let mut jb = JournalEntryBuilder::new(
        event_type,
        desc,
        "ORDER",
        Some(order.id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, cash, None)
    .debit(
        coa::SALES_CONCESSIONS,
        concession,
        clean_concession_reason.as_deref(),
    )
    .debit(coa::ACCOUNTS_RECEIVABLE, debt, None);

    if deposit_delta < 0 {
        jb = jb.debit(coa::DEFERRED_DEPOSITS, -deposit_delta, None);
    } else if deposit_delta > 0 {
        jb = jb.credit(coa::DEFERRED_DEPOSITS, deposit_delta, None);
    }

    jb = jb
        .credit(coa::CUSTOM_BRICOLE_FABRIC_REV, rev_4020_fabric, None)
        .credit(
            coa::CUSTOM_BRICOLE_TAILORING_REV,
            rev_4025_custom_bricole_tailoring,
            None,
        )
        .credit(coa::TAILORING_ONLY_REV, rev_4030_tailoring_only, None)
        .debit(coa::FABRIC_COGS, fabric_cogs, None)
        .credit(coa::WIP_FABRIC, fabric_cogs, None);

    if wip_tailoring_cleared > 0 {
        jb = jb
            .debit(coa::TAILORING_COGS, wip_tailoring_cleared, None)
            .credit(coa::WIP_TAILORING, wip_tailoring_cleared, None);
    }
    if direct_tailoring_accrual > 0 {
        jb = jb
            .debit(coa::TAILORING_COGS, direct_tailoring_accrual, None)
            .credit(coa::TAILOR_PAYABLE, direct_tailoring_accrual, None);
    }

    let je_id = jb.post(tx).await?;

    // 1. Update selected order_items
    for item in &selected_items {
        sqlx::query(
            r#"
            UPDATE order_items
            SET item_status = 'DELIVERED',
                wip_tailoring_cost_dzd = 0,
                tailoring_accrued_at = COALESCE(tailoring_accrued_at, NOW()),
                delivered_at = NOW(),
                delivered_by_user_id = $2,
                delivery_journal_entry_id = $3
            WHERE id = $1
            "#,
        )
        .bind(item.id)
        .bind(actor_user_id)
        .bind(je_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    // 2. Record tailor accruals for items delivered directly from IN_PROGRESS
    for item in &direct_tailoring_items {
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

    // 3. Record append-only delivery event
    sqlx::query(
        r#"
        INSERT INTO order_delivery_events (
            order_id, items_total_dzd, deposit_delta_dzd, cash_paid_dzd,
            concession_dzd, concession_reason, debt_created_dzd,
            notes, journal_entry_id, delivered_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(order.id)
    .bind(selected_total)
    .bind(deposit_delta)
    .bind(cash)
    .bind(concession)
    .bind(&clean_concession_reason)
    .bind(debt)
    .bind(req.notes.as_deref())
    .bind(je_id)
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    // 4. Update parent order atomically with its exact next status
    let next_status = if is_final_delivery {
        OrderStatus::Delivered
    } else {
        OrderStatus::PartiallyDelivered
    };

    sqlx::query(
        r#"
        UPDATE orders
        SET status = $2,
            unapplied_deposit_dzd = $3,
            delivered_items_total_dzd = delivered_items_total_dzd + $4,
            delivery_cash_paid_dzd = delivery_cash_paid_dzd + $5,
            delivery_concession_dzd = delivery_concession_dzd + $6,
            concession_by_user_id = CASE WHEN $6 > 0 THEN $7 ELSE concession_by_user_id END,
            concession_at = CASE WHEN $6 > 0 THEN NOW() ELSE concession_at END,
            concession_reason = COALESCE($8, concession_reason),
            debt_created_dzd = debt_created_dzd + $9,
            hold_until_date = CASE WHEN $10 THEN NULL ELSE COALESCE($11, hold_until_date) END,
            delivered_at = NOW(),
            delivered_by_user_id = $12,
            delivery_journal_entry_id = $13,
            tailoring_accrued_at = COALESCE(tailoring_accrued_at, NOW()),
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(order.id)
    .bind(next_status)
    .bind(new_unapplied)
    .bind(selected_total)
    .bind(cash)
    .bind(concession)
    .bind(if concession > 0 {
        Some(actor_user_id)
    } else {
        None
    })
    .bind(&clean_concession_reason)
    .bind(debt)
    .bind(is_final_delivery)
    .bind(req.hold_until_date)
    .bind(actor_user_id)
    .bind(je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if cash > 0 {
        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, order_id, journal_entry_id, notes, created_by_user_id
            ) VALUES ($1, 'IN', $2, $3, $4, $5, $6)
            "#,
        )
        .bind(PaymentKind::DeliverySettlement)
        .bind(cash)
        .bind(order.id)
        .bind(je_id)
        .bind(req.notes.as_deref())
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    if debt > 0 {
        sqlx::query(
            r#"
            INSERT INTO customer_debts (
                customer_id, source_type, source_id, original_amount_dzd, status, due_date, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(order.customer_id)
        .bind(DebtSourceType::Order)
        .bind(order.id)
        .bind(debt)
        .bind(DebtStatus::Open)
        .bind(req.debt_due_date)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        if is_final_delivery {
            "ORDER_DELIVERED"
        } else {
            "ORDER_PARTIALLY_DELIVERED"
        },
        "ORDER",
        Some(order.id),
        clean_concession_reason.as_deref(),
        Some(serde_json::json!({ "status": locked_status })),
        Some(serde_json::json!({
            "status": next_status,
            "delivered_item_ids": req.item_ids,
            "items_total_dzd": selected_total,
            "delivery_cash_paid_dzd": cash,
            "delivery_concession_dzd": concession,
            "debt_created_dzd": debt,
            "remaining_unapplied_deposit_dzd": new_unapplied
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}
