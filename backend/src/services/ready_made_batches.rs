use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::{AdminReadyMadeBatchDto, AdminReadyMadeBatchFabricDto, AdminReadyMadeDto},
    common::{
        AddBatchFabricRequest, BatchFabricInput, CloseBatchAbayaGroupInput,
        CloseReadyMadeBatchRequest, OpenReadyMadeBatchRequest, ReceiveReadyMadeBatchRequest,
    },
};
use crate::db::{
    audit::record_audit_log,
    locking::{
        lock_and_add_fabric_mwac, lock_and_deduct_fabrics_mwac, record_deducted_fabric_movements,
    },
};
use crate::domain::{
    measurements::PositiveCm,
    roles::{
        FabricMovementType, JournalEventType, ReadyMadeBatchStatus, TailorLedgerType,
    },
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::{get_default_tailor_id, ready_made::ReadyMadeRow};

#[derive(Debug, FromRow)]
struct BatchRow {
    id: Uuid,
    batch_number: i64,
    title: String,
    status: ReadyMadeBatchStatus,
    notes: Option<String>,
    opened_at: DateTime<Utc>,
    closed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct BatchFabricRow {
    id: Uuid,
    fabric_id: Uuid,
    fabric_name_snapshot: String,
    initial_cm: i64,
    remaining_cm: i64,
    returned_cm: i64,
    initial_cost_dzd: i64,
    remaining_cost_dzd: i64,
    returned_cost_dzd: i64,
    purchase_price_snapshot_dzd: i64,
}

/// Exact integer proportional distribution (Largest-Remainder / Hamilton Method) using `i128`.
/// Guarantees `result.len() == weights.len()`, every share `>= 0`, and `result.iter().sum() == total`.
pub fn distribute_weighted_total(total: i64, weights: &[i64]) -> Vec<i64> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    if total == 0 {
        return vec![0; n];
    }

    let safe_weights: Vec<i128> = weights.iter().map(|&w| i128::from(w.max(1))).collect();
    let weight_sum: i128 = safe_weights.iter().sum();
    let total_128 = i128::from(total);

    let mut shares = Vec::with_capacity(n);
    let mut remainders = Vec::with_capacity(n);
    let mut used: i128 = 0;

    for (idx, &w) in safe_weights.iter().enumerate() {
        let num = total_128 * w;
        let q = num / weight_sum;
        let r = num % weight_sum;
        shares.push(q);
        remainders.push((idx, r));
        used += q;
    }

    let residual = (total_128 - used) as usize;
    remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for &(idx, _) in remainders.iter().take(residual) {
        shares[idx] += 1;
    }

    shares.into_iter().map(|s| s as i64).collect()
}

fn calc_proportional_cost_round_half_up(rem_cost: i64, part_cm: i64, rem_cm: i64) -> i64 {
    if part_cm <= 0 || rem_cost <= 0 || rem_cm <= 0 {
        return 0;
    }
    if part_cm >= rem_cm {
        return rem_cost;
    }
    let num = i128::from(rem_cost) * i128::from(part_cm) + (i128::from(rem_cm) / 2);
    let val = (num / i128::from(rem_cm)) as i64;
    val.clamp(0, rem_cost)
}

fn merge_fabric_inputs(inputs: &[BatchFabricInput]) -> Result<Vec<(Uuid, PositiveCm)>, AppError> {
    if inputs.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار نوع قماش واحد على الأقل للدفعة",
        ));
    }
    let mut totals: BTreeMap<Uuid, i32> = BTreeMap::new();
    for inp in inputs {
        let entry = totals.entry(inp.fabric_id).or_insert(0);
        *entry = entry
            .checked_add(inp.length_cm.as_i32())
            .ok_or_else(|| AppError::validation("مجموع أمتار القماش كبير جداً"))?;
    }
    let mut merged = Vec::with_capacity(totals.len());
    for (fid, cm) in totals {
        merged.push((fid, PositiveCm::new(cm).map_err(AppError::validation)?));
    }
    Ok(merged)
}

