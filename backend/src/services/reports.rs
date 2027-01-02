use chrono::{Datelike, Days, NaiveDate};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::api::dto::phase3::{
    AdminDashboardReportDto, DailyTrendPointDto, DashboardReportQuery, IntegrityCheckDto,
    WorkerConcessionSummaryDto,
};
use crate::db::locking::fetch_accounting_integrity_checks;
use crate::domain::time::{algiers_date_range_to_utc_bounds, today_algiers};
use crate::error::AppError;

fn resolve_report_dates(q: &DashboardReportQuery) -> Result<(NaiveDate, NaiveDate), AppError> {
    let today = today_algiers();
    match q.period.as_deref().unwrap_or("monthly") {
        "daily" => Ok((today, today)),
        "weekly" => {
            let start = today.checked_sub_days(Days::new(6)).unwrap_or(today);
            Ok((start, today))
        }
        "monthly" => {
            let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
            Ok((start, today))
        }
        "yearly" => {
            let start = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today);
            Ok((start, today))
        }
        "custom" => {
            let from = q
                .from
                .ok_or_else(|| AppError::validation("تاريخ البداية (from) مطلوب للفترة المخصصة"))?;
            let to = q
                .to
                .ok_or_else(|| AppError::validation("تاريخ النهاية (to) مطلوب للفترة المخصصة"))?;
            if to < from {
                return Err(AppError::validation(
                    "تاريخ النهاية لا يمكن أن يكون قبل تاريخ البداية",
                ));
            }
            Ok((from, to))
        }
        other => Err(AppError::validation(format!(
            "نوع الفترة غير مدعوم: {other} (المسموح: daily, weekly, monthly, yearly, custom)"
        ))),
    }
}

#[derive(Debug, FromRow)]
struct SnapshotSummaryRow {
    cashbox_balance_dzd: i64,
    customer_debts_receivable_dzd: i64,
    fabric_inventory_value_dzd: i64,
    ready_made_inventory_value_dzd: i64,
    wip_fabric_value_dzd: i64,
    wip_ready_made_fabric_value_dzd: i64,
    deferred_deposits_liability_dzd: i64,
    tailor_payable_liability_dzd: i64,
    balance_sheet_discrepancy_dzd: i64,
}

#[derive(Debug, FromRow)]
struct PeriodLedgerMetricsRow {
    period_cash_in_dzd: i64,
    period_cash_out_dzd: i64,
    period_gross_revenue_dzd: i64,
    period_concessions_dzd: i64,
    period_returns_dzd: i64,
    period_cogs_and_losses_dzd: i64,
    period_operating_expenses_dzd: i64,
    period_owner_draws_dzd: i64,
}

#[derive(Debug, FromRow)]
struct WorkerConcessionRow {
    user_id: Uuid,
    full_name: String,
    concession_count: i64,
    total_concession_dzd: i64,
}

#[derive(Debug, FromRow)]
struct DailyTrendRow {
    local_day: NaiveDate,
    cash_in_dzd: i64,
    cash_out_dzd: i64,
    net_profit_dzd: i64,
}

