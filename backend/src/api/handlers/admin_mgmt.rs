use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use uuid::Uuid;

use crate::api::dto::phase3::{
    AdminUserDto, AuditLogDto, AuditLogsQuery, CreateUserRequest, ResetUserPasswordRequest,
    ShopSettingsDto, UpdateTailoringCutSettingsRequest, UpdateUserStatusRequest,
};
use crate::auth::extractors::AdminUser;
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::admin_mgmt;
use crate::state::AppState;

pub async fn get_settings(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<ShopSettingsDto>, AppError> {
    Ok(Json(admin_mgmt::get_settings(&state.db).await?))
}

pub async fn update_tailoring_cut_settings(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<UpdateTailoringCutSettingsRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "PUT",
        "/api/v1/admin/settings/tailoring-cut",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        admin_mgmt::update_tailoring_cut_settings_tx(gate.tx(), admin.user_id(), &req).await?;
    gate.commit(StatusCode::OK, None, dto).await
}

pub async fn list_users(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<AdminUserDto>>, AppError> {
    Ok(Json(admin_mgmt::list_users(&state.db).await?))
}

pub async fn create_user(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateUserRequest>,
) -> Result<Response, AppError> {
    // Do not include raw password in canonical hash/log by hashing a redacted view?
    // Actually idempotency key is bound to actor+key; using username+role+full_name is even cleaner!
    let hash_proxy = serde_json::json!({
        "username": req.username,
        "full_name": req.full_name,
        "role": req.role
    });
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/users",
        &hash_proxy,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        admin_mgmt::create_user_tx(gate.tx(), &state.password, admin.user_id(), &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn update_user_status(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(target_id): Path<Uuid>,
    Json(req): Json<UpdateUserStatusRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/users/{target_id}/status");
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

    let dto =
        admin_mgmt::update_user_status_tx(gate.tx(), admin.user_id(), target_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn reset_user_password(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(target_id): Path<Uuid>,
    Json(req): Json<ResetUserPasswordRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/users/{target_id}/reset-password");
    let hash_proxy = serde_json::json!({ "target_id": target_id });
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        &endpoint,
        &hash_proxy,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = admin_mgmt::reset_user_password_tx(
        gate.tx(),
        &state.password,
        admin.user_id(),
        target_id,
        &req,
    )
    .await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<AuditLogsQuery>,
) -> Result<Json<Vec<AuditLogDto>>, AppError> {
    Ok(Json(admin_mgmt::list_audit_logs(&state.db, &q).await?))
}