async fn hydrate_batch(
    batch: BatchRow,
    fabrics: Vec<BatchFabricRow>,
    abayas: Vec<ReadyMadeRow>,
    produced_by_batch_fabric: &HashMap<Uuid, i64>,
) -> AdminReadyMadeBatchDto {
    let total_initial_cm: i64 = fabrics.iter().map(|f| f.initial_cm).sum();
    let total_remaining_cm: i64 = fabrics.iter().map(|f| f.remaining_cm).sum();
    let total_returned_cm: i64 = fabrics.iter().map(|f| f.returned_cm).sum();
    let total_initial_cost_dzd: i64 = fabrics.iter().map(|f| f.initial_cost_dzd).sum();
    let total_remaining_cost_dzd: i64 = fabrics.iter().map(|f| f.remaining_cost_dzd).sum();
    let total_produced_count = abayas.len() as i64;
    let total_tailoring_cost_dzd: i64 = abayas.iter().map(|a| a.tailoring_cost_dzd).sum();

    let fabric_dtos = fabrics
        .into_iter()
        .map(|f| AdminReadyMadeBatchFabricDto {
            id: f.id,
            fabric_id: f.fabric_id,
            fabric_name: f.fabric_name_snapshot,
            initial_cm: f.initial_cm,
            remaining_cm: f.remaining_cm,
            returned_cm: f.returned_cm,
            consumed_cm: (f.initial_cm - f.returned_cm - f.remaining_cm).max(0),
            initial_cost_dzd: f.initial_cost_dzd,
            remaining_cost_dzd: f.remaining_cost_dzd,
            returned_cost_dzd: f.returned_cost_dzd,
            purchase_price_snapshot_dzd: f.purchase_price_snapshot_dzd,
            produced_count: produced_by_batch_fabric.get(&f.id).copied().unwrap_or(0),
        })
        .collect();

    AdminReadyMadeBatchDto {
        id: batch.id,
        batch_number: batch.batch_number,
        title: batch.title,
        status: batch.status,
        notes: batch.notes,
        opened_at: batch.opened_at,
        closed_at: batch.closed_at,
        total_initial_cm,
        total_remaining_cm,
        total_returned_cm,
        total_initial_cost_dzd,
        total_remaining_cost_dzd,
        total_produced_count,
        total_tailoring_cost_dzd,
        fabrics: fabric_dtos,
        abayas: abayas.into_iter().map(AdminReadyMadeDto::from).collect(),
    }
}

