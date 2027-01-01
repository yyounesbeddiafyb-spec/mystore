use std::collections::{BTreeMap, HashMap};

use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::domain::{
    measurements::PositiveCm,
    money::NonNegativeDzd,
    pricing::{calc_fabric_amount_dzd, calc_mwac_deduction_dzd, calc_mwac_unit_price_per_meter_dzd},
    roles::FabricMovementType,
};
use crate::error::AppError;

/// Advisory lock key for Cashbox (Account 1010) serialization.
/// MUST ALWAYS be acquired as the LAST lock in the Global Lock Hierarchy:
/// idempotency_keys -> orders -> ready_made_abayas -> fabrics -> customer_debts -> tailors -> advisory(1010)
pub const CASHBOX_ADVISORY_LOCK_KEY: i64 = 1010;

/// Advisory lock key for atomic First Admin Bootstrap.
pub const BOOTSTRAP_ADVISORY_LOCK_KEY: i64 = 7_742_001;

/// Acquires the deadlock-free transaction-scoped advisory lock for Cashbox (1010).
pub async fn lock_cashbox_advisory(tx: &mut Transaction<'_, Postgres>) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(CASHBOX_ADVISORY_LOCK_KEY)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    Ok(())
}

/// Locks the requested tailor row(s) in deterministic ascending UUID order to prevent concurrent over-payouts.
pub async fn lock_tailors_asc(
    tx: &mut Transaction<'_, Postgres>,
    tailor_ids: &[Uuid],
) -> Result<(), AppError> {
    if tailor_ids.is_empty() {
        return Ok(());
    }
    let mut sorted: Vec<Uuid> = tailor_ids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    let locked_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT id FROM tailors WHERE id = ANY($1) ORDER BY id ASC FOR UPDATE) t",
    )
    .bind(&sorted)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if locked_count as usize != sorted.len() {
        return Err(AppError::NotFound("حساب الخياط غير موجود".to_string()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DeductedFabricLine {
    pub fabric_id: Uuid,
    pub fabric_name: String,
    pub length_cm: PositiveCm,
    pub purchase_price_per_meter_dzd: NonNegativeDzd,
    pub sale_price_per_meter_dzd: NonNegativeDzd,
    pub fabric_sale_total_dzd: NonNegativeDzd,
    pub fabric_cogs_dzd: NonNegativeDzd,
    pub balance_after_cm: i64,
    pub value_after_dzd: i64,
}

#[derive(Debug, FromRow)]
struct LockedFabricRow {
    id: Uuid,
    name: String,
    purchase_price_per_meter_dzd: i64,
    sale_price_per_meter_dzd: i64,
    available_cm: i64,
    inventory_value_dzd: i64,
    is_active: bool,
}

struct RunningFabricState {
    name: String,
    rem_cm: i64,
    rem_value_dzd: i64,
    purchase_price_per_meter_dzd: NonNegativeDzd,
    sale_price_per_meter_dzd: NonNegativeDzd,
}

/// Locks all referenced fabrics in strict ascending UUID order (`ORDER BY id ASC FOR UPDATE`),
/// verifies cumulative stock, performs sequential Zero-Drift MWAC deductions per item,
/// and updates `fabrics.available_cm` and `fabrics.inventory_value_dzd` atomically.
pub async fn lock_and_deduct_fabrics_mwac(
    tx: &mut Transaction<'_, Postgres>,
    item_demands: &[(Uuid, PositiveCm)],
) -> Result<Vec<DeductedFabricLine>, AppError> {
    if item_demands.is_empty() {
        return Ok(Vec::new());
    }

    // Aggregate total demand per fabric and sort UUIDs deterministically via BTreeMap
    let mut aggregated: BTreeMap<Uuid, i64> = BTreeMap::new();
    for (fabric_id, cm) in item_demands {
        let entry = aggregated.entry(*fabric_id).or_insert(0);
        *entry = entry
            .checked_add(cm.as_i64())
            .ok_or_else(|| AppError::validation("إجمالي طول القماش يتجاوز الحد المسموح"))?;
    }

    let sorted_ids: Vec<Uuid> = aggregated.keys().copied().collect();

    let rows: Vec<LockedFabricRow> = sqlx::query_as(
        r#"
        SELECT id, name, purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, is_active
        FROM fabrics
        WHERE id = ANY($1)
        ORDER BY id ASC
        FOR UPDATE
        "#,
    )
    .bind(&sorted_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if rows.len() != sorted_ids.len() {
        return Err(AppError::NotFound("أحد أنواع القماش المطلوبة غير موجود".to_string()));
    }

    let mut states: HashMap<Uuid, RunningFabricState> = HashMap::with_capacity(rows.len());
    for row in rows {
        if !row.is_active {
            return Err(AppError::validation(format!(
                "القماش ({}) معطّل حالياً ولا يمكن استخدامه",
                row.name
            )));
        }
        let total_needed = aggregated[&row.id];
        if row.available_cm < total_needed {
            return Err(AppError::insufficient_stock(
                &row.name,
                row.available_cm,
                total_needed,
            ));
        }
        states.insert(
            row.id,
            RunningFabricState {
                name: row.name,
                rem_cm: row.available_cm,
                rem_value_dzd: row.inventory_value_dzd,
                purchase_price_per_meter_dzd: NonNegativeDzd::new(row.purchase_price_per_meter_dzd)
                    .map_err(AppError::validation)?,
                sale_price_per_meter_dzd: NonNegativeDzd::new(row.sale_price_per_meter_dzd)
                    .map_err(AppError::validation)?,
            },
        );
    }

    // Sequential Zero-Drift MWAC deduction item-by-item in original order
    let mut snapshots = Vec::with_capacity(item_demands.len());
    for (fabric_id, cm) in item_demands {
        let state = states
            .get_mut(fabric_id)
            .ok_or_else(|| AppError::Internal("حالة قماش مفقودة بعد القفل".to_string()))?;

        let cogs = calc_mwac_deduction_dzd(cm.as_i64(), state.rem_cm, state.rem_value_dzd)
            .map_err(AppError::validation)?;
        let sale_total = calc_fabric_amount_dzd(*cm, state.sale_price_per_meter_dzd)
            .map_err(AppError::validation)?;

        state.rem_cm -= cm.as_i64();
        state.rem_value_dzd -= cogs.as_i64();

        snapshots.push(DeductedFabricLine {
            fabric_id: *fabric_id,
            fabric_name: state.name.clone(),
            length_cm: *cm,
            purchase_price_per_meter_dzd: state.purchase_price_per_meter_dzd,
            sale_price_per_meter_dzd: state.sale_price_per_meter_dzd,
            fabric_sale_total_dzd: sale_total,
            fabric_cogs_dzd: cogs,
            balance_after_cm: state.rem_cm,
            value_after_dzd: state.rem_value_dzd,
        });
    }

    // Persist updated balances in deterministic sorted UUID order
    for fabric_id in &sorted_ids {
        let state = &states[fabric_id];
        sqlx::query(
            r#"
            UPDATE fabrics
            SET available_cm = $2,
                inventory_value_dzd = $3
            WHERE id = $1
            "#,
        )
        .bind(fabric_id)
        .bind(state.rem_cm)
        .bind(state.rem_value_dzd)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    Ok(snapshots)
}

/// Restocks or returns fabric to inventory (positive cm and positive cost_dzd),
/// updating `available_cm`, `inventory_value_dzd`, and weighted-average `purchase_price_per_meter_dzd`.
pub async fn lock_and_add_fabric_mwac(
    tx: &mut Transaction<'_, Postgres>,
    fabric_id: Uuid,
    added_cm: i64,
    added_cost_dzd: i64,
) -> Result<(i64, i64, i64, i64), AppError> {
    if added_cm <= 0 || added_cost_dzd < 0 {
        return Err(AppError::validation("معطيات إضافة القماش غير صالحة"));
    }

    let row: LockedFabricRow = sqlx::query_as(
        r#"
        SELECT id, name, purchase_price_per_meter_dzd, sale_price_per_meter_dzd,
               available_cm, inventory_value_dzd, is_active
        FROM fabrics
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(fabric_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("نوع القماش غير موجود".to_string()))?;

    let new_cm = row
        .available_cm
        .checked_add(added_cm)
        .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى لمخزون القماش"))?;
    let new_val = row
        .inventory_value_dzd
        .checked_add(added_cost_dzd)
        .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى لقيمة مخزون القماش"))?;
    let new_avg_unit = calc_mwac_unit_price_per_meter_dzd(new_cm, new_val)
        .map_err(AppError::validation)?
        .as_i64();

    sqlx::query(
        r#"
        UPDATE fabrics
        SET available_cm = $2,
            inventory_value_dzd = $3,
            purchase_price_per_meter_dzd = $4
        WHERE id = $1
        "#,
    )
    .bind(fabric_id)
    .bind(new_cm)
    .bind(new_val)
    .bind(new_avg_unit)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok((new_cm, new_val, row.purchase_price_per_meter_dzd, new_avg_unit))
}

/// Inserts immutable `fabric_movements` records matching deducted lines.
pub async fn record_deducted_fabric_movements(
    tx: &mut Transaction<'_, Postgres>,
    lines: &[DeductedFabricLine],
    movement_type: FabricMovementType,
    reference_type: &str,
    reference_id: Option<Uuid>,
    journal_entry_id: Uuid,
    actor_user_id: Uuid,
) -> Result<(), AppError> {
    for line in lines {
        sqlx::query(
            r#"
            INSERT INTO fabric_movements (
                fabric_id, movement_type, delta_cm, balance_after_cm,
                cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                reference_type, reference_id, journal_entry_id, created_by_user_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(line.fabric_id)
        .bind(movement_type)
        .bind(-line.length_cm.as_i64())
        .bind(line.balance_after_cm)
        .bind(-line.fabric_cogs_dzd.as_i64())
        .bind(line.value_after_dzd)
        .bind(line.purchase_price_per_meter_dzd.as_i64())
        .bind(reference_type)
        .bind(reference_id)
        .bind(journal_entry_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct IntegrityCheckResult {
    pub check_name: String,
    pub discrepancy_dzd: i64,
}

/// Runs all 7 cross-ledger self-audit checks from `v_accounting_integrity_checks`.
pub async fn fetch_accounting_integrity_checks(
    executor: impl sqlx::Executor<'_, Database = Postgres>,
) -> Result<Vec<IntegrityCheckResult>, AppError> {
    sqlx::query_as(
        "SELECT check_name, discrepancy_dzd FROM v_accounting_integrity_checks ORDER BY check_name ASC",
    )
    .fetch_all(executor)
    .await
    .map_err(AppError::from_db_err)
}
