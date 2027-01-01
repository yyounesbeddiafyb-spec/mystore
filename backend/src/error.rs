use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

/// Unified application error that translates cleanly into HTTP responses
/// with standardized error codes and Arabic user messages — NEVER leaking
/// raw PostgreSQL internals, cashbox balances, or hidden shop shares.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("بيانات غير صالحة: {0}")]
    Validation(String),

    #[error("غير مصرح بالدخول: {code}")]
    Unauthorized { code: &'static str, message: String },

    #[error("ليست لديك الصلاحية لتنفيذ هذه العملية")]
    Forbidden,

    #[error("العنصر المطلوب غير موجود: {0}")]
    NotFound(String),

    #[error("تعارض في البيانات: {code}")]
    Conflict {
        code: &'static str,
        message: String,
        retry_after_secs: Option<u64>,
    },

    #[error("عملية مالية غير مسموحة: {code}")]
    Unprocessable { code: &'static str, message: String },

    #[error("خطأ داخلي في قاعدة البيانات")]
    Database(#[from] sqlx::Error),

    #[error("خطأ داخلي غير متوقع")]
    Internal(String),
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }

    pub fn insufficient_stock(fabric_name: &str, available_cm: i64, requested_cm: i64) -> Self {
        Self::Unprocessable {
            code: "INSUFFICIENT_FABRIC_STOCK",
            message: format!(
                "كمية القماش ({fabric_name}) غير كافية: المتوفر {available_cm} سم والمطلوب {requested_cm} سم"
            ),
        }
    }

    /// Anti-Oracle error for cashbox non-negativity violation:
    /// Never exposes the exact cashbox balance or deficit amount!
    pub fn negative_cashbox() -> Self {
        Self::Unprocessable {
            code: "NEGATIVE_CASHBOX_VIOLATION",
            message: "رصيد الصندوق غير كافٍ لإتمام هذه العملية حالياً".to_string(),
        }
    }

    pub fn invalid_transition(msg: impl Into<String>) -> Self {
        Self::Unprocessable {
            code: "INVALID_STATE_TRANSITION",
            message: msg.into(),
        }
    }

    pub fn idempotency_in_progress() -> Self {
        Self::Conflict {
            code: "IDEMPOTENCY_IN_PROGRESS",
            message: "العملية قيد المعالجة حالياً، يرجى الانتظار ثانية واحدة".to_string(),
            retry_after_secs: Some(1),
        }
    }

    pub fn idempotency_conflict() -> Self {
        Self::Conflict {
            code: "IDEMPOTENCY_KEY_CONFLICT",
            message: "تم استخدام مفتاح عدم التكرار مسبقاً مع بيانات مختلفة".to_string(),
            retry_after_secs: None,
        }
    }

    /// Translates PostgreSQL trigger/constraint exceptions safely without leaking DB internals.
    pub fn from_db_err(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db_err) = &err {
            let msg = db_err.message();
            if msg.contains("NEGATIVE_CASHBOX_VIOLATION") {
                return Self::negative_cashbox();
            }
            if msg.contains("NEGATIVE_INVENTORY_VIOLATION") {
                return Self::Unprocessable {
                    code: "INSUFFICIENT_FABRIC_STOCK",
                    message: "كمية القماش المتوفرة غير كافية".to_string(),
                };
            }
            if msg.contains("IMMUTABLE_LEDGER_VIOLATION") {
                return Self::Conflict {
                    code: "IMMUTABLE_LEDGER_VIOLATION",
                    message: "السجل المالي غير قابل للتعديل أو الحذف؛ استخدم قيداً عكسياً".to_string(),
                    retry_after_secs: None,
                };
            }
            if msg.contains("TERMINAL_ORDER_STATE")
                || msg.contains("INVALID_ORDER_TRANSITION")
                || msg.contains("TERMINAL_READY_MADE_STATE")
            {
                return Self::Unprocessable {
                    code: "INVALID_STATE_TRANSITION",
                    message: "لا يمكن تغيير حالة هذا السجل بعد الحالة الحالية".to_string(),
                };
            }
            if msg.contains("UNBALANCED_JOURNAL_ENTRY") {
                tracing::error!(error = %msg, "Critical accounting invariant triggered: unbalanced journal entry");
                return Self::Internal("فشل التحقق من توازن القيد المحاسبي".to_string());
            }
            if db_err.code().as_deref() == Some("23505") {
                return Self::Conflict {
                    code: "UNIQUE_CONSTRAINT_VIOLATION",
                    message: "السجل موجود مسبقاً ولا يمكن تكراره".to_string(),
                    retry_after_secs: None,
                };
            }
        }
        Self::Database(err)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Validation(message) => (
                StatusCode::BAD_REQUEST,
                Json(ErrorBody {
                    code: "VALIDATION_ERROR",
                    message,
                }),
            )
                .into_response(),
            Self::Unauthorized { code, message } => {
                (StatusCode::UNAUTHORIZED, Json(ErrorBody { code, message })).into_response()
            }
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody {
                    code: "FORBIDDEN",
                    message: "ليست لديك الصلاحية لتنفيذ هذه العملية".to_string(),
                }),
            )
                .into_response(),
            Self::NotFound(message) => (
                StatusCode::NOT_FOUND,
                Json(ErrorBody {
                    code: "NOT_FOUND",
                    message,
                }),
            )
                .into_response(),
            Self::Conflict {
                code,
                message,
                retry_after_secs,
            } => {
                let mut resp = (StatusCode::CONFLICT, Json(ErrorBody { code, message })).into_response();
                if let Some(secs) = retry_after_secs
                    && let Ok(val) = secs.to_string().parse()
                {
                    resp.headers_mut().insert(axum::http::header::RETRY_AFTER, val);
                }
                resp
            }
            Self::Unprocessable { code, message } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ErrorBody { code, message }),
            )
                .into_response(),
            Self::Database(err) => {
                tracing::error!(error = %err, "Unhandled database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorBody {
                        code: "INTERNAL_ERROR",
                        message: "حدث خطأ داخلي في الخادم، يرجى المحاولة لاحقاً".to_string(),
                    }),
                )
                    .into_response()
            }
            Self::Internal(err) => {
                tracing::error!(error = %err, "Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorBody {
                        code: "INTERNAL_ERROR",
                        message: "حدث خطأ داخلي في الخادم، يرجى المحاولة لاحقاً".to_string(),
                    }),
                )
                    .into_response()
            }
        }
    }
}
