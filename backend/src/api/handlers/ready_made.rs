use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use crate::api::dto::{
    admin::AdminReadyMadeDto,
    common::{
        AddBatchFabricRequest, CloseReadyMadeBatchRequest, CreateOpeningReadyMadeRequest,
        OpenReadyMadeBatchRequest, ProduceReadyMadeRequest, ReadyMadeBatchesQuery, ReadyMadeQuery,
        ReceiveReadyMadeBatchRequest, ReturnReadyMadeRequest, SellReadyMadeRequest,
        WriteOffReadyMadeRequest,
    },
    worker::WorkerReadyMadeDto,
};
use crate::auth::extractors::{AdminUser, AuthenticatedUser};
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::{ready_made, ready_made_batches};
use crate::state::AppState;

pub async fn list_ready_made(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(q): Query<ReadyMadeQuery>,
) -> Result<Response, AppError> {
    let rows = ready_made::list_ready_made_rows(&state.db, q.status).await?;
    if user.is_admin() {
        let dtos: Vec<AdminReadyMadeDto> = rows.into_iter().map(AdminReadyMadeDto::from).collect();
        Ok(Json(dtos).into_response())
    } else {
        let dtos: Vec<WorkerReadyMadeDto> =
            rows.into_iter().map(WorkerReadyMadeDto::from).collect();
        Ok(Json(dtos).into_response())
    }
}

pub async fn produce_ready_made(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<ProduceReadyMadeRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/ready-made/produce",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let row = ready_made::produce_ready_made_tx(gate.tx(), user.user_id, idem_key, &req).await?;
    let id = row.id;
    let val = if user.is_admin() {
        serde_json::to_value(AdminReadyMadeDto::from(row))
    } else {
        serde_json::to_value(WorkerReadyMadeDto::from(row))
    }
    .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn sell_ready_made(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(abaya_id): Path<Uuid>,
    Json(req): Json<SellReadyMadeRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/ready-made/{abaya_id}/sell");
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
        ready_made::sell_ready_made_tx(gate.tx(), user.user_id, idem_key, abaya_id, &req).await?;
    let id = res.sale_id;
    let val = if user.is_admin() {
        serde_json::to_value(res.into_admin_dto())
    } else {
        serde_json::to_value(res.into_worker_dto())
    }
    .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn return_ready_made(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(abaya_id): Path<Uuid>,
    Json(req): Json<ReturnReadyMadeRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/ready-made/{abaya_id}/return");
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

    let row =
        ready_made::return_ready_made_tx(gate.tx(), user.user_id, idem_key, abaya_id, &req).await?;
    let id = row.id;
    let val = if user.is_admin() {
        serde_json::to_value(AdminReadyMadeDto::from(row))
    } else {
        serde_json::to_value(WorkerReadyMadeDto::from(row))
    }
    .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(id), val).await
}

pub async fn write_off_ready_made(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(abaya_id): Path<Uuid>,
    Json(req): Json<WriteOffReadyMadeRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/ready-made/{abaya_id}/write-off");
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

    let row =
        ready_made::write_off_ready_made_tx(gate.tx(), admin.user_id(), idem_key, abaya_id, &req)
            .await?;
    let dto = AdminReadyMadeDto::from(row);
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn create_opening_ready_made(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateOpeningReadyMadeRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/ready-made/opening",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let rows =
        ready_made::create_opening_ready_made_tx(gate.tx(), admin.user_id(), idem_key, &req)
            .await?;
    let first_id = rows.first().map(|r| r.id);
    let dtos: Vec<AdminReadyMadeDto> = rows.into_iter().map(AdminReadyMadeDto::from).collect();
    let val = serde_json::to_value(&dtos)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, first_id, val).await
}

pub async fn list_ready_made_batches(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<ReadyMadeBatchesQuery>,
) -> Result<Response, AppError> {
    let items = ready_made_batches::list_ready_made_batches(&state.db, q.status).await?;
    Ok(Json(items).into_response())
}

pub async fn open_ready_made_batch(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<OpenReadyMadeBatchRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/ready-made/batches",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        ready_made_batches::open_ready_made_batch_tx(gate.tx(), admin.user_id(), idem_key, &req)
            .await?;
    let id = dto.id;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(id), val).await
}

pub async fn add_fabric_to_batch(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(batch_id): Path<Uuid>,
    Json(req): Json<AddBatchFabricRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/ready-made/batches/{batch_id}/add-fabric");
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

    let dto = ready_made_batches::add_fabric_to_batch_tx(
        gate.tx(),
        admin.user_id(),
        idem_key,
        batch_id,
        &req,
    )
    .await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(batch_id), val).await
}

pub async fn receive_from_batch(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(batch_id): Path<Uuid>,
    Json(req): Json<ReceiveReadyMadeBatchRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/ready-made/batches/{batch_id}/receive");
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

    let dto = ready_made_batches::receive_from_batch_tx(
        gate.tx(),
        admin.user_id(),
        idem_key,
        batch_id,
        &req,
    )
    .await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(batch_id), val).await
}

pub async fn close_ready_made_batch(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(batch_id): Path<Uuid>,
    Json(req): Json<CloseReadyMadeBatchRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/ready-made/batches/{batch_id}/close");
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

    let dto = ready_made_batches::close_ready_made_batch_tx(
        gate.tx(),
        admin.user_id(),
        idem_key,
        batch_id,
        &req,
    )
    .await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(batch_id), val).await
}