pub async fn fetch_ready_made_batch_tx(
    tx: &mut Transaction<'_, Postgres>,
    batch_id: Uuid,
) -> Result<AdminReadyMadeBatchDto, AppError> {
    let batch: BatchRow = sqlx::query_as(
        r#"
        SELECT id, batch_number, title, status, notes, opened_at, closed_at
        FROM ready_made_batches
        WHERE id = $1
        "#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("دفعة إنتاج الجاهز غير موجودة".to_string()))?;

    let fabrics: Vec<BatchFabricRow> = sqlx::query_as(
        r#"
        SELECT id, fabric_id, fabric_name_snapshot,
               initial_cm, remaining_cm, returned_cm,
               initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
               purchase_price_snapshot_dzd
        FROM ready_made_batch_fabrics
        WHERE batch_id = $1
        ORDER BY created_at ASC, id ASC
        "#,
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let abayas: Vec<ReadyMadeRow> = sqlx::query_as(
        r#"
        SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
               fabric_id, fabric_name_snapshot, fabric_length_cm,
               fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
               suggested_sale_price_dzd, created_at
        FROM ready_made_abayas
        WHERE batch_id = $1
        ORDER BY created_at DESC, id ASC
        "#,
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let counts: Vec<(Uuid, i64)> = sqlx::query_as(
        r#"
        SELECT batch_fabric_id, COUNT(*)::BIGINT
        FROM ready_made_abayas
        WHERE batch_id = $1 AND batch_fabric_id IS NOT NULL
        GROUP BY batch_fabric_id
        "#,
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;
    let counts_map: HashMap<Uuid, i64> = counts.into_iter().collect();

    Ok(hydrate_batch(batch, fabrics, abayas, &counts_map).await)
}

pub async fn list_ready_made_batches(
    pool: &PgPool,
    status: Option<ReadyMadeBatchStatus>,
) -> Result<Vec<AdminReadyMadeBatchDto>, AppError> {
    let batches: Vec<BatchRow> = sqlx::query_as(
        r#"
        SELECT id, batch_number, title, status, notes, opened_at, closed_at
        FROM ready_made_batches
        WHERE ($1::ready_made_batch_status IS NULL OR status = $1)
        ORDER BY (CASE WHEN status = 'OPEN' THEN 0 ELSE 1 END) ASC, opened_at DESC
        LIMIT 100
        "#,
    )
    .bind(status)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let mut out = Vec::with_capacity(batches.len());
    for batch in batches {
        let fabrics: Vec<BatchFabricRow> = sqlx::query_as(
            r#"
            SELECT id, fabric_id, fabric_name_snapshot,
                   initial_cm, remaining_cm, returned_cm,
                   initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
                   purchase_price_snapshot_dzd
            FROM ready_made_batch_fabrics
            WHERE batch_id = $1
            ORDER BY created_at ASC, id ASC
            "#,
        )
        .bind(batch.id)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;

        let abayas: Vec<ReadyMadeRow> = sqlx::query_as(
            r#"
            SELECT id, sku, title, model_style, size_label, color, status, is_opening_stock, batch_id,
                   fabric_id, fabric_name_snapshot, fabric_length_cm,
                   fabric_cost_dzd, fabric_cost_adjustment_dzd, tailoring_cost_dzd, atelier_retained_dzd, unit_cost_dzd,
                   suggested_sale_price_dzd, created_at
            FROM ready_made_abayas
            WHERE batch_id = $1
            ORDER BY created_at DESC, id ASC
            "#,
        )
        .bind(batch.id)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;

        let counts: Vec<(Uuid, i64)> = sqlx::query_as(
            r#"
            SELECT batch_fabric_id, COUNT(*)::BIGINT
            FROM ready_made_abayas
            WHERE batch_id = $1 AND batch_fabric_id IS NOT NULL
            GROUP BY batch_fabric_id
            "#,
        )
        .bind(batch.id)
        .fetch_all(pool)
        .await
        .map_err(AppError::from_db_err)?;
        let counts_map: HashMap<Uuid, i64> = counts.into_iter().collect();

        out.push(hydrate_batch(batch, fabrics, abayas, &counts_map).await);
    }

    Ok(out)
}

/// Stage 1: Opens a Ready-Made Production Batch by moving rolls/cuts from `1210 FABRIC_INVENTORY`
/// into `1232 WIP_READY_MADE_FABRIC` (zero abayas & zero tailor liability accrued yet!).
pub async fn open_ready_made_batch_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &OpenReadyMadeBatchRequest,
) -> Result<AdminReadyMadeBatchDto, AppError> {
    let clean_title = req.title.trim();
    if clean_title.chars().count() < 2 {
        return Err(AppError::validation("اسم الدفعة مطلوب (حرفان على الأقل)"));
    }

    let merged_demands = merge_fabric_inputs(&req.fabrics)?;
    let deducted = lock_and_deduct_fabrics_mwac(tx, &merged_demands).await?;
    let total_cost: i64 = deducted.iter().map(|d| d.fabric_cogs_dzd.as_i64()).sum();

    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let batch_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO ready_made_batches (title, status, notes, opened_by_user_id)
        VALUES ($1, 'OPEN', $2, $3)
        RETURNING id
        "#,
    )
    .bind(clean_title)
    .bind(clean_notes)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeBatchOpened,
        format!("فتح دفعة إنتاج جاهز: {clean_title}"),
        "READY_MADE_BATCH",
        Some(batch_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::WIP_READY_MADE_FABRIC, total_cost, None)
    .credit(coa::FABRIC_INVENTORY, total_cost, None)
    .post(tx)
    .await?;

    for d in &deducted {
        let cm = i64::from(d.length_cm.as_i32());
        let cost = d.fabric_cogs_dzd.as_i64();
        sqlx::query(
            r#"
            INSERT INTO ready_made_batch_fabrics (
                batch_id, fabric_id, fabric_name_snapshot,
                initial_cm, remaining_cm, returned_cm,
                initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
                purchase_price_snapshot_dzd
            )
            VALUES ($1, $2, $3, $4, $4, 0, $5, $5, 0, $6)
            "#,
        )
        .bind(batch_id)
        .bind(d.fabric_id)
        .bind(&d.fabric_name)
        .bind(cm)
        .bind(cost)
        .bind(d.purchase_price_per_meter_dzd.as_i64())
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_deducted_fabric_movements(
        tx,
        &deducted,
        FabricMovementType::ReadyMadeProduction,
        "READY_MADE_BATCH",
        Some(batch_id),
        je_id,
        admin_user_id,
    )
    .await?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "READY_MADE_BATCH_OPENED",
        "READY_MADE_BATCH",
        Some(batch_id),
        clean_notes,
        None,
        Some(serde_json::json!({
            "title": clean_title,
            "fabrics_count": deducted.len(),
            "total_cost_dzd": total_cost
        })),
    )
    .await?;

    fetch_ready_made_batch_tx(tx, batch_id).await
}

/// Adds extra fabric rolls/cuts to an already `OPEN` batch (`Dr 1232 / Cr 1210`).
pub async fn add_fabric_to_batch_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    batch_id: Uuid,
    req: &AddBatchFabricRequest,
) -> Result<AdminReadyMadeBatchDto, AppError> {
    let batch: BatchRow = sqlx::query_as(
        r#"
        SELECT id, batch_number, title, status, notes, opened_at, closed_at
        FROM ready_made_batches
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("دفعة إنتاج الجاهز غير موجودة".to_string()))?;

    if batch.status != ReadyMadeBatchStatus::Open {
        return Err(AppError::invalid_transition(
            "لا يمكن إضافة قماش لدفعة مغلقة",
        ));
    }

    let merged_demands = merge_fabric_inputs(&req.fabrics)?;
    let deducted = lock_and_deduct_fabrics_mwac(tx, &merged_demands).await?;
    let total_cost: i64 = deducted.iter().map(|d| d.fabric_cogs_dzd.as_i64()).sum();

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeBatchFabricAdded,
        format!("إضافة قماش لدفعة الجاهز #{}: {}", batch.batch_number, batch.title),
        "READY_MADE_BATCH",
        Some(batch_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::WIP_READY_MADE_FABRIC, total_cost, None)
    .credit(coa::FABRIC_INVENTORY, total_cost, None)
    .post(tx)
    .await?;

    for d in &deducted {
        let add_cm = i64::from(d.length_cm.as_i32());
        let add_cost = d.fabric_cogs_dzd.as_i64();
        let snap_price = d.purchase_price_per_meter_dzd.as_i64();

        sqlx::query(
            r#"
            INSERT INTO ready_made_batch_fabrics (
                batch_id, fabric_id, fabric_name_snapshot,
                initial_cm, remaining_cm, returned_cm,
                initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
                purchase_price_snapshot_dzd
            )
            VALUES ($1, $2, $3, $4, $4, 0, $5, $5, 0, $6)
            ON CONFLICT (batch_id, fabric_id) DO UPDATE SET
                initial_cm = ready_made_batch_fabrics.initial_cm + EXCLUDED.initial_cm,
                remaining_cm = ready_made_batch_fabrics.remaining_cm + EXCLUDED.remaining_cm,
                initial_cost_dzd = ready_made_batch_fabrics.initial_cost_dzd + EXCLUDED.initial_cost_dzd,
                remaining_cost_dzd = ready_made_batch_fabrics.remaining_cost_dzd + EXCLUDED.remaining_cost_dzd,
                purchase_price_snapshot_dzd = (
                    ((ready_made_batch_fabrics.remaining_cost_dzd + EXCLUDED.remaining_cost_dzd)::NUMERIC * 100)
                    / GREATEST(ready_made_batch_fabrics.remaining_cm + EXCLUDED.remaining_cm, 1)
                )::BIGINT,
                updated_at = NOW()
            "#,
        )
        .bind(batch_id)
        .bind(d.fabric_id)
        .bind(&d.fabric_name)
        .bind(add_cm)
        .bind(add_cost)
        .bind(snap_price)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_deducted_fabric_movements(
        tx,
        &deducted,
        FabricMovementType::ReadyMadeProduction,
        "READY_MADE_BATCH",
        Some(batch_id),
        je_id,
        admin_user_id,
    )
    .await?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "READY_MADE_BATCH_FABRIC_ADDED",
        "READY_MADE_BATCH",
        Some(batch_id),
        req.notes.as_deref(),
        None,
        Some(serde_json::json!({
            "added_cost_dzd": total_cost,
            "fabrics_count": deducted.len()
        })),
    )
    .await?;

    fetch_ready_made_batch_tx(tx, batch_id).await
}

/// Stage 2a (Incremental Receipt while batch remains OPEN):
/// Receives finished abayas from the batch into shop stock (`1220`) and posts tailoring payable (`2200`)
/// so tailors can be paid right away without closing the rest of the roll.
pub async fn receive_from_batch_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    batch_id: Uuid,
    req: &ReceiveReadyMadeBatchRequest,
) -> Result<AdminReadyMadeBatchDto, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation(
            "يجب إدخال موديل عباية واحد على الأقل للاستلام",
        ));
    }

    let batch: BatchRow = sqlx::query_as(
        r#"
        SELECT id, batch_number, title, status, notes, opened_at, closed_at
        FROM ready_made_batches
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("دفعة إنتاج الجاهز غير موجودة".to_string()))?;

    if batch.status != ReadyMadeBatchStatus::Open {
        return Err(AppError::invalid_transition(
            "لا يمكن استلام قطع من دفعة مغلقة",
        ));
    }

    let tailor_id = get_default_tailor_id(tx).await?;
    let mut bf_rows: Vec<BatchFabricRow> = sqlx::query_as(
        r#"
        SELECT id, fabric_id, fabric_name_snapshot,
               initial_cm, remaining_cm, returned_cm,
               initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
               purchase_price_snapshot_dzd
        FROM ready_made_batch_fabrics
        WHERE batch_id = $1
        FOR UPDATE
        "#,
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let mut bf_idx_by_id: HashMap<Uuid, usize> = HashMap::with_capacity(bf_rows.len());
    for (idx, r) in bf_rows.iter().enumerate() {
        bf_idx_by_id.insert(r.id, idx);
    }

    struct PlannedPiece {
        batch_fabric_id: Uuid,
        fabric_id: Uuid,
        fabric_name: String,
        length_cm: i32,
        purchase_snapshot: i64,
        fabric_cost_dzd: i64,
        tailoring_cost_dzd: i64,
        title: String,
        model_style: Option<String>,
        size_label: Option<String>,
        color: Option<String>,
        suggested_sale_price_dzd: Option<i64>,
    }

    let mut pieces: Vec<PlannedPiece> = Vec::new();
    let mut total_fabric_cost: i64 = 0;
    let mut total_tailoring_cost: i64 = 0;

    for group in &req.items {
        let clean_title = group.title.trim();
        if clean_title.chars().count() < 2 {
            return Err(AppError::validation("اسم العباية الجاهزة مطلوب"));
        }
        if !(1..=100).contains(&group.quantity) {
            return Err(AppError::validation(
                "الكمية يجب أن تكون بين 1 و 100 قطعة لكل سطر",
            ));
        }

        let &bf_idx = bf_idx_by_id
            .get(&group.batch_fabric_id)
            .ok_or_else(|| AppError::NotFound("القماش المختار غير موجود داخل هذه الدفعة".to_string()))?;

        let piece_cm = i64::from(group.length_cm_per_piece.as_i32());
        let total_group_cm = piece_cm * i64::from(group.quantity);
        if total_group_cm > bf_rows[bf_idx].remaining_cm {
            return Err(AppError::Unprocessable {
                code: "INSUFFICIENT_BATCH_FABRIC",
                message: format!(
                    "الأمتار المتبقية من ({}) في الدفعة غير كافية: المتبقي {} سم والمطلوب {} سم",
                    bf_rows[bf_idx].fabric_name_snapshot,
                    bf_rows[bf_idx].remaining_cm,
                    total_group_cm
                ),
            });
        }

        let model_style = group
            .model_style
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let size_label = group
            .size_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let color = group
            .color
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let tailoring = group.tailoring_cost_dzd.as_i64();

        for _ in 0..group.quantity {
            let bf = &mut bf_rows[bf_idx];
            let piece_cost = calc_proportional_cost_round_half_up(
                bf.remaining_cost_dzd,
                piece_cm,
                bf.remaining_cm,
            );
            bf.remaining_cm -= piece_cm;
            bf.remaining_cost_dzd -= piece_cost;

            total_fabric_cost += piece_cost;
            total_tailoring_cost += tailoring;

            pieces.push(PlannedPiece {
                batch_fabric_id: bf.id,
                fabric_id: bf.fabric_id,
                fabric_name: bf.fabric_name_snapshot.clone(),
                length_cm: group.length_cm_per_piece.as_i32(),
                purchase_snapshot: bf.purchase_price_snapshot_dzd,
                fabric_cost_dzd: piece_cost,
                tailoring_cost_dzd: tailoring,
                title: clean_title.to_string(),
                model_style: model_style.clone(),
                size_label: size_label.clone(),
                color: color.clone(),
                suggested_sale_price_dzd: group.suggested_sale_price_dzd.map(|v| v.as_i64()),
            });
        }
    }

    let je_id = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeBatchReceived,
        format!(
            "استلام {} عباية جاهزة من دفعة #{}: {}",
            pieces.len(),
            batch.batch_number,
            batch.title
        ),
        "READY_MADE_BATCH",
        Some(batch_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(
        coa::READY_MADE_INVENTORY,
        total_fabric_cost + total_tailoring_cost,
        None,
    )
    .credit(coa::WIP_READY_MADE_FABRIC, total_fabric_cost, None)
    .credit(coa::TAILOR_PAYABLE, total_tailoring_cost, None)
    .post(tx)
    .await?;

    for bf in &bf_rows {
        sqlx::query(
            r#"
            UPDATE ready_made_batch_fabrics
            SET remaining_cm = $2, remaining_cost_dzd = $3, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(bf.id)
        .bind(bf.remaining_cm)
        .bind(bf.remaining_cost_dzd)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    for p in &pieces {
        let rm_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO ready_made_abayas (
                title, model_style, size_label, color, status, is_opening_stock,
                batch_id, batch_fabric_id,
                fabric_id, fabric_name_snapshot, fabric_length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_cost_dzd, fabric_cost_adjustment_dzd,
                tailor_id, tailoring_cost_dzd, atelier_retained_dzd, suggested_sale_price_dzd,
                production_journal_entry_id, created_by_user_id
            )
            VALUES ($1, $2, $3, $4, 'IN_STOCK', FALSE, $5, $6, $7, $8, $9, $10, $11, 0, $12, $13, 0, $14, $15, $16)
            RETURNING id
            "#,
        )
        .bind(&p.title)
        .bind(p.model_style.as_deref())
        .bind(p.size_label.as_deref())
        .bind(p.color.as_deref())
        .bind(batch_id)
        .bind(p.batch_fabric_id)
        .bind(p.fabric_id)
        .bind(&p.fabric_name)
        .bind(p.length_cm)
        .bind(p.purchase_snapshot)
        .bind(p.fabric_cost_dzd)
        .bind(tailor_id)
        .bind(p.tailoring_cost_dzd)
        .bind(p.suggested_sale_price_dzd)
        .bind(je_id)
        .bind(admin_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if p.tailoring_cost_dzd > 0 {
            sqlx::query(
                r#"
                INSERT INTO tailor_ledger_entries (
                    tailor_id, entry_type, amount_dzd, ready_made_abaya_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(tailor_id)
            .bind(TailorLedgerType::ReadyMadeAccrual)
            .bind(p.tailoring_cost_dzd)
            .bind(rm_id)
            .bind(je_id)
            .bind(admin_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "READY_MADE_BATCH_RECEIVED",
        "READY_MADE_BATCH",
        Some(batch_id),
        req.notes.as_deref(),
        None,
        Some(serde_json::json!({
            "pieces_received": pieces.len(),
            "fabric_cost_dzd": total_fabric_cost,
            "tailoring_cost_dzd": total_tailoring_cost
        })),
    )
    .await?;

    fetch_ready_made_batch_tx(tx, batch_id).await
}

/// Stage 2b (Final Batch Close):
/// - Returns intact leftover fabric meters back to `1210 FABRIC_INVENTORY` (MWAC, sorted lock order).
/// - Distributes 100% of remaining consumed fabric cost (including natural cutting waste / الشوت)
///   across final received abayas (weighted by estimated meters) — OR if no new abayas are added
///   for a fabric row, absorbs residual waste into existing `IN_STOCK` abayas of that fabric (`1220`),
///   or `5020 READY_MADE_COGS` if already sold, or `5030 SPOILED_CUT_FABRIC_LOSS` if zero abayas produced.
/// - Guarantees `1232` drops to `0` for this batch with `0 DZD` drift!
pub async fn close_ready_made_batch_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    batch_id: Uuid,
    req: &CloseReadyMadeBatchRequest,
) -> Result<AdminReadyMadeBatchDto, AppError> {
    let batch: BatchRow = sqlx::query_as(
        r#"
        SELECT id, batch_number, title, status, notes, opened_at, closed_at
        FROM ready_made_batches
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("دفعة إنتاج الجاهز غير موجودة".to_string()))?;

    if batch.status != ReadyMadeBatchStatus::Open {
        return Err(AppError::invalid_transition("هذه الدفعة مغلقة مسبقاً"));
    }

    let tailor_id = get_default_tailor_id(tx).await?;
    let bf_rows: Vec<BatchFabricRow> = sqlx::query_as(
        r#"
        SELECT id, fabric_id, fabric_name_snapshot,
               initial_cm, remaining_cm, returned_cm,
               initial_cost_dzd, remaining_cost_dzd, returned_cost_dzd,
               purchase_price_snapshot_dzd
        FROM ready_made_batch_fabrics
        WHERE batch_id = $1
        FOR UPDATE
        "#,
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let bf_by_id: HashMap<Uuid, &BatchFabricRow> = bf_rows.iter().map(|r| (r.id, r)).collect();

    // Validate returns map
    let mut return_cm_map: HashMap<Uuid, i64> = HashMap::new();
    let mut seen_ret = HashSet::new();
    for r in &req.returns {
        if !seen_ret.insert(r.batch_fabric_id) {
            return Err(AppError::validation(
                "تم تكرار نفس القماش في قائمة الإرجاع",
            ));
        }
        let bf = bf_by_id
            .get(&r.batch_fabric_id)
            .ok_or_else(|| AppError::NotFound("القماش المرتجع غير موجود في هذه الدفعة".to_string()))?;
        if r.return_cm < 0 || r.return_cm > bf.remaining_cm {
            return Err(AppError::validation(format!(
                "كمية الإرجاع من ({}) يجب أن تكون بين 0 و {} سم",
                bf.fabric_name_snapshot, bf.remaining_cm
            )));
        }
        return_cm_map.insert(r.batch_fabric_id, r.return_cm);
    }

    // Group final items by batch_fabric_id
    let mut final_groups_by_bf: HashMap<Uuid, Vec<&CloseBatchAbayaGroupInput>> = HashMap::new();
    for g in &req.final_items {
        if g.title.trim().chars().count() < 2 {
            return Err(AppError::validation("اسم العباية الجاهزة مطلوب"));
        }
        if !(1..=100).contains(&g.quantity) {
            return Err(AppError::validation(
                "الكمية يجب أن تكون بين 1 و 100 قطعة لكل سطر",
            ));
        }
        if !bf_by_id.contains_key(&g.batch_fabric_id) {
            return Err(AppError::NotFound(
                "القماش المختار للعباية النهائية غير موجود في هذه الدفعة".to_string(),
            ));
        }
        final_groups_by_bf
            .entry(g.batch_fabric_id)
            .or_default()
            .push(g);
    }

    // Lock & return intact leftover fabrics back to 1210 in deterministic sorted fabric_id order (Level 4)
    let mut returns_sorted: Vec<(Uuid, Uuid, i64, i64)> = Vec::new();
    let mut ret_cost_map: HashMap<Uuid, i64> = HashMap::new();
    for bf in &bf_rows {
        let ret_cm = return_cm_map.get(&bf.id).copied().unwrap_or(0);
        let ret_cost =
            calc_proportional_cost_round_half_up(bf.remaining_cost_dzd, ret_cm, bf.remaining_cm);
        ret_cost_map.insert(bf.id, ret_cost);
        if ret_cm > 0 {
            returns_sorted.push((bf.fabric_id, bf.id, ret_cm, ret_cost));
        }
    }
    returns_sorted.sort_by_key(|(fid, bf_id, _, _)| (*fid, *bf_id));

    let mut return_balances: HashMap<Uuid, (Uuid, i64, i64, i64, i64, i64)> = HashMap::new();
    for (fid, bf_id, ret_cm, ret_cost) in returns_sorted {
        let (new_cm, new_val, _, new_avg) = lock_and_add_fabric_mwac(tx, fid, ret_cm, ret_cost).await?;
        return_balances.insert(bf_id, (fid, ret_cm, ret_cost, new_cm, new_val, new_avg));
    }

    // Compute exact journal totals & per-piece allocations
    let mut total_returned_cost: i64 = 0;
    let mut total_wip_1232_cleared: i64 = 0;
    let mut total_rm_1220_debit: i64 = 0;
    let mut total_tailor_2200_credit: i64 = 0;
    let mut total_rm_cogs_5020_debit: i64 = 0;
    let mut total_spoiled_5030_debit: i64 = 0;

    struct FinalPiece {
        batch_fabric_id: Uuid,
        fabric_id: Uuid,
        fabric_name: String,
        length_cm: i32,
        purchase_snapshot: i64,
        fabric_cost_dzd: i64,
        tailoring_cost_dzd: i64,
        title: String,
        model_style: Option<String>,
        size_label: Option<String>,
        color: Option<String>,
        suggested_sale_price_dzd: Option<i64>,
    }

    let mut final_pieces: Vec<FinalPiece> = Vec::new();
    let mut cost_adjustments: Vec<(Uuid, i64)> = Vec::new(); // (abaya_id, delta_dzd)

    for bf in &bf_rows {
        let ret_cm = return_cm_map.get(&bf.id).copied().unwrap_or(0);
        let ret_cost = ret_cost_map.get(&bf.id).copied().unwrap_or(0);
        let consumed_cm = bf.remaining_cm - ret_cm;
        let consumed_cost = bf.remaining_cost_dzd - ret_cost;

        total_returned_cost += ret_cost;
        total_wip_1232_cleared += bf.remaining_cost_dzd;

        if let Some(groups) = final_groups_by_bf.get(&bf.id) {
            let mut expanded: Vec<(&CloseBatchAbayaGroupInput, i64)> = Vec::new();
            for g in groups {
                let w = g
                    .length_cm_per_piece
                    .map(|c| i64::from(c.as_i32()))
                    .unwrap_or(300);
                for _ in 0..g.quantity {
                    expanded.push((g, w));
                }
            }
            let pieces_n = expanded.len() as i64;
            if consumed_cm < pieces_n {
                return Err(AppError::validation(format!(
                    "الأمتار المستهلكة من ({}) بعد الإرجاع ({consumed_cm} سم) لا تكفي لتوزيعها على ({pieces_n}) قطعة",
                    bf.fabric_name_snapshot
                )));
            }

            let weights: Vec<i64> = expanded.iter().map(|(_, w)| *w).collect();
            let cost_shares = distribute_weighted_total(consumed_cost, &weights);
            // Guarantee each piece receives at least 1cm for DB CHECK `fabric_length_cm > 0`
            let mut cm_shares = distribute_weighted_total(consumed_cm - pieces_n, &weights);
            for cm in &mut cm_shares {
                *cm += 1;
            }

            for (idx, (g, _)) in expanded.into_iter().enumerate() {
                let f_cost = cost_shares[idx];
                let t_cost = g.tailoring_cost_dzd.as_i64();
                let len_cm = i32::try_from(cm_shares[idx])
                    .map_err(|_| AppError::validation("طول القماش خارج النطاق"))?;
                total_rm_1220_debit += f_cost + t_cost;
                total_tailor_2200_credit += t_cost;

                final_pieces.push(FinalPiece {
                    batch_fabric_id: bf.id,
                    fabric_id: bf.fabric_id,
                    fabric_name: bf.fabric_name_snapshot.clone(),
                    length_cm: len_cm,
                    purchase_snapshot: bf.purchase_price_snapshot_dzd,
                    fabric_cost_dzd: f_cost,
                    tailoring_cost_dzd: t_cost,
                    title: g.title.trim().to_string(),
                    model_style: g
                        .model_style
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string),
                    size_label: g
                        .size_label
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string),
                    color: g
                        .color
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string),
                    suggested_sale_price_dzd: g.suggested_sale_price_dzd.map(|v| v.as_i64()),
                });
            }
        } else if consumed_cost > 0 {
            // No new abayas declared for this fabric row — absorb residual cutting waste!
            let in_stock_ids: Vec<Uuid> = sqlx::query_scalar(
                r#"
                SELECT id FROM ready_made_abayas
                WHERE batch_id = $1 AND batch_fabric_id = $2 AND status = 'IN_STOCK'
                ORDER BY created_at ASC, id ASC
                FOR UPDATE
                "#,
            )
            .bind(batch_id)
            .bind(bf.id)
            .fetch_all(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

            if !in_stock_ids.is_empty() {
                let shares = distribute_weighted_total(consumed_cost, &vec![1; in_stock_ids.len()]);
                for (aid, delta) in in_stock_ids.into_iter().zip(shares) {
                    if delta > 0 {
                        cost_adjustments.push((aid, delta));
                    }
                }
                total_rm_1220_debit += consumed_cost;
            } else {
                let any_exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM ready_made_abayas WHERE batch_id = $1 AND batch_fabric_id = $2)",
                )
                .bind(batch_id)
                .bind(bf.id)
                .fetch_one(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;

                if any_exists {
                    total_rm_cogs_5020_debit += consumed_cost;
                } else {
                    total_spoiled_5030_debit += consumed_cost;
                }
            }
        }
    }

    let jb = JournalEntryBuilder::new(
        JournalEventType::ReadyMadeBatchClosed,
        format!(
            "إغلاق دفعة إنتاج جاهز #{}: {}",
            batch.batch_number, batch.title
        ),
        "READY_MADE_BATCH",
        Some(batch_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::FABRIC_INVENTORY, total_returned_cost, None)
    .debit(coa::READY_MADE_INVENTORY, total_rm_1220_debit, None)
    .debit(coa::READY_MADE_COGS, total_rm_cogs_5020_debit, None)
    .debit(coa::SPOILED_CUT_FABRIC_LOSS, total_spoiled_5030_debit, None)
    .credit(coa::WIP_READY_MADE_FABRIC, total_wip_1232_cleared, None)
    .credit(coa::TAILOR_PAYABLE, total_tailor_2200_credit, None);

    let je_id_opt = if !jb.is_empty() {
        Some(jb.post(tx).await?)
    } else {
        None
    };

    // Persist returned fabric movements
    if let Some(je_id) = je_id_opt {
        for (fid, ret_cm, ret_cost, new_cm, new_val, new_avg) in return_balances.values() {
            sqlx::query(
                r#"
                INSERT INTO fabric_movements (
                    fabric_id, movement_type, delta_cm, balance_after_cm,
                    cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                    reference_type, reference_id, journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'READY_MADE_BATCH_CLOSE', $8, $9, $10)
                "#,
            )
            .bind(*fid)
            .bind(FabricMovementType::ReadyMadeBatchReturn)
            .bind(*ret_cm)
            .bind(*new_cm)
            .bind(*ret_cost)
            .bind(*new_val)
            .bind(*new_avg)
            .bind(batch_id)
            .bind(je_id)
            .bind(admin_user_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    // Apply residual waste cost adjustments to existing IN_STOCK abayas
    for (aid, delta) in &cost_adjustments {
        sqlx::query(
            r#"
            UPDATE ready_made_abayas
            SET fabric_cost_adjustment_dzd = fabric_cost_adjustment_dzd + $2,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(*aid)
        .bind(*delta)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    // Insert final produced abayas + tailor accruals
    if let Some(je_id) = je_id_opt {
        for p in &final_pieces {
            let rm_id: Uuid = sqlx::query_scalar(
                r#"
                INSERT INTO ready_made_abayas (
                    title, model_style, size_label, color, status, is_opening_stock,
                    batch_id, batch_fabric_id,
                    fabric_id, fabric_name_snapshot, fabric_length_cm,
                    fabric_purchase_price_snapshot_dzd, fabric_cost_dzd, fabric_cost_adjustment_dzd,
                    tailor_id, tailoring_cost_dzd, atelier_retained_dzd, suggested_sale_price_dzd,
                    production_journal_entry_id, created_by_user_id
                )
                VALUES ($1, $2, $3, $4, 'IN_STOCK', FALSE, $5, $6, $7, $8, $9, $10, $11, 0, $12, $13, 0, $14, $15, $16)
                RETURNING id
                "#,
            )
            .bind(&p.title)
            .bind(p.model_style.as_deref())
            .bind(p.size_label.as_deref())
            .bind(p.color.as_deref())
            .bind(batch_id)
            .bind(p.batch_fabric_id)
            .bind(p.fabric_id)
            .bind(&p.fabric_name)
            .bind(p.length_cm)
            .bind(p.purchase_snapshot)
            .bind(p.fabric_cost_dzd)
            .bind(tailor_id)
            .bind(p.tailoring_cost_dzd)
            .bind(p.suggested_sale_price_dzd)
            .bind(je_id)
            .bind(admin_user_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

            if p.tailoring_cost_dzd > 0 {
                sqlx::query(
                    r#"
                    INSERT INTO tailor_ledger_entries (
                        tailor_id, entry_type, amount_dzd, ready_made_abaya_id, journal_entry_id, created_by_user_id
                    ) VALUES ($1, $2, $3, $4, $5, $6)
                    "#,
                )
                .bind(tailor_id)
                .bind(TailorLedgerType::ReadyMadeAccrual)
                .bind(p.tailoring_cost_dzd)
                .bind(rm_id)
                .bind(je_id)
                .bind(admin_user_id)
                .execute(&mut **tx)
                .await
                .map_err(AppError::from_db_err)?;
            }
        }
    }

    // Zero out all remaining WIP balances on batch fabrics & mark batch CLOSED
    for bf in &bf_rows {
        let ret_cm = return_cm_map.get(&bf.id).copied().unwrap_or(0);
        let ret_cost = ret_cost_map.get(&bf.id).copied().unwrap_or(0);
        sqlx::query(
            r#"
            UPDATE ready_made_batch_fabrics
            SET remaining_cm = 0,
                remaining_cost_dzd = 0,
                returned_cm = returned_cm + $2,
                returned_cost_dzd = returned_cost_dzd + $3,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(bf.id)
        .bind(ret_cm)
        .bind(ret_cost)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    sqlx::query(
        r#"
        UPDATE ready_made_batches
        SET status = 'CLOSED',
            closed_by_user_id = $2,
            closed_at = NOW(),
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(batch_id)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "READY_MADE_BATCH_CLOSED",
        "READY_MADE_BATCH",
        Some(batch_id),
        req.notes.as_deref(),
        Some(serde_json::json!({ "status": "OPEN" })),
        Some(serde_json::json!({
            "status": "CLOSED",
            "final_pieces_produced": final_pieces.len(),
            "adjusted_in_stock_count": cost_adjustments.len(),
            "returned_cost_dzd": total_returned_cost,
            "rm_cogs_waste_dzd": total_rm_cogs_5020_debit,
            "spoiled_loss_dzd": total_spoiled_5030_debit
        })),
    )
    .await?;

    fetch_ready_made_batch_tx(tx, batch_id).await
}
