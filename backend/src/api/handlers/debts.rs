use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use uuid::Uuid;

use crate::api::dto::phase3::{
    CustomerDebtDto, DebtsQuery, RepayDebtRequest, WriteOffDebtRequest,
};
use crate::auth::extractors::{AdminUser, AuthenticatedUser};
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::debts;
use crate::state::AppState;

pub async fn list_debts(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Query(q): Query<DebtsQuery>,
) -> Result<Json<Vec<CustomerDebtDto>>, AppError> {
    Ok(Json(debts::list_debts(&state.db, &q).await?))
}

pub async fn repay_debt(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(debt_id): Path<Uuid>,
    Json(req): Json<RepayDebtRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/debts/{debt_id}/payments");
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

    let dto = debts::repay_debt_tx(gate.tx(), user.user_id, idem_key, debt_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}

pub async fn write_off_debt(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(debt_id): Path<Uuid>,
    Json(req): Json<WriteOffDebtRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/debts/{debt_id}/write-off");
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
        debts::write_off_debt_tx(gate.tx(), admin.user_id(), idem_key, debt_id, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::OK, Some(id), dto).await
}
