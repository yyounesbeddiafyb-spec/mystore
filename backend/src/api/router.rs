use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post},
};
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};

use crate::api::handlers::{auth, fabrics, orders, ready_made};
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
        // Fabrics (read for all auth; mutations admin-only)
        .route("/api/v1/fabrics", get(fabrics::list_fabrics))
        .route("/api/v1/admin/fabrics", post(fabrics::create_fabric))
        .route("/api/v1/admin/fabrics/{id}", patch(fabrics::update_fabric))
        .route(
            "/api/v1/admin/fabrics/{id}/restock",
            post(fabrics::restock_fabric),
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
        .route("/api/v1/orders/{id}/cancel", post(orders::cancel_order))
        // Ready-Made Abayas (Case 4)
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
            "/api/v1/admin/ready-made/{id}/write-off",
            post(ready_made::write_off_ready_made),
        )
        // Hardening layers: 1 MiB body limit + structured tracing
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
