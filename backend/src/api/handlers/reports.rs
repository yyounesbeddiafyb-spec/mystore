use axum::{
    Json,
    extract::{Query, State},
};

use crate::api::dto::phase3::{AdminDashboardReportDto, DashboardReportQuery, IntegrityCheckDto};
use crate::auth::extractors::AdminUser;
use crate::error::AppError;
use crate::services::reports;
use crate::state::AppState;

pub async fn dashboard_report(
    State(state): State<AppState>,
    _admin: AdminUser,
    Query(q): Query<DashboardReportQuery>,
) -> Result<Json<AdminDashboardReportDto>, AppError> {
    Ok(Json(reports::build_admin_dashboard_report(&state.db, &q).await?))
}

pub async fn integrity_report(
    State(state): State<AppState>,
    _admin: AdminUser,
) -> Result<Json<Vec<IntegrityCheckDto>>, AppError> {
    Ok(Json(reports::get_integrity_report(&state.db).await?))
}
