use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post, put},
};
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};

use crate::api::handlers::{
    admin_mgmt, auth, cashbox, debts, fabrics, orders, ready_made, reports, tailors,
};
use crate::state::AppState;

async fn healthz(State(state): State<AppState>) -> (StatusCode, Json<serde_json::Value>) {
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    if db_ok {
        (StatusCode::OK, Json(serde_json::json!({ "status": "ok" })))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({ "status": "degraded" })),
        )
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        // Auth
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/refresh", post(auth::refresh))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/me", get(auth::me))
        // Fabrics
        .route("/api/v1/fabrics", get(fabrics::list_fabrics))
        .route("/api/v1/admin/fabrics", post(fabrics::create_fabric))
        .route(
            "/api/v1/admin/fabrics/gamme",
            post(fabrics::create_fabric_gamme),
        )
        .route(
            "/api/v1/admin/fabrics/gamme/restock",
            post(fabrics::restock_fabric_gamme),
        )
        .route("/api/v1/admin/fabrics/{id}", patch(fabrics::update_fabric))
        .route(
            "/api/v1/admin/fabrics/{id}/restock",
            post(fabrics::restock_fabric),
        )
        .route(
            "/api/v1/admin/fabrics/{id}/adjust-stock",
            post(fabrics::adjust_fabric_stock),
        )
        .route(
            "/api/v1/admin/fabrics/{id}/revalue",
            post(fabrics::revalue_fabric),
        )
        // Orders & Direct Fabric Sale (Cases 1, 2, 3, 5)
        .route("/api/v1/orders", get(orders::list_orders))
        .route("/api/v1/orders/{id}", get(orders::get_order))
        .route("/api/v1/orders/custom", post(orders::create_custom_order))
        .route("/api/v1/orders/bricole", post(orders::create_bricole_order))
        .route(
            "/api/v1/orders/tailoring-only",
            post(orders::create_tailoring_only_order),
        )
        .route("/api/v1/orders/unified", post(orders::create_unified_order))
        .route(
            "/api/v1/orders/fabric-sale",
            post(orders::create_fabric_sale),
        )
        .route(
            "/api/v1/orders/{id}/deposits",
            post(orders::add_order_deposit),
        )
        .route(
            "/api/v1/orders/{id}/status",
            patch(orders::update_order_status),
        )
        .route("/api/v1/orders/{id}/deliver", post(orders::deliver_order))
        .route(
            "/api/v1/orders/{id}/deliver-items",
            post(orders::deliver_order_items),
        )
        .route(
            "/api/v1/orders/{id}/items/{item_id}/ready",
            post(orders::mark_order_item_ready),
        )
        .route(
            "/api/v1/orders/{id}/items/{item_id}/alteration",
            post(orders::send_item_to_alteration),
        )
        .route(
            "/api/v1/orders/{id}/items/{item_id}/redeliver",
            post(orders::redeliver_altered_item),
        )
        .route("/api/v1/orders/{id}/cancel", post(orders::cancel_order))
        // Ready-Made Abayas (Case 4 + Day-0 Opening Stock)
        .route("/api/v1/ready-made", get(ready_made::list_ready_made))
        .route(
            "/api/v1/ready-made/produce",
            post(ready_made::produce_ready_made),
        )
        .route(
            "/api/v1/ready-made/{id}/sell",
            post(ready_made::sell_ready_made),
        )
        .route(
            "/api/v1/ready-made/{id}/return",
            post(ready_made::return_ready_made),
        )
        .route(
            "/api/v1/admin/ready-made/opening",
            post(ready_made::create_opening_ready_made),
        )
        .route(
            "/api/v1/admin/ready-made/batches",
            get(ready_made::list_ready_made_batches).post(ready_made::open_ready_made_batch),
        )
        .route(
            "/api/v1/admin/ready-made/batches/{id}/add-fabric",
            post(ready_made::add_fabric_to_batch),
        )
        .route(
            "/api/v1/admin/ready-made/batches/{id}/receive",
            post(ready_made::receive_from_batch),
        )
        .route(
            "/api/v1/admin/ready-made/batches/{id}/close",
            post(ready_made::close_ready_made_batch),
        )
        .route(
            "/api/v1/admin/ready-made/{id}/write-off",
            post(ready_made::write_off_ready_made),
        )
        // Customer Debts (Credit / كريدي)
        .route("/api/v1/debts", get(debts::list_debts))
        .route("/api/v1/debts/{id}/payments", post(debts::repay_debt))
        .route(
            "/api/v1/admin/debts/{id}/write-off",
            post(debts::write_off_debt),
        )
        // Worker-safe Tailors selector & Advances (Admin + Worker)
        .route("/api/v1/tailors", get(tailors::list_worker_tailors))
        .route(
            "/api/v1/tailors/{id}/advance",
            post(tailors::create_tailor_advance),
        )
        // Expenses, Owner Equity, Multi-Tailor Atelier, Cashbox Reconciliation & Safe Reversals
        .route(
            "/api/v1/expenses",
            get(cashbox::list_expenses).post(cashbox::create_expense),
        )
        .route("/api/v1/admin/owner-draws", post(cashbox::owner_draw))
        .route(
            "/api/v1/admin/owner-injections",
            post(cashbox::owner_injection),
        )
        .route(
            "/api/v1/admin/opening-balance",
            post(cashbox::opening_balance),
        )
        .route(
            "/api/v1/admin/tailors",
            get(tailors::list_admin_tailors).post(tailors::create_tailor),
        )
        .route(
            "/api/v1/admin/tailors/unallocated-work",
            get(tailors::list_unallocated_work),
        )
        .route("/api/v1/admin/tailors/allocate", post(tailors::allocate_work))
        .route(
            "/api/v1/admin/tailors/allocate-bulk",
            post(tailors::bulk_allocate_work),
        )
        .route(
            "/api/v1/admin/tailors/balance",
            get(cashbox::list_tailor_balances),
        )
        .route(
            "/api/v1/admin/tailors/payouts",
            post(cashbox::create_tailor_payout),
        )
        .route(
            "/api/v1/admin/tailors/{id}",
            patch(tailors::update_tailor),
        )
        .route(
            "/api/v1/admin/tailors/{id}/statement",
            get(tailors::get_tailor_statement),
        )
        .route(
            "/api/v1/admin/tailors/{id}/accrue-salary",
            post(tailors::accrue_monthly_salary),
        )
        .route(
            "/api/v1/admin/atelier/summary",
            get(tailors::get_atelier_summary),
        )
        .route(
            "/api/v1/admin/cashbox/reconciliations",
            post(cashbox::create_reconciliation),
        )
        .route("/api/v1/admin/cashbox/ledger", get(cashbox::list_ledger))
        .route(
            "/api/v1/admin/ledger/{id}/reverse",
            post(cashbox::reverse_ledger_entry),
        )
        // Admin Settings, Users, Audit Trail & Analytics Reports
        .route("/api/v1/admin/settings", get(admin_mgmt::get_settings))
        .route(
            "/api/v1/admin/settings/tailoring-cut",
            put(admin_mgmt::update_tailoring_cut_settings),
        )
        .route(
            "/api/v1/admin/users",
            get(admin_mgmt::list_users).post(admin_mgmt::create_user),
        )
        .route(
            "/api/v1/admin/users/{id}/status",
            patch(admin_mgmt::update_user_status),
        )
        .route(
            "/api/v1/admin/users/{id}/reset-password",
            post(admin_mgmt::reset_user_password),
        )
        .route(
            "/api/v1/admin/audit-logs",
            get(admin_mgmt::list_audit_logs),
        )
        .route(
            "/api/v1/admin/reports/dashboard",
            get(reports::dashboard_report),
        )
        .route(
            "/api/v1/admin/reports/integrity",
            get(reports::integrity_report),
        )
        // Hardening layers: 1 MiB body limit + structured tracing
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
