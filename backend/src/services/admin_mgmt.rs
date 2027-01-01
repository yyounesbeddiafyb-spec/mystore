use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::phase3::{
    AdminUserDto, AuditLogDto, AuditLogsQuery, CreateUserRequest, ResetUserPasswordRequest,
    ShopSettingsDto, UpdateTailoringCutSettingsRequest, UpdateUserStatusRequest,
};
use crate::auth::password::PasswordService;
use crate::db::audit::record_audit_log;
use crate::domain::roles::{TailoringShareMode, UserRole};
use crate::error::AppError;

// ============================================================================
// Shop Settings (Case 3 Shop Cut & Anti-Oracle Worker Caps)
// ============================================================================

#[derive(Debug, FromRow)]
struct SettingsRow {
    shop_name: String,
    currency_code: String,
    tailoring_only_share_mode: TailoringShareMode,
    tailoring_only_share_fixed_dzd: i64,
    tailoring_only_share_bps: i32,
    max_worker_concession_bps: Option<i32>,
    max_worker_expense_dzd: Option<i64>,
    max_worker_tailor_advance_dzd: Option<i64>,
    allow_credit_on_fabric_sale: bool,
    allow_credit_on_ready_made: bool,
}

impl From<SettingsRow> for ShopSettingsDto {
    fn from(r: SettingsRow) -> Self {
        Self {
            shop_name: r.shop_name,
            currency_code: r.currency_code.trim().to_string(),
            tailoring_only_share_mode: r.tailoring_only_share_mode,
            tailoring_only_share_fixed_dzd: r.tailoring_only_share_fixed_dzd,
            tailoring_only_share_bps: r.tailoring_only_share_bps,
            max_worker_concession_bps: r.max_worker_concession_bps,
            max_worker_expense_dzd: r.max_worker_expense_dzd,
            max_worker_tailor_advance_dzd: r.max_worker_tailor_advance_dzd,
            allow_credit_on_fabric_sale: r.allow_credit_on_fabric_sale,
            allow_credit_on_ready_made: r.allow_credit_on_ready_made,
        }
    }
}

