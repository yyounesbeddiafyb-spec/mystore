use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::common::DeliverOrderRequest;
use crate::db::audit::record_audit_log;
use crate::domain::{
    money::{BasisPoints, NonNegativeDzd},
    pricing::calc_max_worker_concession_dzd,
    roles::{
        DebtSourceType, DebtStatus, JournalEventType, OrderItemKind, OrderStatus, PaymentKind,
        TailorLedgerType, UserRole,
    },
    state_machine::can_transition_order,
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::orders::{OrderWithItems, fetch_order_with_items_tx};

/// Delivers & settles an open Order (`IN_PROGRESS | READY_FOR_PICKUP -> DELIVERED`):
/// - Enforces strict zero-sum settlement: `cash + concession + debt == remaining`.
/// - Forces explicit reason & actor audit for any concession ("نقصلي شوي وحشمت" guard).
/// - Anti-Oracle cap: `max_worker_concession_bps` is strictly computed from public `total_amount_dzd`.
/// - Shop absorbs 100% of concession (`4090`); tailor receives 100% of `tailor_share_total_dzd` (`2200`).
pub async fn deliver_order_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    order_id: Uuid,
    req: &DeliverOrderRequest,
) -> Result<OrderWithItems, AppError> {
    // Global Lock Order Level 2: lock orders FOR UPDATE
    let locked_status: OrderStatus =
        sqlx::query_scalar("SELECT status FROM orders WHERE id = $1 FOR UPDATE")
            .bind(order_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or_else(|| AppError::NotFound("الطلب غير موجود".to_string()))?;

    if !can_transition_order(locked_status, OrderStatus::Delivered) {
        return Err(AppError::invalid_transition(
            "الطلب مُسلّم أو ملغى مسبقاً ولا يمكن تسليمه مرة أخرى",
        ));
    }

    let order_full = fetch_order_with_items_tx(tx, order_id).await?;
    let order = &order_full.order;

    let remaining = order.total_amount_dzd - order.deposit_paid_dzd;
    let cash = req.delivery_cash_paid_dzd.as_i64();
    let concession = req.delivery_concession_dzd.as_i64();
    let debt = req.debt_created_dzd.as_i64();

    if cash + concession + debt != remaining {
        return Err(AppError::validation(format!(
            "مجموع المقبوض ({cash}) + التخفيض ({concession}) + الدين ({debt}) يجب أن يساوي المتبقي ({remaining} دج)"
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
                // Anti-Oracle: strictly tied to public total_amount_dzd, NEVER shop_share_total_dzd!
                let max_allowed = calc_max_worker_concession_dzd(
                    NonNegativeDzd::new(order.total_amount_dzd).map_err(AppError::validation)?,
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

    let fabric_cogs: i64 = order_full.items.iter().map(|i| i.fabric_cost_total_dzd).sum();

    let mut jb = JournalEntryBuilder::new(
        JournalEventType::OrderDelivered,
        format!(
            "تسليم الطلب #{} ({})",
            order.order_number, order.customer_name_snapshot
        ),
        "ORDER",
        Some(order.id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::DEFERRED_DEPOSITS, order.deposit_paid_dzd, None)
    .debit(coa::CASHBOX, cash, None)
    .debit(
        coa::SALES_CONCESSIONS,
        concession,
        clean_concession_reason.as_deref(),
    )
    .debit(coa::ACCOUNTS_RECEIVABLE, debt, None);

    // Exact per-item revenue recognition (supports single-type and MIXED orders cleanly)
    let rev_4020_fabric: i64 = order_full.items.iter().map(|i| i.fabric_sale_total_dzd).sum();
    let rev_4025_custom_bricole_tailoring: i64 = order_full
        .items
        .iter()
        .filter(|i| i.item_kind != OrderItemKind::CustomerOwnFabric)
        .map(|i| i.tailoring_price_dzd)
        .sum();
    let rev_4030_tailoring_only: i64 = order_full
        .items
        .iter()
        .filter(|i| i.item_kind == OrderItemKind::CustomerOwnFabric)
        .map(|i| i.tailoring_price_dzd)
        .sum();

    jb = jb
        .credit(coa::CUSTOM_BRICOLE_FABRIC_REV, rev_4020_fabric, None)
        .credit(
            coa::CUSTOM_BRICOLE_TAILORING_REV,
            rev_4025_custom_bricole_tailoring,
            None,
        )
        .credit(coa::TAILORING_ONLY_REV, rev_4030_tailoring_only, None);

    // Move WIP fabric -> Fabric COGS.
    // If order was ALREADY marked READY_FOR_PICKUP, tailoring was already accrued into 1235 WIP_TAILORING
    // (and possibly already allocated to tailors + atelier retained share), so move remaining 1235 -> 5015.
    // Otherwise (direct IN_PROGRESS -> DELIVERED), accrue full tailor share directly into 5015 / 2200.
    let already_accrued_on_ready = locked_status == OrderStatus::ReadyForPickup;
    let wip_tailoring_remaining: i64 = order_full.items.iter().map(|i| i.wip_tailoring_cost_dzd).sum();

    jb = jb
        .debit(coa::FABRIC_COGS, fabric_cogs, None)
        .credit(coa::WIP_FABRIC, fabric_cogs, None);

    if already_accrued_on_ready {
        jb = jb
            .debit(coa::TAILORING_COGS, wip_tailoring_remaining, None)
            .credit(coa::WIP_TAILORING, wip_tailoring_remaining, None);
    } else {
        jb = jb
            .debit(coa::TAILORING_COGS, order.tailor_share_total_dzd, None)
            .credit(coa::TAILOR_PAYABLE, order.tailor_share_total_dzd, None);
    }

    let je_id = jb.post(tx).await?;

    sqlx::query(
        r#"
        UPDATE orders
        SET status = 'DELIVERED',
            delivery_cash_paid_dzd = $2,
            delivery_concession_dzd = $3,
            concession_by_user_id = $4,
            concession_at = CASE WHEN $3 > 0 THEN NOW() ELSE NULL END,
            concession_reason = $5,
            debt_created_dzd = $6,
            delivered_at = NOW(),
            delivered_by_user_id = $7,
            delivery_journal_entry_id = $8,
            tailoring_accrued_at = COALESCE(tailoring_accrued_at, NOW())
        WHERE id = $1
        "#,
    )
    .bind(order.id)
    .bind(cash)
    .bind(concession)
    .bind(if concession > 0 { Some(actor_user_id) } else { None })
    .bind(&clean_concession_reason)
    .bind(debt)
    .bind(actor_user_id)
    .bind(je_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if already_accrued_on_ready {
        sqlx::query("UPDATE order_items SET wip_tailoring_cost_dzd = 0 WHERE order_id = $1")
            .bind(order.id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
    } else {
        // Record per-item tailor accruals (UNIFIED_POOL awaiting Admin allocation)
        for item in &order_full.items {
            if item.tailor_share_dzd > 0 {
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
        }
    }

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
        "ORDER_DELIVERED",
        "ORDER",
        Some(order.id),
        clean_concession_reason.as_deref(),
        Some(serde_json::json!({ "status": locked_status })),
        Some(serde_json::json!({
            "status": "DELIVERED",
            "delivery_cash_paid_dzd": cash,
            "delivery_concession_dzd": concession,
            "debt_created_dzd": debt
        })),
    )
    .await?;

    fetch_order_with_items_tx(tx, order_id).await
}