/// Computes the complete Admin Dashboard Analytics report using SARGable `[start_utc, end_utc)`
/// bounds in `Africa/Algiers` (`UTC+1`).
pub async fn build_admin_dashboard_report(
    pool: &PgPool,
    q: &DashboardReportQuery,
) -> Result<AdminDashboardReportDto, AppError> {
    let (from_date, to_date) = resolve_report_dates(q)?;
    let (start_utc, end_utc_excl) = algiers_date_range_to_utc_bounds(from_date, to_date)?;

    // 1. Live Point-in-Time Snapshot from v_financial_dashboard_summary
    let snap: SnapshotSummaryRow = sqlx::query_as(
        r#"
        SELECT cashbox_balance_dzd, customer_debts_receivable_dzd,
               fabric_inventory_value_dzd, ready_made_inventory_value_dzd,
               wip_fabric_value_dzd, wip_ready_made_fabric_value_dzd,
               deferred_deposits_liability_dzd,
               tailor_payable_liability_dzd, balance_sheet_discrepancy_dzd
        FROM v_financial_dashboard_summary
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let fabric_remaining_cm: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(available_cm), 0)::BIGINT FROM fabrics")
            .fetch_one(pool)
            .await
            .map_err(AppError::from_db_err)?;

    let ready_made_in_stock_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM ready_made_abayas WHERE status = 'IN_STOCK'",
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    // 2. Period Ledger Metrics (SARGable on idx_journal_entries_date)
    let period: PeriodLedgerMetricsRow = sqlx::query_as(
        r#"
        SELECT
            COALESCE(SUM(jl.debit_dzd) FILTER (WHERE jl.account_code = 1010), 0)::BIGINT AS period_cash_in_dzd,
            COALESCE(SUM(jl.credit_dzd) FILTER (WHERE jl.account_code = 1010), 0)::BIGINT AS period_cash_out_dzd,
            COALESCE(SUM(jl.credit_dzd - jl.debit_dzd) FILTER (WHERE a.account_type = 'REVENUE'), 0)::BIGINT AS period_gross_revenue_dzd,
            COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE jl.account_code = 4090), 0)::BIGINT AS period_concessions_dzd,
            COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE jl.account_code = 4095), 0)::BIGINT AS period_returns_dzd,
            COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE jl.account_code BETWEEN 5010 AND 5060), 0)::BIGINT AS period_cogs_and_losses_dzd,
            COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE jl.account_code IN (5100, 5110, 5200)), 0)::BIGINT AS period_operating_expenses_dzd,
            COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE jl.account_code = 3100), 0)::BIGINT AS period_owner_draws_dzd
        FROM journal_lines jl
        JOIN journal_entries je ON je.id = jl.journal_entry_id
        JOIN accounts a ON a.code = jl.account_code
        WHERE je.entry_date >= $1 AND je.entry_date < $2
        "#,
    )
    .bind(start_utc)
    .bind(end_utc_excl)
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let period_fabric_consumed_cm: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(ABS(delta_cm)), 0)::BIGINT
        FROM fabric_movements
        WHERE movement_type IN ('FABRIC_SALE', 'ORDER_ALLOCATION', 'READY_MADE_PRODUCTION')
          AND created_at >= $1 AND created_at < $2
        "#,
    )
    .bind(start_utc)
    .bind(end_utc_excl)
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    // 3. Concessions Breakdown by Worker (combines Order delivery concessions + Direct fabric sale discounts)
    let worker_concessions: Vec<WorkerConcessionRow> = sqlx::query_as(
        r#"
        WITH all_concessions AS (
            SELECT delivered_by_user_id AS uid, concession_dzd AS amt
            FROM order_delivery_events
            WHERE concession_dzd > 0
              AND created_at >= $1 AND created_at < $2
            UNION ALL
            SELECT discount_by_user_id AS uid, discount_dzd AS amt
            FROM fabric_sales
            WHERE discount_dzd > 0
              AND created_at >= $1 AND created_at < $2
        )
        SELECT u.id AS user_id, u.full_name,
               COUNT(*)::BIGINT AS concession_count,
               COALESCE(SUM(c.amt), 0)::BIGINT AS total_concession_dzd
        FROM all_concessions c
        JOIN users u ON u.id = c.uid
        GROUP BY u.id, u.full_name
        ORDER BY total_concession_dzd DESC
        "#,
    )
    .bind(start_utc)
    .bind(end_utc_excl)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    // 4. Daily Trend in Africa/Algiers for Admin Glassmorphism Charts
    let trend_rows: Vec<DailyTrendRow> = sqlx::query_as(
        r#"
        SELECT
            (je.entry_date AT TIME ZONE 'Africa/Algiers')::DATE AS local_day,
            COALESCE(SUM(jl.debit_dzd) FILTER (WHERE jl.account_code = 1010), 0)::BIGINT AS cash_in_dzd,
            COALESCE(SUM(jl.credit_dzd) FILTER (WHERE jl.account_code = 1010), 0)::BIGINT AS cash_out_dzd,
            (
                COALESCE(SUM(jl.credit_dzd - jl.debit_dzd) FILTER (WHERE a.account_type = 'REVENUE'), 0)
                - COALESCE(SUM(jl.debit_dzd - jl.credit_dzd) FILTER (WHERE a.account_type IN ('CONTRA_REVENUE', 'EXPENSE')), 0)
            )::BIGINT AS net_profit_dzd
        FROM journal_lines jl
        JOIN journal_entries je ON je.id = jl.journal_entry_id
        JOIN accounts a ON a.code = jl.account_code
        WHERE je.entry_date >= $1 AND je.entry_date < $2
        GROUP BY local_day
        ORDER BY local_day ASC
        "#,
    )
    .bind(start_utc)
    .bind(end_utc_excl)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let period_net_revenue =
        period.period_gross_revenue_dzd - period.period_concessions_dzd - period.period_returns_dzd;
    let period_true_net_profit = period_net_revenue
        - period.period_cogs_and_losses_dzd
        - period.period_operating_expenses_dzd;

    Ok(AdminDashboardReportDto {
        from_date,
        to_date,
        cashbox_balance_dzd: snap.cashbox_balance_dzd,
        fabric_inventory_value_dzd: snap.fabric_inventory_value_dzd,
        fabric_remaining_cm,
        ready_made_in_stock_count,
        ready_made_inventory_value_dzd: snap.ready_made_inventory_value_dzd,
        wip_fabric_value_dzd: snap.wip_fabric_value_dzd,
        wip_ready_made_fabric_value_dzd: snap.wip_ready_made_fabric_value_dzd,
        open_deposits_liability_dzd: snap.deferred_deposits_liability_dzd,
        open_customer_debts_dzd: snap.customer_debts_receivable_dzd,
        tailor_payable_liability_dzd: snap.tailor_payable_liability_dzd,
        balance_sheet_discrepancy_dzd: snap.balance_sheet_discrepancy_dzd,
        period_cash_in_dzd: period.period_cash_in_dzd,
        period_cash_out_dzd: period.period_cash_out_dzd,
        period_fabric_consumed_cm,
        period_gross_revenue_dzd: period.period_gross_revenue_dzd,
        period_concessions_dzd: period.period_concessions_dzd,
        period_returns_dzd: period.period_returns_dzd,
        period_net_revenue_dzd: period_net_revenue,
        period_cogs_and_losses_dzd: period.period_cogs_and_losses_dzd,
        period_operating_expenses_dzd: period.period_operating_expenses_dzd,
        period_true_net_profit_dzd: period_true_net_profit,
        period_owner_draws_dzd: period.period_owner_draws_dzd,
        concessions_by_worker: worker_concessions
            .into_iter()
            .map(|r| WorkerConcessionSummaryDto {
                user_id: r.user_id,
                full_name: r.full_name,
                concession_count: r.concession_count,
                total_concession_dzd: r.total_concession_dzd,
            })
            .collect(),
        daily_trend: trend_rows
            .into_iter()
            .map(|r| DailyTrendPointDto {
                date: r.local_day,
                cash_in_dzd: r.cash_in_dzd,
                cash_out_dzd: r.cash_out_dzd,
                net_profit_dzd: r.net_profit_dzd,
            })
            .collect(),
    })
}

pub async fn get_integrity_report(pool: &PgPool) -> Result<Vec<IntegrityCheckDto>, AppError> {
    let checks = fetch_accounting_integrity_checks(pool).await?;
    Ok(checks
        .into_iter()
        .map(|c| IntegrityCheckDto {
            ok: c.discrepancy_dzd == 0,
            check_name: c.check_name,
            discrepancy_dzd: c.discrepancy_dzd,
        })
        .collect())
}
