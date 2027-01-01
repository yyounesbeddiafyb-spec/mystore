use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::Value;
use uuid::Uuid;

use crate::api::dto::common::{
    AddOrderDepositRequest, CancelOrderRequest, CreateBricoleOrderRequest,
    CreateCustomOrderRequest, CreateFabricSaleRequest, CreateTailoringOnlyOrderRequest,
    CreateUnifiedOrderRequest, DeliverOrderItemsRequest, DeliverOrderRequest, OrdersQuery,
    SendItemAlterationRequest, UpdateOrderStatusRequest,
};
use crate::auth::extractors::AuthenticatedUser;
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::{cancellation, delivery, fabric_sales, orders};
use crate::state::AppState;

fn serialize_order_for_role(
    order: orders::OrderWithItems,
    is_admin: bool,
) -> Result<(Uuid, Value), AppError> {
    let id = order.order.id;
    let val = if is_admin {
        serde_json::to_value(order.into_admin_dto())
    } else {
        serde_json::to_value(order.into_worker_dto())
    }
    .map_err(|e| AppError::Internal(format!("Order serialize error: {e}")))?;
    Ok((id, val))
}

pub async fn create_custom_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateCustomOrderRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/orders/custom",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = orders::create_custom_order_tx(gate.tx(), user.user_id, idem_key, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn create_bricole_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateBricoleOrderRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/orders/bricole",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = orders::create_bricole_order_tx(gate.tx(), user.user_id, idem_key, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn create_tailoring_only_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateTailoringOnlyOrderRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/orders/tailoring-only",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res =
        orders::create_tailoring_only_order_tx(gate.tx(), user.user_id, idem_key, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn create_unified_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateUnifiedOrderRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/orders/unified",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = orders::create_unified_order_tx(gate.tx(), user.user_id, idem_key, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn create_fabric_sale(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateFabricSaleRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/orders/fabric-sale",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = fabric_sales::create_fabric_sale_tx(
        gate.tx(),
        user.user_id,
        user.role,
        idem_key,
        &req,
    )
    .await?;
    let id = res.id;
    let val = if user.is_admin() {
        serde_json::to_value(res.into_admin_dto())
    } else {
        serde_json::to_value(res.into_worker_dto())
    }
    .map_err(|e| AppError::Internal(format!("Fabric sale serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn list_orders(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(q): Query<OrdersQuery>,
) -> Result<Response, AppError> {
    let rows = orders::list_orders_with_items(&state.db, &q).await?;
    if user.is_admin() {
        let dtos: Vec<_> = rows.into_iter().map(|o| o.into_admin_dto()).collect();
        Ok(Json(dtos).into_response())
    } else {
        let dtos: Vec<_> = rows.into_iter().map(|o| o.into_worker_dto()).collect();
        Ok(Json(dtos).into_response())
    }
}

pub async fn get_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let row = orders::fetch_order_with_items(&state.db, order_id).await?;
    if user.is_admin() {
        Ok(Json(row.into_admin_dto()).into_response())
    } else {
        Ok(Json(row.into_worker_dto()).into_response())
    }
}

pub async fn add_order_deposit(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(order_id): Path<Uuid>,
    Json(req): Json<AddOrderDepositRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/deposits");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res =
        orders::add_order_deposit_tx(gate.tx(), user.user_id, idem_key, order_id, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn update_order_status(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(order_id): Path<Uuid>,
    Json(req): Json<UpdateOrderStatusRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/status");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "PATCH",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res =
        orders::update_order_status_tx(gate.tx(), user.user_id, idem_key, order_id, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn deliver_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(order_id): Path<Uuid>,
    Json(req): Json<DeliverOrderRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/deliver");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = delivery::deliver_order_tx(
        gate.tx(),
        user.user_id,
        user.role,
        idem_key,
        order_id,
        &req,
    )
    .await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn cancel_order(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(order_id): Path<Uuid>,
    Json(req): Json<CancelOrderRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/cancel");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res =
        cancellation::cancel_order_tx(gate.tx(), user.user_id, idem_key, order_id, &req).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn deliver_order_items(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(order_id): Path<Uuid>,
    Json(req): Json<DeliverOrderItemsRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/deliver-items");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = delivery::deliver_order_items_tx(
        gate.tx(),
        user.user_id,
        user.role,
        idem_key,
        order_id,
        &req,
    )
    .await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn mark_order_item_ready(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path((order_id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/items/{item_id}/ready");
    let empty_body = serde_json::json!({});
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &empty_body,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = orders::mark_order_item_ready_tx(
        gate.tx(),
        user.user_id,
        idem_key,
        order_id,
        item_id,
    )
    .await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn send_item_to_alteration(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path((order_id, item_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SendItemAlterationRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/items/{item_id}/alteration");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res =
        orders::send_item_to_alteration_tx(gate.tx(), user.user_id, order_id, item_id, &req)
            .await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn redeliver_altered_item(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path((order_id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/orders/{order_id}/items/{item_id}/redeliver");
    let empty_body = serde_json::json!({});
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        &endpoint,
        &empty_body,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let res = orders::redeliver_altered_item_tx(gate.tx(), user.user_id, order_id, item_id).await?;
    let (id, val) = serialize_order_for_role(res, user.is_admin())?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

