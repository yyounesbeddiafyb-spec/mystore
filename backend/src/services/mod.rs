pub mod admin_mgmt;
pub mod cancellation;
pub mod cashbox;
pub mod debts;
pub mod delivery;
pub mod fabric_sales;
pub mod fabrics;
pub mod orders;
pub mod ready_made;
pub mod ready_made_batches;
pub mod reports;
pub mod tailors;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::AppError;

/// Finds an existing customer by normalized phone (when provided) or creates a new customer record.
pub async fn find_or_create_customer(
    tx: &mut Transaction<'_, Postgres>,
    full_name: &str,
    phone: Option<&str>,
) -> Result<(Uuid, String, Option<String>), AppError> {
    let clean_name = full_name.trim();
    if clean_name.chars().count() < 2 {
        return Err(AppError::validation(
            "اسم الزبون يجب أن يحتوي على حرفين على الأقل",
        ));
    }
    let clean_phone = phone
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if let Some(ref ph) = clean_phone
        && let Some(existing_id) =
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM customers WHERE phone = $1 LIMIT 1")
                .bind(ph)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?
    {
        return Ok((existing_id, clean_name.to_string(), Some(ph.clone())));
    }

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO customers (full_name, phone) VALUES ($1, $2) RETURNING id",
    )
    .bind(clean_name)
    .bind(&clean_phone)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok((id, clean_name.to_string(), clean_phone))
}

/// Returns the Phase 1 unified tailor pool ID.
pub async fn get_default_tailor_id(tx: &mut Transaction<'_, Postgres>) -> Result<Uuid, AppError> {
    sqlx::query_scalar("SELECT id FROM tailors WHERE is_default_pool = TRUE LIMIT 1")
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or_else(|| AppError::Internal("حساب الخياطين الموحد الافتراضي غير موجود".to_string()))
}
