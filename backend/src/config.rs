use crate::auth::jwt::JwtService;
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
    pub auto_migrate: bool,
    pub bootstrap_admin_username: Option<String>,
    pub bootstrap_admin_full_name: Option<String>,
    pub bootstrap_admin_password: Option<SecretString>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let database_url = read_secret_env("DATABASE_URL")?;
        let (jwt_private_key_pem, jwt_public_key_pem) =
            match (read_secret_env("JWT_PRIVATE_KEY_PEM"), read_plain_env("JWT_PUBLIC_KEY_PEM")) {
                (Ok(priv_pem), Ok(pub_pem)) => (priv_pem, pub_pem),
                _ => {
                    let seed = read_secret_env("JWT_SEED_SECRET").map_err(|_| {
                        "Missing JWT keys: set JWT_PRIVATE_KEY_PEM + JWT_PUBLIC_KEY_PEM (or JWT_SEED_SECRET)".to_string()
                    })?;
                    let (priv_pem, pub_pem) = JwtService::keypair_pem_from_seed(&seed)
                        .map_err(|e| format!("Invalid JWT_SEED_SECRET: {e}"))?;
                    (SecretString::from(priv_pem), pub_pem)
                }
            };

        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| {
            let port = std::env::var("PORT").unwrap_or_else(|_| "8080".to_string());
            format!("0.0.0.0:{port}")
        });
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
        let auto_migrate = std::env::var("AUTO_MIGRATE")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
            .unwrap_or(false);
        let bootstrap_admin_username = std::env::var("BOOTSTRAP_ADMIN_USERNAME")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let bootstrap_admin_full_name = std::env::var("BOOTSTRAP_ADMIN_FULL_NAME")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let bootstrap_admin_password = read_secret_env("BOOTSTRAP_ADMIN_PASSWORD")
            .ok()
            .filter(|s| !secrecy::ExposeSecret::expose_secret(s).is_empty());

        Ok(Self {
            database_url,
            bind_addr,
            jwt_private_key_pem,
            jwt_public_key_pem,
            access_token_ttl_secs,
            refresh_token_ttl_days,
            max_db_connections,
            argon2_concurrency_limit,
            auto_migrate,
            bootstrap_admin_username,
            bootstrap_admin_full_name,
            bootstrap_admin_password,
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
