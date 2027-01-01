use clap::{Parser, Subcommand};
use mystore_server::db::{locking::fetch_accounting_integrity_checks, pool};
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Debug, Parser)]
#[command(name = "mystore-server", version, about = "MyStore Financial Backend CLI")]
struct Cli {
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Apply pending PostgreSQL migrations safely
    Migrate,
    /// Run all 7 cross-ledger accounting integrity checks (exits non-zero on any discrepancy)
    VerifyLedger,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    let cli = Cli::parse();
    let db = pool::create_pool(&cli.database_url, 5).await?;

    match cli.command {
        Command::Migrate => {
            pool::run_migrations(&db).await?;
            tracing::info!("Database migrations applied successfully.");
        }
        Command::VerifyLedger => {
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
    }

    Ok(())
}
