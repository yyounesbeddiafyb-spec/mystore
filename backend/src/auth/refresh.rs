use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::domain::roles::UserRole;
use crate::error::AppError;

pub fn generate_opaque_refresh_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let raw = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_refresh_token(&raw);
    (raw, hash)
}

pub fn hash_refresh_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

/// Inserts a brand-new refresh token belonging to `family_id` (or creates a fresh family on login).
pub async fn issue_refresh_token(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    family_id: Uuid,
    ttl_days: i64,
) -> Result<(Uuid, String), AppError> {
    let (raw, token_hash) = generate_opaque_refresh_token();
    let expires_at = Utc::now() + Duration::days(ttl_days);

    let token_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO refresh_tokens (user_id, family_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(family_id)
    .bind(&token_hash)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok((token_id, raw))
}

#[derive(Debug, FromRow)]
struct RefreshRow {
    id: Uuid,
    user_id: Uuid,
    family_id: Uuid,
    replaced_by_id: Option<Uuid>,
    revoked_at: Option<chrono::DateTime<Utc>>,
    expires_at: chrono::DateTime<Utc>,
    is_active: bool,
    role: UserRole,
    token_version: i32,
}

pub struct RotatedSession {
    pub user_id: Uuid,
    pub role: UserRole,
    pub token_version: i32,
    pub new_refresh_token: String,
}

/// Rotates a refresh token atomically with **Reuse Detection**:
/// - If an already-revoked or already-replaced token is replayed, revokes the ENTIRE token family
///   and increments `users.token_version` so any stolen access/refresh tokens are immediately neutralized!
pub async fn rotate_refresh_token(
    pool: &sqlx::PgPool,
    raw_token: &str,
    ttl_days: i64,
) -> Result<RotatedSession, AppError> {
    let token_hash = hash_refresh_token(raw_token);
    let mut tx = pool.begin().await.map_err(AppError::from_db_err)?;

    let row_opt: Option<RefreshRow> = sqlx::query_as(
        r#"
        SELECT rt.id, rt.user_id, rt.family_id, rt.replaced_by_id, rt.revoked_at, rt.expires_at,
               u.is_active, u.role, u.token_version
        FROM refresh_tokens rt
        JOIN users u ON u.id = rt.user_id
        WHERE rt.token_hash = $1
        FOR UPDATE OF rt
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::from_db_err)?;

    let Some(row) = row_opt else {
        return Err(AppError::Unauthorized {
            code: "SESSION_REVOKED",
            message: "انتهت الجلسة أو تم إلغاؤها، يرجى تسجيل الدخول مجدداً".to_string(),
        });
    };

    if !row.is_active {
        return Err(AppError::Unauthorized {
            code: "ACCOUNT_DISABLED",
            message: "تم إيقاف هذا الحساب من طرف المدير".to_string(),
        });
    }

    // Reuse Detection: previously rotated or revoked token presented again -> compromise!
    if row.revoked_at.is_some() || row.replaced_by_id.is_some() {
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE family_id = $1",
        )
        .bind(row.family_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

        sqlx::query("UPDATE users SET token_version = token_version + 1, updated_at = NOW() WHERE id = $1")
            .bind(row.user_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::from_db_err)?;

        crate::db::audit::record_audit_log(
            &mut tx,
            Some(row.user_id),
            "REFRESH_TOKEN_REUSE_DETECTED",
            "USER",
            Some(row.user_id),
            Some("إعادة استخدام رمز تجديد قديم — تم إبطال عائلة الجلسة بالكامل"),
            None,
            None,
        )
        .await?;

        tx.commit().await.map_err(AppError::from_db_err)?;

        return Err(AppError::Unauthorized {
            code: "SESSION_REVOKED",
            message: "تم اكتشاف استخدام غير آمن للجلسة وإلغاؤها فوراً، يرجى إعادة تسجيل الدخول".to_string(),
        });
    }

    if row.expires_at <= Utc::now() {
        sqlx::query("UPDATE refresh_tokens SET revoked_at = NOW() WHERE id = $1")
            .bind(row.id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::from_db_err)?;
        tx.commit().await.map_err(AppError::from_db_err)?;
        return Err(AppError::Unauthorized {
            code: "SESSION_REVOKED",
            message: "انتهت صلاحية الجلسة، يرجى تسجيل الدخول مجدداً".to_string(),
        });
    }

    let (new_id, new_raw) = issue_refresh_token(&mut tx, row.user_id, row.family_id, ttl_days).await?;

    sqlx::query("UPDATE refresh_tokens SET revoked_at = NOW(), replaced_by_id = $2 WHERE id = $1")
        .bind(row.id)
        .bind(new_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

    tx.commit().await.map_err(AppError::from_db_err)?;

    Ok(RotatedSession {
        user_id: row.user_id,
        role: row.role,
        token_version: row.token_version,
        new_refresh_token: new_raw,
    })
}

/// Revokes a single session family on explicit logout.
pub async fn revoke_refresh_token(pool: &sqlx::PgPool, raw_token: &str) -> Result<(), AppError> {
    let token_hash = hash_refresh_token(raw_token);
    sqlx::query(
        r#"
        UPDATE refresh_tokens
        SET revoked_at = COALESCE(revoked_at, NOW())
        WHERE family_id IN (SELECT family_id FROM refresh_tokens WHERE token_hash = $1)
        "#,
    )
    .bind(&token_hash)
    .execute(pool)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(())
}
