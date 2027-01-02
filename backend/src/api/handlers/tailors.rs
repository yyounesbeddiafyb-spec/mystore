use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use uuid::Uuid;

use crate::api::dto::{
    tailors::{
        AccrueMonthlySalaryRequest, AdminTailorSummaryDto, AllocateTailorWorkRequest,
        AtelierSummaryDto, BulkAllocateTailorWorkRequest, CreateTailorRequest,
        TailorAdvanceRequest, TailorStatementDto, UnallocatedTailorWorkDto, UpdateTailorRequest,
    },
    worker::WorkerTailorDto,
};
use crate::auth::extractors::{AdminUser, AuthenticatedUser};
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::tailors;
use crate::state::AppState;

/// Worker-safe endpoint: returns ONLY `id` + `full_name` of active named tailors.
pub async fn list_worker_tailors(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> Result<Json<Vec<WorkerTailorDto>>, AppError> {
    let items = tailors::list_worker_tailors(&state.db).await?;
    Ok(Json(items))
}

/// Worker or Admin: issues a cash advance (`سلفة / تسبيق`) from Cashbox to a named tailor.
pub async fn create_tailor_advance(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(tailor_id): Path<Uuid>,
    Json(req): Json<TailorAdvanceRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/tailors/{tailor_id}/advance");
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

    let dto = tailors::create_tailor_advance_tx(
        gate.tx(),
        user.user_id,
        user.role,
        idem_key,
        tailor_id,
        &req,
    )
    .await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(dto.id), val).await
}

/// Admin: list all tailors with balances, advances, piece count, and productivity.
pub async fn list_admin_tailors(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<AdminTailorSummaryDto>>, AppError> {
    let items = tailors::list_admin_tailors(&state.db).await?;
    Ok(Json(items))
}

/// Admin: register a new tailor (`PIECE_RATE` or `MONTHLY_SALARY`).
pub async fn create_tailor(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateTailorRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/tailors",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = tailors::create_tailor_tx(gate.tx(), admin.user_id(), &req).await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(dto.tailor_id), val).await
}

/// Admin: update tailor profile, compensation type, salary, or active status.
pub async fn update_tailor(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(tailor_id): Path<Uuid>,
    Json(req): Json<UpdateTailorRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/tailors/{tailor_id}");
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

    let dto = tailors::update_tailor_tx(gate.tx(), admin.user_id(), tailor_id, &req).await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, Some(dto.tailor_id), val).await
}

/// Admin: detailed tailor statement (works, advances, settlements, salaries).
pub async fn get_tailor_statement(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(tailor_id): Path<Uuid>,
) -> Result<Json<TailorStatementDto>, AppError> {
    let dto = tailors::get_tailor_statement(&state.db, tailor_id).await?;
    Ok(Json(dto))
}

/// Admin: queue of unallocated completed/ready tailoring work items waiting in UNIFIED_POOL.
pub async fn list_unallocated_work(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<UnallocatedTailorWorkDto>>, AppError> {
    let items = tailors::list_unallocated_tailor_work(&state.db).await?;
    Ok(Json(items))
}

/// Admin: allocate a tailoring work item to 1+ tailors; remainder stays as Atelier Margin ("كاس لاتولي").
pub async fn allocate_work(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<AllocateTailorWorkRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/tailors/allocate",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = tailors::allocate_tailor_work_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(dto.id), val).await
}

/// Admin: atomically allocate a uniform per-piece tailor split across multiple work items.
pub async fn bulk_allocate_work(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<BulkAllocateTailorWorkRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/tailors/allocate-bulk",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        tailors::bulk_allocate_tailor_work_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::OK, None, val).await
}

/// Admin: post monthly salary for a `MONTHLY_SALARY` tailor (auto-nets advances, duplicate-month protected).
pub async fn accrue_monthly_salary(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(tailor_id): Path<Uuid>,
    Json(req): Json<AccrueMonthlySalaryRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/tailors/{tailor_id}/accrue-salary");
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

    let dto = tailors::accrue_monthly_salary_tx(
        gate.tx(),
        admin.user_id(),
        idem_key,
        tailor_id,
        &req,
    )
    .await?;
    let val = serde_json::to_value(&dto)
        .map_err(|e| AppError::Internal(format!("Serialize error: {e}")))?;
    gate.commit(StatusCode::CREATED, Some(dto.id), val).await
}

/// Admin: Atelier P&L summary ("كاس وفائدة لاتولي").
pub async fn get_atelier_summary(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<AtelierSummaryDto>, AppError> {
    let dto = tailors::get_atelier_summary(&state.db).await?;
    Ok(Json(dto))
}
