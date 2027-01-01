use axum::{Json, extract::State};
use sqlx::FromRow;
use uuid::Uuid;

use crate::api::dto::common::{
    AuthTokensResponse, AuthUserProfile, LoginRequest, LogoutRequest, RefreshRequest,
};
use crate::auth::{
    extractors::AuthenticatedUser,
    refresh::{issue_refresh_token, revoke_refresh_token, rotate_refresh_token},
};
use crate::db::audit::record_audit_log;
use crate::domain::roles::UserRole;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, FromRow)]
struct UserLoginRow {
    id: Uuid,
    username: String,
    full_name: String,
    password_hash: String,
    role: UserRole,
    is_active: bool,
    token_version: i32,
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthTokensResponse>, AppError> {
    let username = req.username.trim();
    if username.is_empty() || req.password.is_empty() {
        return Err(AppError::Unauthorized {
            code: "INVALID_CREDENTIALS",
            message: "اسم المستخدم أو كلمة المرور غير صحيحة".to_string(),
        });
    }

    let user_opt: Option<UserLoginRow> = sqlx::query_as(
        "SELECT id, username, full_name, password_hash, role, is_active, token_version FROM users WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(&state.db)
    .await
    .map_err(AppError::from_db_err)?;

    let Some(user) = user_opt else {
        // Timing equalization against username enumeration
        state.password.run_dummy_verify(req.password).await;
        return Err(AppError::Unauthorized {
            code: "INVALID_CREDENTIALS",
            message: "اسم المستخدم أو كلمة المرور غير صحيحة".to_string(),
        });
    };

    let valid = state
        .password
        .verify_password(req.password, user.password_hash)
        .await?;

    if !valid {
        return Err(AppError::Unauthorized {
            code: "INVALID_CREDENTIALS",
            message: "اسم المستخدم أو كلمة المرور غير صحيحة".to_string(),
        });
    }

    if !user.is_active {
        return Err(AppError::Unauthorized {
            code: "ACCOUNT_DISABLED",
            message: "تم إيقاف هذا الحساب من طرف المدير".to_string(),
        });
    }

    let mut tx = state.db.begin().await.map_err(AppError::from_db_err)?;
    let family_id = Uuid::now_v7();
    let (_, raw_refresh) =
        issue_refresh_token(&mut tx, user.id, family_id, state.refresh_token_ttl_days).await?;

    sqlx::query("UPDATE users SET last_login_at = NOW() WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

    record_audit_log(
        &mut tx,
        Some(user.id),
        "USER_LOGIN",
        "USER",
        Some(user.id),
        None,
        None,
        Some(serde_json::json!({ "role": user.role })),
    )
    .await?;

    tx.commit().await.map_err(AppError::from_db_err)?;

    let access_token = state
        .jwt
        .issue_access_token(user.id, user.role, user.token_version)?;

    Ok(Json(AuthTokensResponse {
        access_token,
        refresh_token: raw_refresh,
        expires_in_secs: state.jwt.access_ttl_secs(),
        user: AuthUserProfile {
            id: user.id,
            username: user.username,
            full_name: user.full_name,
            role: user.role,
        },
    }))
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthTokensResponse>, AppError> {
    let rotated =
        rotate_refresh_token(&state.db, req.refresh_token.trim(), state.refresh_token_ttl_days)
            .await?;

    let (username, full_name): (String, String) =
        sqlx::query_as("SELECT username, full_name FROM users WHERE id = $1")
            .bind(rotated.user_id)
            .fetch_one(&state.db)
            .await
            .map_err(AppError::from_db_err)?;

    let access_token = state.jwt.issue_access_token(
        rotated.user_id,
        rotated.role,
        rotated.token_version,
    )?;

    Ok(Json(AuthTokensResponse {
        access_token,
        refresh_token: rotated.new_refresh_token,
        expires_in_secs: state.jwt.access_ttl_secs(),
        user: AuthUserProfile {
            id: rotated.user_id,
            username,
            full_name,
            role: rotated.role,
        },
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(req): Json<LogoutRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    revoke_refresh_token(&state.db, req.refresh_token.trim()).await?;
    Ok(Json(serde_json::json!({ "status": "logged_out" })))
}

pub async fn me(user: AuthenticatedUser) -> Json<AuthUserProfile> {
    Json(AuthUserProfile {
        id: user.user_id,
        username: user.username,
        full_name: user.full_name,
        role: user.role,
    })
}
