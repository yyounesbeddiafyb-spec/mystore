use std::sync::Arc;

use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version,
    password_hash::SaltString,
};
use rand::rngs::OsRng;
use tokio::sync::Semaphore;

use crate::error::AppError;

/// Hardened Argon2id password service:
/// - Runs CPU-intensive hashing/verification on `tokio::task::spawn_blocking`.
/// - Gated by a concurrency `Semaphore` to prevent CPU exhaustion DoS.
/// - Includes a valid dummy hash for constant-time login rejection against username enumeration.
pub struct PasswordService {
    semaphore: Arc<Semaphore>,
    dummy_hash: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

impl PasswordService {
    /// OWASP recommended balanced Argon2id parameters (`m=19456 KiB, t=2, p=1`).
    pub fn new_production(concurrency_limit: usize) -> Result<Self, AppError> {
        Self::with_params(concurrency_limit.max(1), 19_456, 2, 1)
    }

    /// Lightweight Argon2id parameters for fast integration tests (still real Argon2id).
    pub fn new_for_tests() -> Result<Self, AppError> {
        Self::with_params(8, 4_096, 1, 1)
    }

    fn with_params(
        concurrency_limit: usize,
        memory_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> Result<Self, AppError> {
        let params = Params::new(memory_kib, iterations, parallelism, None)
            .map_err(|e| AppError::Internal(format!("Invalid Argon2id params: {e}")))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let salt = SaltString::generate(&mut OsRng);
        let dummy_hash = argon2
            .hash_password(b"mystore_dummy_password_for_timing_equalization", &salt)
            .map_err(|e| AppError::Internal(format!("Failed to build dummy hash: {e}")))?
            .to_string();

        Ok(Self {
            semaphore: Arc::new(Semaphore::new(concurrency_limit)),
            dummy_hash,
            memory_kib,
            iterations,
            parallelism,
        })
    }

    pub async fn hash_password(&self, plain: String) -> Result<String, AppError> {
        if plain.chars().count() < 8 {
            return Err(AppError::validation(
                "كلمة المرور يجب أن تحتوي على 8 أحرف على الأقل",
            ));
        }

        let _permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("Semaphore closed".to_string()))?;

        let (m, t, p) = (self.memory_kib, self.iterations, self.parallelism);
        tokio::task::spawn_blocking(move || {
            let params = Params::new(m, t, p, None)
                .map_err(|e| AppError::Internal(format!("Argon2 params error: {e}")))?;
            let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
            let salt = SaltString::generate(&mut OsRng);
            argon2
                .hash_password(plain.as_bytes(), &salt)
                .map(|h| h.to_string())
                .map_err(|e| AppError::Internal(format!("Password hash error: {e}")))
        })
        .await
        .map_err(|e| AppError::Internal(format!("Hashing join error: {e}")))?
    }

    pub async fn verify_password(&self, plain: String, stored_hash: String) -> Result<bool, AppError> {
        let _permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("Semaphore closed".to_string()))?;

        tokio::task::spawn_blocking(move || {
            let parsed = PasswordHash::new(&stored_hash)
                .map_err(|e| AppError::Internal(format!("Corrupted password hash: {e}")))?;
            Ok(Argon2::default()
                .verify_password(plain.as_bytes(), &parsed)
                .is_ok())
        })
        .await
        .map_err(|e| AppError::Internal(format!("Verify join error: {e}")))?
    }

    /// Runs a real Argon2id verification against the dummy hash when a username is not found.
    pub async fn run_dummy_verify(&self, plain: String) {
        let _ = self.verify_password(plain, self.dummy_hash.clone()).await;
    }
}
