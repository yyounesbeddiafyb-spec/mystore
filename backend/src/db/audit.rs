use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::AppError;

/// Appends an immutable audit trail record inside the active ACID transaction.
#[allow(clippy::too_many_arguments)]
pub async fn record_audit_log(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    reason: Option<&str>,
    before_state: Option<serde_json::Value>,
    after_state: Option<serde_json::Value>,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            actor_user_id, action, entity_type, entity_id, reason, before_state, after_state
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(actor_user_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(reason)
    .bind(before_state)
    .bind(after_state)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;
    Ok(())
}
