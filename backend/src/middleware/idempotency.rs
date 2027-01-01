use std::collections::BTreeMap;

use axum::{
    Json,
    extract::FromRequestParts,
    http::{HeaderName, HeaderValue, StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::AppError;

pub static IDEMPOTENCY_KEY_HEADER: HeaderName = HeaderName::from_static("idempotency-key");
pub static IDEMPOTENT_REPLAYED_HEADER: HeaderName = HeaderName::from_static("idempotent-replayed");

/// Required `Idempotency-Key` (UUID) header extractor for all mutating financial endpoints.
#[derive(Debug, Clone, Copy)]
pub struct IdempotencyKey(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for IdempotencyKey {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let raw = parts
            .headers
            .get(&IDEMPOTENCY_KEY_HEADER)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AppError::validation("ترويسة Idempotency-Key مطلوبة لجميع العمليات المالية")
            })?;

        let uuid = Uuid::parse_str(raw.trim()).map_err(|_| {
            AppError::validation("قيمة Idempotency-Key يجب أن تكون معرّف UUID صالحاً")
        })?;
        Ok(Self(uuid))
    }
}

/// Recursively canonicalizes JSON objects by sorting keys alphabetically via `BTreeMap`.
/// Guaranteed to produce byte-for-byte identical hashes to Android's `CanonicalJsonSerializer`.
pub fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

pub fn compute_canonical_request_hash<T: Serialize>(
    method: &str,
    normalized_path: &str,
    payload: &T,
) -> Result<String, AppError> {
    let val = serde_json::to_value(payload)
        .map_err(|e| AppError::Internal(format!("Request serialization error: {e}")))?;
    let canonical = canonicalize_json(&val);
    let body_str = serde_json::to_string(&canonical)
        .map_err(|e| AppError::Internal(format!("Canonical JSON error: {e}")))?;

    let mut hasher = Sha256::new();
    hasher.update(method.as_bytes());
    hasher.update(b"\n");
    hasher.update(normalized_path.as_bytes());
    hasher.update(b"\n");
    hasher.update(body_str.as_bytes());
    Ok(hex::encode(hasher.finalize()))
}

#[derive(Debug, FromRow)]
struct IdempotencyRecordRow {
    request_hash: String,
    response_status: Option<i16>,
    response_body: Option<Value>,
}

/// RAII transaction guard bound to a reserved `(actor_user_id, idempotency_key)` row.
/// If dropped without calling `commit()`, PostgreSQL rolls back both the business changes
/// and the idempotency reservation atomically.
pub struct IdempotentTx<'a> {
    tx: Transaction<'a, Postgres>,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
}

impl<'a> IdempotentTx<'a> {
    pub fn tx(&mut self) -> &mut Transaction<'a, Postgres> {
        &mut self.tx
    }

    pub async fn commit<Resp: Serialize>(
        mut self,
        status: StatusCode,
        resource_id: Option<Uuid>,
        resp_dto: Resp,
    ) -> Result<Response, AppError> {
        let body_json = serde_json::to_value(&resp_dto)
            .map_err(|e| AppError::Internal(format!("Response JSON serialize error: {e}")))?;

        sqlx::query(
            r#"
            UPDATE idempotency_keys
            SET response_status = $3,
                response_body = $4,
                resource_id = $5
            WHERE actor_user_id = $1 AND idempotency_key = $2
            "#,
        )
        .bind(self.actor_user_id)
        .bind(self.idempotency_key)
        .bind(i16::try_from(status.as_u16()).unwrap_or(200))
        .bind(&body_json)
        .bind(resource_id)
        .execute(&mut *self.tx)
        .await
        .map_err(AppError::from_db_err)?;

        self.tx.commit().await.map_err(AppError::from_db_err)?;
        Ok((status, Json(body_json)).into_response())
    }
}

pub enum IdempotentGate<'a> {
    Replayed(Response),
    Proceed(IdempotentTx<'a>),
}

/// Begins a PostgreSQL ACID transaction protected by `(actor_user_id, idempotency_key)`:
/// - Same key + same canonical request hash -> `IdempotentGate::Replayed` with `Idempotent-Replayed: true`.
/// - Same key + different request hash -> `409 IDEMPOTENCY_KEY_CONFLICT`.
/// - Concurrent duplicate request waiting past lock timeout -> `409 IDEMPOTENCY_IN_PROGRESS` (`Retry-After: 1`).
pub async fn begin_idempotent_tx<'a, Req: Serialize>(
    pool: &'a PgPool,
    actor_user_id: Uuid,
    idempotency_key: Uuid,
    method: &str,
    endpoint: &str,
    request_payload: &Req,
) -> Result<IdempotentGate<'a>, AppError> {
    let request_hash = compute_canonical_request_hash(method, endpoint, request_payload)?;
    let mut tx = pool.begin().await.map_err(AppError::from_db_err)?;

    // Global Lock Hierarchy Level 1: reserve `(actor_user_id, idempotency_key)` first
    let inserted: Option<Uuid> = sqlx::query_scalar(
        r#"
        INSERT INTO idempotency_keys (actor_user_id, idempotency_key, endpoint, request_hash)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (actor_user_id, idempotency_key) DO NOTHING
        RETURNING actor_user_id
        "#,
    )
    .bind(actor_user_id)
    .bind(idempotency_key)
    .bind(endpoint)
    .bind(&request_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_lock_timeout)?;

    if inserted.is_none() {
        let existing: IdempotencyRecordRow = sqlx::query_as(
            r#"
            SELECT request_hash, response_status, response_body
            FROM idempotency_keys
            WHERE actor_user_id = $1 AND idempotency_key = $2
            FOR UPDATE
            "#,
        )
        .bind(actor_user_id)
        .bind(idempotency_key)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_lock_timeout)?;

        if existing.request_hash.trim() != request_hash {
            return Err(AppError::idempotency_conflict());
        }

        let (Some(code_i16), Some(body)) = (existing.response_status, existing.response_body) else {
            return Err(AppError::idempotency_in_progress());
        };

        let status = StatusCode::from_u16(u16::try_from(code_i16).unwrap_or(200))
            .unwrap_or(StatusCode::OK);
        let mut resp = (status, Json(body)).into_response();
        resp.headers_mut().insert(
            IDEMPOTENT_REPLAYED_HEADER.clone(),
            HeaderValue::from_static("true"),
        );
        return Ok(IdempotentGate::Replayed(resp));
    }

    Ok(IdempotentGate::Proceed(IdempotentTx {
        tx,
        actor_user_id,
        idempotency_key,
    }))
}

fn map_lock_timeout(err: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(db_err) = &err
        && db_err.code().as_deref() == Some("55P03")
    {
        return AppError::idempotency_in_progress();
    }
    AppError::from_db_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_hash_is_order_independent() {
        let a = json!({ "b": 2, "a": { "z": 1, "m": [3, 4] } });
        let b = json!({ "a": { "m": [3, 4], "z": 1 }, "b": 2 });
        let ha = compute_canonical_request_hash("POST", "/api/v1/orders/custom", &a).unwrap();
        let hb = compute_canonical_request_hash("POST", "/api/v1/orders/custom", &b).unwrap();
        assert_eq!(ha, hb);
        assert_eq!(ha.len(), 64);
    }
}
