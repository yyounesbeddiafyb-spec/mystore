use secrecy::SecretString;
use std::fs;

/// Server runtime configuration loaded from environment variables or Docker Secrets (`*_FILE`).
#[derive(Clone)]
pub struct AppConfig {
    pub database_url: SecretString,
    pub bind_addr: String,
    pub jwt_private_key_pem: SecretString,
    pub jwt_public_key_pem: String,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_days: i64,
    pub max_db_connections: u32,
    pub argon2_concurrency_limit: usize,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let database_url = read_secret_env("DATABASE_URL")?;
        let jwt_private_key_pem = read_secret_env("JWT_PRIVATE_KEY_PEM")?;
        let jwt_public_key_pem = read_plain_env("JWT_PUBLIC_KEY_PEM")?;

        let bind_addr =
            std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
        let access_token_ttl_secs = std::env::var("ACCESS_TOKEN_TTL_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(900); // 15 minutes
        let refresh_token_ttl_days = std::env::var("REFRESH_TOKEN_TTL_DAYS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30);
        let max_db_connections = std::env::var("MAX_DB_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20);
        let argon2_concurrency_limit = std::env::var("ARGON2_CONCURRENCY_LIMIT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8);

        Ok(Self {
            database_url,
            bind_addr,
            jwt_private_key_pem,
            jwt_public_key_pem,
            access_token_ttl_secs,
            refresh_token_ttl_days,
            max_db_connections,
            argon2_concurrency_limit,
        })
    }
}

pub fn read_plain_env(var: &str) -> Result<String, String> {
    let file_var = format!("{var}_FILE");
    if let Ok(path) = std::env::var(&file_var) {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            return fs::read_to_string(trimmed)
                .map(|s| s.trim().to_string())
                .map_err(|e| format!("Failed reading secret file {file_var} ({trimmed}): {e}"));
        }
    }
    std::env::var(var)
        .map(|s| s.trim().to_string())
        .map_err(|_| format!("Missing required environment variable {var} or {file_var}"))
}

pub fn read_secret_env(var: &str) -> Result<SecretString, String> {
    read_plain_env(var).map(SecretString::from)
}
