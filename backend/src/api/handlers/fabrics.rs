use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use crate::api::dto::common::{
    AdjustFabricStockRequest, CreateFabricGammeRequest, CreateFabricRequest,
    RestockFabricGammeRequest, RestockFabricRequest, RevalueFabricRequest, UpdateFabricRequest,
};
use crate::auth::extractors::{AdminUser, AuthenticatedUser};
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::fabrics;
use crate::state::AppState;

/// Role-isolated fabric listing: Workers strictly receive `WorkerFabricDto` (NO purchase price / value).
pub async fn list_fabrics(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Response, AppError> {
    if user.is_admin() {
        let items = fabrics::list_fabrics_admin(&state.db).await?;
        Ok(Json(items).into_response())
    } else {
        let items = fabrics::list_fabrics_worker(&state.db).await?;
        Ok(Json(items).into_response())
    }
}

pub async fn create_fabric(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateFabricRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/fabrics",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = fabrics::create_fabric_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn create_fabric_gamme(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateFabricGammeRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/fabrics/gamme",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dtos = fabrics::create_fabric_gamme_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let first_id = dtos.first().map(|d| d.id);
    let val = serde_json::to_value(&dtos)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, first_id, val).await
}

pub async fn restock_fabric_gamme(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<RestockFabricGammeRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/fabrics/gamme/restock",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dtos =
        fabrics::restock_fabric_gamme_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let first_id = dtos.first().map(|d| d.id);
    let val = serde_json::to_value(&dtos)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, first_id, val).await
}

pub async fn adjust_fabric_stock(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(fabric_id): Path<Uuid>,
    Json(req): Json<AdjustFabricStockRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/fabrics/{fabric_id}/adjust-stock");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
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

    let dto =
        fabrics::adjust_fabric_stock_tx(gate.tx(), admin.user_id(), idem_key, fabric_id, &req)
            .await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn update_fabric(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(fabric_id): Path<Uuid>,
    Json(req): Json<UpdateFabricRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/fabrics/{fabric_id}");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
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

    let dto = fabrics::update_fabric_tx(gate.tx(), admin.user_id(), fabric_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn restock_fabric(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(fabric_id): Path<Uuid>,
    Json(req): Json<RestockFabricRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/fabrics/{fabric_id}/restock");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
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

    let dto =
        fabrics::restock_fabric_tx(gate.tx(), admin.user_id(), idem_key, fabric_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn revalue_fabric(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(fabric_id): Path<Uuid>,
    Json(req): Json<RevalueFabricRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/fabrics/{fabric_id}/revalue");
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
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

    let dto =
        fabrics::revalue_fabric_tx(gate.tx(), admin.user_id(), idem_key, fabric_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}
