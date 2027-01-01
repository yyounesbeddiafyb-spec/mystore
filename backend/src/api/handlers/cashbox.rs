use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use uuid::Uuid;

use crate::api::dto::phase3::{
    CashboxReconciliationRequest, CreateExpenseRequest, ExpenseDto, JournalEntryDto, LedgerQuery,
    OpeningBalanceRequest, OwnerEquityRequest, ReverseJournalEntryRequest, TailorBalanceDto,
    TailorPayoutRequest,
};
use crate::auth::extractors::{AdminUser, AuthenticatedUser};
use crate::error::AppError;
use crate::middleware::idempotency::{IdempotencyKey, IdempotentGate, begin_idempotent_tx};
use crate::services::cashbox;
use crate::state::AppState;

pub async fn create_expense(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CreateExpenseRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        user.user_id,
        idem_key,
        "POST",
        "/api/v1/expenses",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        cashbox::create_expense_tx(gate.tx(), user.user_id, user.role, idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn list_expenses(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Json<Vec<ExpenseDto>>, AppError> {
    Ok(Json(
        cashbox::list_expenses(&state.db, user.user_id, user.is_admin()).await?,
    ))
}

pub async fn owner_draw(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<OwnerEquityRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/owner-draws",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = cashbox::owner_draw_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn owner_injection(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<OwnerEquityRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/owner-injections",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = cashbox::owner_injection_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn opening_balance(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<OpeningBalanceRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/opening-balance",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = cashbox::opening_balance_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn list_tailor_balances(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<TailorBalanceDto>>, AppError> {
    Ok(Json(cashbox::list_tailor_balances(&state.db).await?))
}

pub async fn create_tailor_payout(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<TailorPayoutRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/tailors/payouts",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto = cashbox::create_tailor_payout_tx(gate.tx(), admin.user_id(), idem_key, &req).await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn create_reconciliation(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Json(req): Json<CashboxReconciliationRequest>,
) -> Result<Response, AppError> {
    let mut gate = match begin_idempotent_tx(
        &state.db,
        admin.user_id(),
        idem_key,
        "POST",
        "/api/v1/admin/cashbox/reconciliations",
        &req,
    )
    .await?
    {
        IdempotentGate::Replayed(resp) => return Ok(resp),
        IdempotentGate::Proceed(g) => g,
    };

    let dto =
        cashbox::create_cashbox_reconciliation_tx(gate.tx(), admin.user_id(), idem_key, &req)
            .await?;
    let id = dto.id;
    gate.commit(StatusCode::CREATED, Some(id), dto).await
}

pub async fn list_ledger(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<LedgerQuery>,
) -> Result<Json<Vec<JournalEntryDto>>, AppError> {
    Ok(Json(cashbox::list_journal_entries(&state.db, &q).await?))
}

pub async fn reverse_ledger_entry(
    State(state): State<AppState>,
    admin: AdminUser,
    IdempotencyKey(idem_key): IdempotencyKey,
    Path(entry_id): Path<Uuid>,
    Json(req): Json<ReverseJournalEntryRequest>,
) -> Result<Response, AppError> {
    let endpoint = format!("/api/v1/admin/ledger/{entry_id}/reverse");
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
        cashbox::reverse_journal_entry_tx(gate.tx(), admin.user_id(), idem_key, entry_id, &req)
            .await?;
    let rev_id = dto.reversal_entry_id;
    gate.commit(StatusCode::CREATED, Some(rev_id), dto).await
}
