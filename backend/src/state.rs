use std::sync::Arc;

use sqlx::PgPool;

use crate::auth::{jwt::JwtService, password::PasswordService};

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt: Arc<JwtService>,
    pub password: Arc<PasswordService>,
    pub refresh_token_ttl_days: i64,
}
