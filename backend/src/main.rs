use std::sync::Arc;

use clap::{Parser, Subcommand};
use mystore_server::{
    api::router::build_router,
    auth::{
        bootstrap::{bootstrap_first_admin, reset_admin_password_cli},
        jwt::JwtService,
        password::PasswordService,
    },
    config::{AppConfig, read_secret_env},
    db::{locking::fetch_accounting_integrity_checks, pool},
    state::AppState,
};
use secrecy::ExposeSecret;
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Debug, Parser)]
#[command(name = "mystore-server", version, about = "MyStore Financial Backend CLI")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the production HTTP API server
    Serve,
    /// Apply pending PostgreSQL migrations safely
    Migrate,
    /// Atomically create the very first Admin account (fails if already completed)
    BootstrapAdmin {
        #[arg(long)]
        username: String,
        #[arg(long)]
        full_name: String,
    },
    /// Emergency CLI password reset for an Admin account (revokes all sessions immediately)
    ResetAdminPassword {
        #[arg(long)]
        username: String,
    },
    /// Run all 7 cross-ledger accounting integrity checks (exits non-zero on any discrepancy)
    VerifyLedger,
    /// Lightweight health probe for distroless Docker HEALTHCHECK (no curl required)
    Healthcheck {
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: String,
    },
    /// Generate a fresh Ed25519 PKCS#8 PEM keypair for JWT signing (stdout)
    GenerateJwtKeys,
    /// Write a fresh Ed25519 PKCS#8 PEM keypair directly to `<dir>/jwt_private.pem` & `jwt_public.pem`
    WriteJwtKeys {
        #[arg(long, default_value = "./keys")]
        dir: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    let cli = Cli::parse();

    match cli.command {
        Command::GenerateJwtKeys => {
            let (priv_pem, pub_pem) = JwtService::generate_keypair_pem()?;
            println!("=== PRIVATE KEY (Store ONLY in Docker Secret / 0400 file) ===\n{priv_pem}");
            println!("=== PUBLIC KEY ===\n{pub_pem}");
        }
        Command::WriteJwtKeys { dir } => {
            let dir_path = std::path::Path::new(&dir);
            std::fs::create_dir_all(dir_path)?;
            let priv_path = dir_path.join("jwt_private.pem");
            let pub_path = dir_path.join("jwt_public.pem");
            if priv_path.exists() && pub_path.exists() {
                println!("JWT keys already exist in {} (skipped).", dir_path.display());
            } else {
                let (priv_pem, pub_pem) = JwtService::generate_keypair_pem()?;
                std::fs::write(&priv_path, priv_pem)?;
                std::fs::write(&pub_path, pub_pem)?;
                println!("Generated JWT keys in {}", dir_path.display());
            }
        }
        Command::Healthcheck { addr } => {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut stream = tokio::net::TcpStream::connect(&addr).await?;
            stream
                .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .await?;
            let mut buf = String::new();
            stream.read_to_string(&mut buf).await?;
            if !buf.starts_with("HTTP/1.1 200") {
                eprintln!("Healthcheck failed: {buf}");
                std::process::exit(1);
            }
        }
        Command::Migrate => {
            let db_url = read_secret_env("DATABASE_URL")?;
            let db = pool::create_pool(db_url.expose_secret(), 5).await?;
            pool::run_migrations(&db).await?;
            tracing::info!("Database migrations applied successfully.");
        }
        Command::VerifyLedger => {
            let db_url = read_secret_env("DATABASE_URL")?;
            let db = pool::create_pool(db_url.expose_secret(), 5).await?;
            let checks = fetch_accounting_integrity_checks(&db).await?;
            let mut failed = false;
            for check in &checks {
                if check.discrepancy_dzd != 0 {
                    tracing::error!(
                        check_name = %check.check_name,
                        discrepancy_dzd = check.discrepancy_dzd,
                        "Accounting integrity check FAILED"
                    );
                    failed = true;
                } else {
                    tracing::info!(check_name = %check.check_name, discrepancy_dzd = 0, "OK");
                }
            }
            if failed {
                std::process::exit(1);
            }
        }
        Command::BootstrapAdmin {
            username,
            full_name,
        } => {
            let db_url = read_secret_env("DATABASE_URL")?;
            let db = pool::create_pool(db_url.expose_secret(), 5).await?;
            let pwd = rpassword::prompt_password("Enter initial Admin password (min 8 chars): ")?;
            let confirm = rpassword::prompt_password("Confirm Admin password: ")?;
            if pwd != confirm {
                eprintln!("Passwords do not match.");
                std::process::exit(1);
            }
            let password_svc = PasswordService::new_production(2)?;
            let admin_id =
                bootstrap_first_admin(&db, &password_svc, &username, &full_name, pwd).await?;
            tracing::info!(%admin_id, %username, "First Admin bootstrapped successfully.");
        }
        Command::ResetAdminPassword { username } => {
            let db_url = read_secret_env("DATABASE_URL")?;
            let db = pool::create_pool(db_url.expose_secret(), 5).await?;
            let pwd = rpassword::prompt_password("Enter NEW Admin password (min 8 chars): ")?;
            let confirm = rpassword::prompt_password("Confirm NEW Admin password: ")?;
            if pwd != confirm {
                eprintln!("Passwords do not match.");
                std::process::exit(1);
            }
            let password_svc = PasswordService::new_production(2)?;
            let admin_id = reset_admin_password_cli(&db, &password_svc, &username, pwd).await?;
            tracing::info!(%admin_id, %username, "Admin password reset and all sessions revoked.");
        }
        Command::Serve => {
            let cfg = AppConfig::from_env()?;
            let db = pool::create_pool(cfg.database_url.expose_secret(), cfg.max_db_connections)
                .await?;
            if cfg.auto_migrate {
                pool::run_migrations(&db).await?;
                tracing::info!("AUTO_MIGRATE enabled: database migrations applied.");
            }
            let jwt = Arc::new(JwtService::from_pem(
                &cfg.jwt_private_key_pem,
                &cfg.jwt_public_key_pem,
                cfg.access_token_ttl_secs,
            )?);
            let password = Arc::new(PasswordService::new_production(
                cfg.argon2_concurrency_limit,
            )?);
            if let (Some(username), Some(pwd)) = (
                cfg.bootstrap_admin_username.as_deref(),
                cfg.bootstrap_admin_password.as_ref(),
            ) {
                let full_name = cfg
                    .bootstrap_admin_full_name
                    .as_deref()
                    .unwrap_or("مدير الفاخر");
                match bootstrap_first_admin(
                    &db,
                    &password,
                    username,
                    full_name,
                    pwd.expose_secret().to_string(),
                )
                .await
                {
                    Ok(admin_id) => {
                        tracing::info!(%admin_id, %username, "First Admin bootstrapped automatically on startup.");
                    }
                    Err(mystore_server::error::AppError::Conflict {
                        code: "BOOTSTRAP_ALREADY_COMPLETED",
                        ..
                    }) => {
                        tracing::info!("First Admin already bootstrapped; skipping startup bootstrap.");
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            let state = AppState {
                db,
                jwt,
                password,
                refresh_token_ttl_days: cfg.refresh_token_ttl_days,
            };
            let app = build_router(state);
            let listener = TcpListener::bind(&cfg.bind_addr).await?;
            tracing::info!(bind_addr = %cfg.bind_addr, "mystore-server listening");
            axum::serve(listener, app).await?;
        }
    }

    Ok(())
}
