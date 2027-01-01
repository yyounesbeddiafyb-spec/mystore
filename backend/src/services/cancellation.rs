use std::collections::HashMap;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::common::{
    CancelFabricDispositionInput, CancelOrderRequest, DepositCancelAction,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_and_add_fabric_mwac, lock_cashbox_advisory},
};
use crate::domain::{
    roles::{
        CancellationFabricAction, FabricMovementType, JournalEventType, OrderStatus, PaymentKind,
        ReadyMadeStatus, TailorLedgerType,
    },
    state_machine::can_transition_order,
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::orders::{OrderWithItems, fetch_order_with_items_tx};

/// Cancels an open Order (`IN_PROGRESS | READY_FOR_PICKUP -> CANCELLED`) — allowed for Workers & Admins.
/// Handles:
/// - Flexible Deposit settlement (`FULL_REFUND`, `PARTIAL_REFUND`, `FORFEIT_ALL`)
/// - Per-item Fabric disposition (`RETURN_TO_STOCK`, `SPOILED_CUT_LOSS`, `CONVERTED_TO_READY_MADE`)
/// - `tailor_work_completed` accrual (`Dr 5030 / Cr 2200` + `tailor_ledger_entries`) when sewing was done
///   and item was not converted to Ready-Made (closing ATK-05!)
pub async fn cancel_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &CancelOrderRequest,
) -> Result<OrderWithItems, AppError> {
    let clean_reason = req.reason.trim();
    if clean_reason.chars().count() < 3 {
        return Err(AppError::validation(
            "سبب إلغاء الطلب إجباري (3 أحرف على الأقل)",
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

    if !can_transition_order(locked_status, OrderStatus::Cancelled) {
        return Err(AppError::invalid_transition(
            "الطلب مُسلّم أو ملغى مسبقاً ولا يمكن إلغاؤه",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let order = &order_full.order;

    // 1. Compute deposit refund vs forfeit
    let deposit = order.deposit_paid_dzd;
    let (refund_dzd, forfeit_dzd) = match req.deposit_action {
        DepositCancelAction::FullRefund => (deposit, 0),
        DepositCancelAction::ForfeitAll => (0, deposit),
        DepositCancelAction::PartialRefund => {
            let ref_amt = req
                .refund_dzd
                .ok_or_else(|| {
                    AppError::validation("مبلغ الإرجاع الجزئي (refund_dzd) مطلوب")
                })?
                .as_i64();
            if ref_amt > deposit {
                return Err(AppError::validation(
                    "مبلغ الإرجاع لا يمكن أن يتجاوز العربون المقبوض",
                ));
            }
            (ref_amt, deposit - ref_amt)
        }
    };

    // 2. Map per-item fabric dispositions
    let mut disp_map: HashMap<Uuid, &CancelFabricDispositionInput> = HashMap::new();
    for d in &req.fabric_dispositions {
        disp_map.insert(d.order_item_id, d);
    }

    let mut total_return_to_stock_dzd: i64 = 0;
    let mut total_spoiled_fabric_dzd: i64 = 0;
    let mut total_rm_fabric_dzd: i64 = 0;
    let mut total_rm_tailoring_dzd: i64 = 0;
    let mut total_cancel_tailor_loss_dzd: i64 = 0;

    // Track planned actions per item for DB persistence after journal posting
    struct ItemCancelPlan<'a> {
        item: &'a crate::services::orders::OrderItemRow,
        action: CancellationFabricAction,
        ready_made_title: Option<String>,
        ready_made_size: Option<String>,
        suggested_price: Option<i64>,
        cancel_tailor_payable_dzd: i64,
        returned_new_balance: Option<(i64, i64, i64)>, // (new_cm, new_val, new_avg)
    }

    let mut plans: Vec<ItemCancelPlan<'_>> = Vec::with_capacity(order_full.items.len());

    // First lock & return any RETURN_TO_STOCK fabrics in deterministic sorted order (Level 4)
    let mut return_items: Vec<(Uuid, Uuid, i64, i64)> = Vec::new();
    for item in &order_full.items {
        if let Some(fid) = item.fabric_id {
            let disp = disp_map.get(&item.id).ok_or_else(|| {
                AppError::validation(format!(
                    "يجب تحديد مصير القماش للبند #{} عند الإلغاء",
                    item.item_index
                ))
            })?;
            if disp.action == CancellationFabricAction::None {
                return Err(AppError::validation(
                    "يجب اختيار مصير قماش صالح (إرجاع للمخزون / تلف / تحويل لجاهز)",
                ));
            }
            if disp.action == CancellationFabricAction::ReturnToStock {
                return_items.push((fid, item.id, i64::from(item.length_cm), item.fabric_cost_total_dzd));
            }
        }
    }
    return_items.sort_by_key(|(fid, item_id, _, _)| (*fid, *item_id));

    let mut returned_balances: HashMap<Uuid, (i64, i64, i64)> = HashMap::new();
    for (fid, item_id, cm, cost) in return_items {
        let (new_cm, new_val, _, new_avg) = lock_and_add_fabric_mwac(tx, fid, cm, cost).await?;
        returned_balances.insert(item_id, (new_cm, new_val, new_avg));
    }

    let was_ready = locked_status == OrderStatus::ReadyForPickup;
    let mut total_wip_tailoring_cleared: i64 = 0;

    for item in &order_full.items {
        let (action, rm_title, rm_size, rm_price) = if item.fabric_id.is_some() {
            let disp = disp_map[&item.id];
            (
                disp.action,
                disp.ready_made_title.clone(),
                disp.ready_made_size.clone(),
                disp.suggested_sale_price_dzd.map(|v| v.as_i64()),
            )
        } else {
            (CancellationFabricAction::None, None, None, None)
        };

        let mut cancel_tailor_payable = 0;

        if was_ready {
            total_wip_tailoring_cleared += item.wip_tailoring_cost_dzd;
            match action {
                CancellationFabricAction::ReturnToStock => {
                    total_return_to_stock_dzd += item.fabric_cost_total_dzd;
                    cancel_tailor_payable = item.wip_tailoring_cost_dzd;
                    total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                }
                CancellationFabricAction::SpoiledCutLoss => {
                    total_spoiled_fabric_dzd += item.fabric_cost_total_dzd;
                    cancel_tailor_payable = item.wip_tailoring_cost_dzd;
                    total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                }
                CancellationFabricAction::ConvertedToReadyMade => {
                    total_rm_fabric_dzd += item.fabric_cost_total_dzd;
                    total_rm_tailoring_dzd += item.wip_tailoring_cost_dzd;
                }
                CancellationFabricAction::None => {
                    cancel_tailor_payable = item.wip_tailoring_cost_dzd;
                    total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                }
            }
        } else {
            match action {
                CancellationFabricAction::ReturnToStock => {
                    total_return_to_stock_dzd += item.fabric_cost_total_dzd;
                    if req.tailoring_completed {
                        cancel_tailor_payable = item.tailor_share_dzd;
                        total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                    }
                }
                CancellationFabricAction::SpoiledCutLoss => {
                    total_spoiled_fabric_dzd += item.fabric_cost_total_dzd;
                    if req.tailoring_completed {
                        cancel_tailor_payable = item.tailor_share_dzd;
                        total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                    }
                }
                CancellationFabricAction::ConvertedToReadyMade => {
                    total_rm_fabric_dzd += item.fabric_cost_total_dzd;
                    total_rm_tailoring_dzd += item.tailor_share_dzd;
                    // Tailor payable is capitalized into Ready-Made Inventory (1220), not lost in 5030
                }
                CancellationFabricAction::None => {
                    // Case 3 (TAILORING_ONLY) or fabric-less Bricole
                    if req.tailoring_completed {
                        cancel_tailor_payable = item.tailor_share_dzd;
                        total_cancel_tailor_loss_dzd += cancel_tailor_payable;
                    }
                }
            }
        }

        plans.push(ItemCancelPlan {
            item,
            action,
            ready_made_title: rm_title,
            ready_made_size: rm_size,
            suggested_price: rm_price,
            cancel_tailor_payable_dzd: cancel_tailor_payable,
            returned_new_balance: returned_balances.get(&item.id).copied(),
        });
    }

    // Global Lock Order Level 7: advisory(1010) if cash is leaving the cashbox
    if refund_dzd > 0 {
        lock_cashbox_advisory(tx).await?;
    }

    let total_wip_cleared = total_return_to_stock_dzd + total_spoiled_fabric_dzd + total_rm_fabric_dzd;
    let total_tailor_payable_accrued = if was_ready {
        0
    } else {
        total_rm_tailoring_dzd + total_cancel_tailor_loss_dzd
    };

    let jb = JournalEntryBuilder::new(
        JournalEventType::OrderCancelled,
        format!(
            "إلغاء الطلب #{} ({}): {}",
            order.order_number, order.customer_name_snapshot, clean_reason
        ),
        "ORDER",
        Some(order.id),
        actor_user_id,
        Some(idempotency_key),
    )
    // Deposit settlement
    .debit(coa::DEFERRED_DEPOSITS, deposit, None)
    .credit(coa::CASHBOX, refund_dzd, Some("إرجاع عربون للزبون"))
    .credit(coa::FORFEITED_DEPOSIT_REV, forfeit_dzd, Some("تعويض إلغاء"))
    // Fabric & Tailoring WIP disposition
    .debit(coa::FABRIC_INVENTORY, total_return_to_stock_dzd, None)
    .debit(
        coa::SPOILED_CUT_FABRIC_LOSS,
        total_spoiled_fabric_dzd + total_cancel_tailor_loss_dzd,
        None,
    )
    .debit(
        coa::READY_MADE_INVENTORY,
        total_rm_fabric_dzd + total_rm_tailoring_dzd,
        None,
    )
    .credit(coa::WIP_FABRIC, total_wip_cleared, None)
    .credit(coa::WIP_TAILORING, total_wip_tailoring_cleared, None)
    .credit(coa::TAILOR_PAYABLE, total_tailor_payable_accrued, None);

    let je_id_opt = if !jb.is_empty() {
        Some(jb.post(tx).await?)
    } else {
        None
    };

    let any_tailor_work = was_ready || req.tailoring_completed || total_rm_tailoring_dzd > 0;

    sqlx::query(
        r#"
        UPDATE orders
        SET status = 'CANCELLED',
            cancelled_at = NOW(),
            cancelled_by_user_id = $2,
            cancellation_reason = $3,
            deposit_refunded_dzd = $4,
            deposit_forfeited_dzd = $5,
            tailor_work_completed = $6,
            cancellation_tailor_payable_dzd = $7,
            cancellation_journal_entry_id = $8,
            tailoring_accrued_at = CASE WHEN $6 THEN COALESCE(tailoring_accrued_at, NOW()) ELSE tailoring_accrued_at END
        WHERE id = $1
        "#,
    )
    .bind(order.id)
    .bind(actor_user_id)
    .bind(clean_reason)
    .bind(refund_dzd)
    .bind(forfeit_dzd)
    .bind(any_tailor_work)
    .bind(total_cancel_tailor_loss_dzd)
    .bind(je_id_opt)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    for plan in &plans {
        let item_work_done = was_ready
            || req.tailoring_completed
            || plan.action == CancellationFabricAction::ConvertedToReadyMade;
        sqlx::query(
            r#"
            UPDATE order_items
            SET cancellation_fabric_action = $2,
                tailor_work_completed = $3,
                cancellation_tailor_payable_dzd = $4,
                wip_tailoring_cost_dzd = 0
            WHERE id = $1
            "#,
        )
        .bind(plan.item.id)
        .bind(plan.action)
        .bind(item_work_done)
        .bind(plan.cancel_tailor_payable_dzd)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if let Some(je_id) = je_id_opt {
            // Return fabric movement
            if let (Some(fid), Some((new_cm, new_val, new_avg))) =
                (plan.item.fabric_id, plan.returned_new_balance)
            {
                sqlx::query(
                    r#"
                    INSERT INTO fabric_movements (
                        fabric_id, movement_type, delta_cm, balance_after_cm,
                        cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                        reference_type, reference_id, journal_entry_id, created_by_user_id
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'ORDER_CANCEL', $8, $9, $10)
                    "#,
                )
                .bind(fid)
                .bind(FabricMovementType::OrderCancelReturn)
                .bind(i64::from(plan.item.length_cm))
                .bind(new_cm)
                .bind(plan.item.fabric_cost_total_dzd)
                .bind(new_val)
                .bind(new_avg)
                .bind(order.id)
                .bind(je_id)
                .bind(actor_user_id)
                .execute(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
            }

            // Convert cancelled item into Ready-Made Abaya stock
            if plan.action == CancellationFabricAction::ConvertedToReadyMade
                && let Some(fid) = plan.item.fabric_id
            {
                let rm_title = plan
                    .ready_made_title
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&plan.item.description);

                let carried_atelier_retained = if was_ready {
                    (plan.item.tailor_share_dzd - plan.item.wip_tailoring_cost_dzd).max(0)
                } else {
                    0
                };

                let rm_id: Uuid = sqlx::query_scalar(
                    r#"
                    INSERT INTO ready_made_abayas (
                        title, size_label, status,
                        fabric_id, fabric_name_snapshot, fabric_length_cm,
                        fabric_purchase_price_snapshot_dzd, fabric_cost_dzd,
                        tailor_id, tailoring_cost_dzd, atelier_retained_dzd, suggested_sale_price_dzd,
                        source_order_item_id, production_journal_entry_id, created_by_user_id
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
                    RETURNING id
                    "#,
                )
                .bind(rm_title)
                .bind(plan.ready_made_size.as_deref())
                .bind(ReadyMadeStatus::InStock)
                .bind(fid)
                .bind(plan.item.fabric_name_snapshot.as_deref().unwrap_or("قماش"))
                .bind(plan.item.length_cm)
                .bind(plan.item.fabric_purchase_price_snapshot_dzd)
                .bind(plan.item.fabric_cost_total_dzd)
                .bind(plan.item.tailor_id)
                .bind(plan.item.tailor_share_dzd)
                .bind(carried_atelier_retained)
                .bind(plan.suggested_price)
                .bind(plan.item.id)
                .bind(je_id)
                .bind(actor_user_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;

                if !was_ready && plan.item.tailor_share_dzd > 0 {
                    sqlx::query(
                        r#"
                        INSERT INTO tailor_ledger_entries (
                            tailor_id, entry_type, amount_dzd, ready_made_abaya_id, journal_entry_id, created_by_user_id
                        ) VALUES ($1, $2, $3, $4, $5, $6)
                        "#,
                    )
                    .bind(plan.item.tailor_id)
                    .bind(TailorLedgerType::ReadyMadeAccrual)
                    .bind(plan.item.tailor_share_dzd)
                    .bind(rm_id)
                    .bind(je_id)
                    .bind(actor_user_id)
                    .execute(&mut **tx)
                    .await
                    .map_err(AppError::from_db_err)?;
                }
            } else if !was_ready && plan.cancel_tailor_payable_dzd > 0 {
                // Completed tailoring on cancelled non-ready-made item
                sqlx::query(
                    r#"
                    INSERT INTO tailor_ledger_entries (
                        tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id
                    ) VALUES ($1, $2, $3, $4, $5, $6)
                    "#,
                )
                .bind(plan.item.tailor_id)
                .bind(TailorLedgerType::OrderAccrual)
                .bind(plan.cancel_tailor_payable_dzd)
                .bind(plan.item.id)
                .bind(je_id)
                .bind(actor_user_id)
                .execute(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
            }
        }
    }

    if refund_dzd > 0
        && let Some(je_id) = je_id_opt
    {
        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, order_id, journal_entry_id, notes, created_by_user_id
            ) VALUES ($1, 'OUT', $2, $3, $4, $5, $6)
            "#,
        )
        .bind(PaymentKind::DepositRefund)
        .bind(refund_dzd)
        .bind(order.id)
        .bind(je_id)
        .bind(clean_reason)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "ORDER_CANCELLED",
        "ORDER",
        Some(order.id),
        Some(clean_reason),
        Some(serde_json::json!({ "status": locked_status })),
        Some(serde_json::json!({
            "status": "CANCELLED",
            "deposit_refunded_dzd": refund_dzd,
            "deposit_forfeited_dzd": forfeit_dzd,
            "tailor_work_completed": any_tailor_work
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}
