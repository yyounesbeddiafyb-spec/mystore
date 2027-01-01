use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::password::PasswordService;
use crate::db::{audit::record_audit_log, locking::BOOTSTRAP_ADVISORY_LOCK_KEY};
use crate::domain::roles::UserRole;
use crate::error::AppError;

/// Atomically bootstraps the very first Admin account on the VPS.
/// Protected by `pg_advisory_xact_lock(7742001)` + single-row `system_bootstrap_state` table.
/// Fails permanently if bootstrap has already run or any user already exists.
pub async fn bootstrap_first_admin(
    pool: &PgPool,
    password_service: &PasswordService,
    username: &str,
    full_name: &str,
    plain_password: String,
) -> Result<Uuid, AppError> {
    let trimmed_user = username.trim();
    let trimmed_name = full_name.trim();
    if trimmed_user.len() < 3 {
        return Err(AppError::validation(
            "اسم المستخدم يجب أن يحتوي على 3 أحرف على الأقل",
        ));
    }
    if trimmed_name.len() < 2 {
        return Err(AppError::validation("الاسم الكامل مطلوب"));
    }

    let password_hash = password_service.hash_password(plain_password).await?;

    let mut tx = pool.begin().await.map_err(AppError::from_db_err)?;

    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(BOOTSTRAP_ADVISORY_LOCK_KEY)
        .execute(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

    let already_done: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM system_bootstrap_state WHERE id = 1)")
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::from_db_err)?;

    let any_user_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

    if already_done || any_user_exists {
        return Err(AppError::Conflict {
            code: "BOOTSTRAP_ALREADY_COMPLETED",
            message: "تمت تهيئة المدير الأول مسبقاً؛ لا يمكن إعادة تشغيل Bootstrap".to_string(),
            retry_after_secs: None,
        });
    }

    let admin_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (username, full_name, password_hash, role, is_active, token_version)
        VALUES ($1, $2, $3, $4, TRUE, 1)
        RETURNING id
        "#,
    )
    .bind(trimmed_user)
    .bind(trimmed_name)
    .bind(&password_hash)
    .bind(UserRole::Admin)
    .fetch_one(&mut *tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query("INSERT INTO system_bootstrap_state (id, initial_admin_id) VALUES (1, $1)")
        .bind(admin_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::from_db_err)?;

    record_audit_log(
        &mut tx,
        Some(admin_id),
        "FIRST_ADMIN_BOOTSTRAPPED",
        "USER",
        Some(admin_id),
        Some("تهيئة أول مدير للنظام عبر CLI"),
        None,
        Some(serde_json::json!({ "username": trimmed_user, "role": "ADMIN" })),
    )
    .await?;

    tx.commit().await.map_err(AppError::from_db_err)?;
    Ok(admin_id)
}

/// Emergency CLI password reset for an Admin account.
/// Increments `token_version` and revokes all active refresh tokens immediately (Zero-Window).
pub async fn reset_admin_password_cli(
    pool: &PgPool,
    password_service: &PasswordService,
    username: &str,
    new_plain_password: String,
) -> Result<Uuid, AppError> {
    let password_hash = password_service.hash_password(new_plain_password).await?;
    let mut tx = pool.begin().await.map_err(AppError::from_db_err)?;

    let admin_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE users
        SET password_hash = $2,
            token_version = token_version + 1,
            must_change_password = FALSE,
            updated_at = NOW()
        WHERE username = $1 AND role = 'ADMIN'
        RETURNING id
        "#,
    )
    .bind(username.trim())
    .bind(&password_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(AppError::from_db_err)?;

    let Some(admin_id) = admin_id else {
        return Err(AppError::NotFound("حساب المدير غير موجود".to_string()));
    };

    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1",
    )
    .bind(admin_id)
    .execute(&mut *tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        &mut tx,
        Some(admin_id),
        "ADMIN_PASSWORD_RESET_CLI",
        "USER",
        Some(admin_id),
        Some("إعادة تعيين كلمة سر المدير عبر CLI وإبطال كافة الجلسات فوراً"),
        None,
        None,
    )
    .await?;

    tx.commit().await.map_err(AppError::from_db_err)?;
    Ok(admin_id)
}
