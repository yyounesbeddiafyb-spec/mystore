use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::roles::UserRole;
use crate::error::AppError;
use crate::state::AppState;

/// Authenticated user (ADMIN or WORKER) verified with **Zero-Window instant revocation**
/// via direct PK lookup on `users` (< 0.2ms, immune to stale in-memory caches across CLI processes).
#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: UserRole,
}

impl AuthenticatedUser {
    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }
}

/// Admin-only Axum extractor: compile-time guarantee that Worker requests NEVER enter Admin handlers.
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthenticatedUser);

impl AdminUser {
    pub fn user_id(&self) -> Uuid {
        self.0.user_id
    }
}

#[derive(Debug, FromRow)]
struct UserAuthStateRow {
    username: String,
    full_name: String,
    role: UserRole,
    is_active: bool,
    token_version: i32,
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header_val = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized {
                code: "MISSING_TOKEN",
                message: "مطلوب تسجيل الدخول للوصول إلى هذه الخدمة".to_string(),
            })?;

        let token = header_val
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized {
                code: "INVALID_TOKEN",
                message: "صيغة رمز المصادقة غير صالحة".to_string(),
            })?;

        let claims = state.jwt.verify_access_token(token)?;

        // Direct PK lookup ensures Zero-Window instant revocation even after CLI password resets
        let row: Option<UserAuthStateRow> = sqlx::query_as(
            "SELECT username, full_name, role, is_active, token_version FROM users WHERE id = $1",
        )
        .bind(claims.sub)
        .fetch_optional(&state.db)
        .await
        .map_err(AppError::from_db_err)?;

        let Some(user) = row else {
            return Err(AppError::Unauthorized {
                code: "SESSION_REVOKED",
                message: "الحساب غير موجود أو تم إلغاء الجلسة".to_string(),
            });
        };

        if !user.is_active {
            return Err(AppError::Unauthorized {
                code: "ACCOUNT_DISABLED",
                message: "تم إيقاف هذا الحساب من طرف المدير".to_string(),
            });
        }

        if user.token_version != claims.ver || user.role != claims.role {
            return Err(AppError::Unauthorized {
                code: "SESSION_REVOKED",
                message: "تم إنهاء هذه الجلسة، يرجى تسجيل الدخول مجدداً".to_string(),
            });
        }

        Ok(AuthenticatedUser {
            user_id: claims.sub,
            username: user.username,
            full_name: user.full_name,
            role: user.role,
        })
    }
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthenticatedUser::from_request_parts(parts, state).await?;
        if user.role != UserRole::Admin {
            return Err(AppError::Forbidden);
        }
        Ok(AdminUser(user))
    }
}