pub async fn get_settings(pool: &PgPool) -> Result<ShopSettingsDto, AppError> {
    let row: SettingsRow = sqlx::query_as(
        r#"
        SELECT shop_name, currency_code, tailoring_only_share_mode,
               tailoring_only_share_fixed_dzd, tailoring_only_share_bps,
               max_worker_concession_bps, max_worker_expense_dzd,
               max_worker_tailor_advance_dzd,
               allow_credit_on_fabric_sale, allow_credit_on_ready_made
        FROM shop_settings WHERE id = 1
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(ShopSettingsDto::from(row))
}

pub async fn update_tailoring_cut_settings_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    req: &UpdateTailoringCutSettingsRequest,
) -> Result<ShopSettingsDto, AppError> {
    let old: SettingsRow = sqlx::query_as(
        r#"
        SELECT shop_name, currency_code, tailoring_only_share_mode,
               tailoring_only_share_fixed_dzd, tailoring_only_share_bps,
               max_worker_concession_bps, max_worker_expense_dzd,
               max_worker_tailor_advance_dzd,
               allow_credit_on_fabric_sale, allow_credit_on_ready_made
        FROM shop_settings WHERE id = 1 FOR UPDATE
        "#,
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let new_fixed = req
        .fixed_dzd
        .map(|v| v.as_i64())
        .unwrap_or(old.tailoring_only_share_fixed_dzd);
    let new_bps = req
        .percentage_bps
        .map(|v| v.as_i32())
        .unwrap_or(old.tailoring_only_share_bps);
    let new_concession_cap = match req.max_worker_concession_bps {
        Some(opt) => opt.map(|v| v.as_i32()),
        None => old.max_worker_concession_bps,
    };
    let new_expense_cap = match req.max_worker_expense_dzd {
        Some(opt) => opt.map(|v| v.as_i64()),
        None => old.max_worker_expense_dzd,
    };
    let new_advance_cap = match req.max_worker_tailor_advance_dzd {
        Some(opt) => opt.map(|v| v.as_i64()),
        None => old.max_worker_tailor_advance_dzd,
    };
    let new_credit_fabric = req
        .allow_credit_on_fabric_sale
        .unwrap_or(old.allow_credit_on_fabric_sale);
    let new_credit_rm = req
        .allow_credit_on_ready_made
        .unwrap_or(old.allow_credit_on_ready_made);

    let updated: SettingsRow = sqlx::query_as(
        r#"
        UPDATE shop_settings
        SET tailoring_only_share_mode = $1,
            tailoring_only_share_fixed_dzd = $2,
            tailoring_only_share_bps = $3,
            max_worker_concession_bps = $4,
            max_worker_expense_dzd = $5,
            max_worker_tailor_advance_dzd = $6,
            allow_credit_on_fabric_sale = $7,
            allow_credit_on_ready_made = $8,
            updated_by_user_id = $9,
            updated_at = NOW()
        WHERE id = 1
        RETURNING shop_name, currency_code, tailoring_only_share_mode,
                  tailoring_only_share_fixed_dzd, tailoring_only_share_bps,
                  max_worker_concession_bps, max_worker_expense_dzd,
                  max_worker_tailor_advance_dzd,
                  allow_credit_on_fabric_sale, allow_credit_on_ready_made
        "#,
    )
    .bind(req.mode)
    .bind(new_fixed)
    .bind(new_bps)
    .bind(new_concession_cap)
    .bind(new_expense_cap)
    .bind(new_advance_cap)
    .bind(new_credit_fabric)
    .bind(new_credit_rm)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "SHOP_SETTINGS_UPDATED",
        "SHOP_SETTINGS",
        None,
        None,
        Some(serde_json::json!({
            "mode": old.tailoring_only_share_mode,
            "fixed_dzd": old.tailoring_only_share_fixed_dzd,
            "bps": old.tailoring_only_share_bps,
            "max_worker_concession_bps": old.max_worker_concession_bps,
            "max_worker_expense_dzd": old.max_worker_expense_dzd
        })),
        Some(serde_json::json!({
            "mode": updated.tailoring_only_share_mode,
            "fixed_dzd": updated.tailoring_only_share_fixed_dzd,
            "bps": updated.tailoring_only_share_bps,
            "max_worker_concession_bps": updated.max_worker_concession_bps,
            "max_worker_expense_dzd": updated.max_worker_expense_dzd
        })),
    )
    .await?;

    Ok(ShopSettingsDto::from(updated))
}

// ============================================================================
// Admin Users Management (Instant Zero-Window Disable & Password Reset)
// ============================================================================

#[derive(Debug, FromRow)]
struct UserAdminRow {
    id: Uuid,
    username: String,
    full_name: String,
    role: UserRole,
    is_active: bool,
    last_login_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<UserAdminRow> for AdminUserDto {
    fn from(r: UserAdminRow) -> Self {
        Self {
            id: r.id,
            username: r.username,
            full_name: r.full_name,
            role: r.role,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
        }
    }
}

pub async fn list_users(pool: &PgPool) -> Result<Vec<AdminUserDto>, AppError> {
    let rows: Vec<UserAdminRow> = sqlx::query_as(
        r#"
        SELECT id, username, full_name, role, is_active, last_login_at, created_at
        FROM users
        ORDER BY role ASC, created_at ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(rows.into_iter().map(AdminUserDto::from).collect())
}

pub async fn create_user_tx(
    tx: &mut Transaction<'_, Postgres>,
    password_svc: &PasswordService,
    admin_user_id: Uuid,
    req: &CreateUserRequest,
) -> Result<AdminUserDto, AppError> {
    let username = req.username.trim();
    let full_name = req.full_name.trim();
    if username.chars().count() < 3 {
        return Err(AppError::validation(
            "اسم المستخدم يجب أن يحتوي على 3 أحرف على الأقل",
        ));
    }
    if full_name.chars().count() < 2 {
        return Err(AppError::validation("الاسم الكامل مطلوب"));
    }

    let hash = password_svc.hash_password(req.password.clone()).await?;

    let row: UserAdminRow = sqlx::query_as(
        r#"
        INSERT INTO users (username, full_name, password_hash, role, is_active, token_version)
        VALUES ($1, $2, $3, $4, TRUE, 1)
        RETURNING id, username, full_name, role, is_active, last_login_at, created_at
        "#,
    )
    .bind(username)
    .bind(full_name)
    .bind(&hash)
    .bind(req.role)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "USER_CREATED",
        "USER",
        Some(row.id),
        None,
        None,
        Some(serde_json::json!({ "username": row.username, "role": row.role })),
    )
    .await?;

    Ok(AdminUserDto::from(row))
}

pub async fn update_user_status_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    target_user_id: Uuid,
    req: &UpdateUserStatusRequest,
) -> Result<AdminUserDto, AppError> {
    if target_user_id == admin_user_id && !req.is_active {
        return Err(AppError::Unprocessable {
            code: "CANNOT_DISABLE_SELF",
            message: "لا يمكنك إيقاف حسابك الشخصي كمدير".to_string(),
        });
    }

    // Increment token_version when disabling so access tokens die instantaneously (Zero-Window)
    let updated: Option<UserAdminRow> = sqlx::query_as(
        r#"
        UPDATE users
        SET is_active = $2,
            token_version = CASE WHEN $2 = FALSE THEN token_version + 1 ELSE token_version END,
            updated_at = NOW()
        WHERE id = $1
        RETURNING id, username, full_name, role, is_active, last_login_at, created_at
        "#,
    )
    .bind(target_user_id)
    .bind(req.is_active)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let Some(user) = updated else {
        return Err(AppError::NotFound("المستخدم غير موجود".to_string()));
    };

    if !req.is_active {
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1",
        )
        .bind(target_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        if req.is_active {
            "USER_ENABLED"
        } else {
            "USER_DISABLED"
        },
        "USER",
        Some(target_user_id),
        req.reason.as_deref(),
        None,
        Some(serde_json::json!({ "is_active": req.is_active })),
    )
    .await?;

    Ok(AdminUserDto::from(user))
}

pub async fn reset_user_password_tx(
    tx: &mut Transaction<'_, Postgres>,
    password_svc: &PasswordService,
    admin_user_id: Uuid,
    target_user_id: Uuid,
    req: &ResetUserPasswordRequest,
) -> Result<AdminUserDto, AppError> {
    let hash = password_svc
        .hash_password(req.new_password.clone())
        .await?;

    let updated: Option<UserAdminRow> = sqlx::query_as(
        r#"
        UPDATE users
        SET password_hash = $2,
            token_version = token_version + 1,
            updated_at = NOW()
        WHERE id = $1
        RETURNING id, username, full_name, role, is_active, last_login_at, created_at
        "#,
    )
    .bind(target_user_id)
    .bind(&hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let Some(user) = updated else {
        return Err(AppError::NotFound("المستخدم غير موجود".to_string()));
    };

    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1",
    )
    .bind(target_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "USER_PASSWORD_RESET",
        "USER",
        Some(target_user_id),
        None,
        None,
        None,
    )
    .await?;

    Ok(AdminUserDto::from(user))
}

// ============================================================================
// Audit Logs Query (Admin Only)
// ============================================================================

#[derive(Debug, FromRow)]
struct AuditLogRow {
    id: Uuid,
    actor_user_id: Option<Uuid>,
    actor_name: Option<String>,
    action: String,
    entity_type: String,
    entity_id: Option<Uuid>,
    reason: Option<String>,
    before_state: Option<serde_json::Value>,
    after_state: Option<serde_json::Value>,
    created_at: DateTime<Utc>,
}

pub async fn list_audit_logs(
    pool: &PgPool,
    q: &AuditLogsQuery,
) -> Result<Vec<AuditLogDto>, AppError> {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let rows: Vec<AuditLogRow> = sqlx::query_as(
        r#"
        SELECT al.id, al.actor_user_id, u.full_name AS actor_name,
               al.action, al.entity_type, al.entity_id, al.reason,
               al.before_state, al.after_state, al.created_at
        FROM audit_logs al
        LEFT JOIN users u ON u.id = al.actor_user_id
        WHERE ($1::TEXT IS NULL OR al.entity_type = $1)
        ORDER BY al.created_at DESC
        LIMIT $2
        "#,
    )
    .bind(q.entity_type.as_deref())
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows
        .into_iter()
        .map(|r| AuditLogDto {
            id: r.id,
            actor_user_id: r.actor_user_id,
            actor_name: r.actor_name,
            action: r.action,
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            reason: r.reason,
            before_state: r.before_state,
            after_state: r.after_state,
            created_at: r.created_at,
        })
        .collect())
}
