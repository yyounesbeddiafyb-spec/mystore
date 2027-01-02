use std::collections::HashSet;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    tailors::{
        AccrueMonthlySalaryRequest, AdminTailorSummaryDto, AllocateTailorWorkRequest,
        AtelierSummaryDto, BulkAllocateTailorWorkRequest, BulkTailorWorkAllocationDto,
        CreateTailorRequest, TailorAdvanceDto, TailorAdvanceRequest, TailorMonthlySalaryDto,
        TailorPayoutHistoryDto, TailorStatementDto, TailorWorkAllocationDto,
        TailorWorkLineHistoryDto, UnallocatedTailorWorkDto, UpdateTailorRequest,
    },
    worker::WorkerTailorDto,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_cashbox_advisory, lock_tailors_asc},
};
use crate::domain::{
    pricing::{split_tailor_decrease, split_tailor_increase},
    roles::{
        JournalEventType, OrderItemKind, OrderItemStatus, OrderType, ReadyMadeStatus,
        TailorCompType, TailorLedgerType, UserRole,
    },
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::get_default_tailor_id;

#[derive(Debug, FromRow)]
struct AdminTailorSummaryRow {
    tailor_id: Uuid,
    full_name: String,
    phone: Option<String>,
    compensation_type: TailorCompType,
    monthly_salary_dzd: Option<i64>,
    is_default_pool: bool,
    is_active: bool,
    total_accrued_dzd: i64,
    total_paid_or_reversed_dzd: i64,
    net_balance_dzd: i64,
    current_payable_dzd: i64,
    current_advance_dzd: i64,
    pieces_worked_count: i64,
    total_productivity_dzd: i64,
}

impl From<AdminTailorSummaryRow> for AdminTailorSummaryDto {
    fn from(r: AdminTailorSummaryRow) -> Self {
        Self {
            tailor_id: r.tailor_id,
            full_name: r.full_name,
            phone: r.phone,
            compensation_type: r.compensation_type,
            monthly_salary_dzd: r.monthly_salary_dzd,
            is_default_pool: r.is_default_pool,
            is_active: r.is_active,
            total_accrued_dzd: r.total_accrued_dzd,
            total_paid_or_reversed_dzd: r.total_paid_or_reversed_dzd,
            net_balance_dzd: r.net_balance_dzd,
            current_payable_dzd: r.current_payable_dzd,
            current_advance_dzd: r.current_advance_dzd,
            pieces_worked_count: r.pieces_worked_count,
            total_productivity_dzd: r.total_productivity_dzd,
        }
    }
}

/// Worker-safe list of active named tailors (strictly `id` + `full_name` ONLY — zero financial leaks).
pub async fn list_worker_tailors(pool: &PgPool) -> Result<Vec<WorkerTailorDto>, AppError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        r#"
        SELECT id, full_name
        FROM tailors
        WHERE is_default_pool = FALSE AND is_active = TRUE
        ORDER BY full_name ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows
        .into_iter()
        .map(|(id, full_name)| WorkerTailorDto { id, full_name })
        .collect())
}

/// Admin list of all tailors (including balances, advances, piece count, and productivity).
pub async fn list_admin_tailors(pool: &PgPool) -> Result<Vec<AdminTailorSummaryDto>, AppError> {
    let rows: Vec<AdminTailorSummaryRow> = sqlx::query_as(
        r#"
        SELECT
            v.tailor_id,
            v.full_name,
            v.phone,
            v.compensation_type,
            v.monthly_salary_dzd,
            v.is_default_pool,
            v.is_active,
            v.total_accrued_dzd,
            v.total_paid_or_reversed_dzd,
            v.net_balance_dzd,
            v.current_payable_dzd,
            v.current_advance_dzd,
            COALESCE(w.pieces_worked_count, 0)::BIGINT AS pieces_worked_count,
            COALESCE(w.total_productivity_dzd, 0)::BIGINT AS total_productivity_dzd
        FROM v_tailor_balances v
        LEFT JOIN (
            SELECT
                tailor_id,
                COUNT(*)::BIGINT AS pieces_worked_count,
                COALESCE(SUM(GREATEST(payable_amount_dzd, productivity_value_dzd)), 0)::BIGINT AS total_productivity_dzd
            FROM tailor_work_allocation_lines
            GROUP BY tailor_id
        ) w ON w.tailor_id = v.tailor_id
        ORDER BY v.is_default_pool ASC, v.is_active DESC, v.full_name ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows.into_iter().map(AdminTailorSummaryDto::from).collect())
}

pub async fn create_tailor_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    req: &CreateTailorRequest,
) -> Result<AdminTailorSummaryDto, AppError> {
    let clean_name = req.full_name.trim();
    if clean_name.chars().count() < 2 {
        return Err(AppError::validation(
            "اسم الخياط يجب أن يحتوي على حرفين على الأقل",
        ));
    }

    let salary_val = match req.compensation_type {
        TailorCompType::UnifiedPool => {
            return Err(AppError::validation(
                "نوع الخلاص يجب أن يكون بالقطعة (PIECE_RATE) أو شهري (MONTHLY_SALARY)",
            ));
        }
        TailorCompType::PieceRate => {
            if req.monthly_salary_dzd.is_some() {
                return Err(AppError::validation(
                    "الخياط بالقطعة لا يُحدد له راتب شهري",
                ));
            }
            None
        }
        TailorCompType::MonthlySalary => {
            let s = req.monthly_salary_dzd.ok_or_else(|| {
                AppError::validation("يجب إدخال قيمة الراتب الشهري للخياط الشهري")
            })?;
            Some(s.as_i64())
        }
    };

    let clean_phone = req
        .phone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let tailor_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO tailors (full_name, phone, compensation_type, monthly_salary_dzd, is_default_pool, is_active)
        VALUES ($1, $2, $3, $4, FALSE, TRUE)
        RETURNING id
        "#,
    )
    .bind(clean_name)
    .bind(clean_phone)
    .bind(req.compensation_type)
    .bind(salary_val)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "TAILOR_CREATED",
        "TAILOR",
        Some(tailor_id),
        None,
        None,
        Some(serde_json::json!({
            "full_name": clean_name,
            "compensation_type": req.compensation_type,
            "monthly_salary_dzd": salary_val
        })),
    )
    .await?;

    Ok(AdminTailorSummaryDto {
        tailor_id,
        full_name: clean_name.to_string(),
        phone: clean_phone.map(ToString::to_string),
        compensation_type: req.compensation_type,
        monthly_salary_dzd: salary_val,
        is_default_pool: false,
        is_active: true,
        total_accrued_dzd: 0,
        total_paid_or_reversed_dzd: 0,
        net_balance_dzd: 0,
        current_payable_dzd: 0,
        current_advance_dzd: 0,
        pieces_worked_count: 0,
        total_productivity_dzd: 0,
    })
}

pub async fn update_tailor_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    tailor_id: Uuid,
    req: &UpdateTailorRequest,
) -> Result<AdminTailorSummaryDto, AppError> {
    lock_tailors_asc(tx, &[tailor_id]).await?;

    let (curr_name, curr_phone, curr_comp, curr_salary, is_pool, curr_active): (
        String,
        Option<String>,
        TailorCompType,
        Option<i64>,
        bool,
        bool,
    ) = sqlx::query_as(
        "SELECT full_name, phone, compensation_type, monthly_salary_dzd, is_default_pool, is_active FROM tailors WHERE id = $1",
    )
    .bind(tailor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?
    .ok_or_else(|| AppError::NotFound("الخياط غير موجود".to_string()))?;

    if is_pool {
        return Err(AppError::Unprocessable {
            code: "CANNOT_MODIFY_DEFAULT_POOL",
            message: "لا يمكن تعديل أو تعطيل حساب الخياطة الموحد للنظام".to_string(),
        });
    }

    let new_name = match &req.full_name {
        Some(n) => {
            let trimmed = n.trim();
            if trimmed.chars().count() < 2 {
                return Err(AppError::validation(
                    "اسم الخياط يجب أن يحتوي على حرفين على الأقل",
                ));
            }
            trimmed.to_string()
        }
        None => curr_name.clone(),
    };
    let new_phone = match &req.phone {
        Some(opt) => opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        None => curr_phone.clone(),
    };
    let new_comp = req.compensation_type.unwrap_or(curr_comp);
    if new_comp == TailorCompType::UnifiedPool {
        return Err(AppError::validation("نوع الخلاص غير صالح"));
    }
    let raw_salary = match req.monthly_salary_dzd {
        Some(opt) => opt.map(|v| v.as_i64()),
        None => curr_salary,
    };
    let new_salary = match new_comp {
        TailorCompType::MonthlySalary => {
            let s = raw_salary.ok_or_else(|| {
                AppError::validation("يجب تحديد قيمة الراتب الشهري للخياط الشهري")
            })?;
            Some(s)
        }
        TailorCompType::PieceRate => None,
        TailorCompType::UnifiedPool => unreachable!(),
    };
    let new_active = req.is_active.unwrap_or(curr_active);

    sqlx::query(
        r#"
        UPDATE tailors
        SET full_name = $2, phone = $3, compensation_type = $4,
            monthly_salary_dzd = $5, is_active = $6, updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(tailor_id)
    .bind(&new_name)
    .bind(&new_phone)
    .bind(new_comp)
    .bind(new_salary)
    .bind(new_active)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "TAILOR_UPDATED",
        "TAILOR",
        Some(tailor_id),
        None,
        Some(serde_json::json!({
            "full_name": curr_name,
            "compensation_type": curr_comp,
            "monthly_salary_dzd": curr_salary,
            "is_active": curr_active
        })),
        Some(serde_json::json!({
            "full_name": new_name,
            "compensation_type": new_comp,
            "monthly_salary_dzd": new_salary,
            "is_active": new_active
        })),
    )
    .await?;

    let row: AdminTailorSummaryRow = sqlx::query_as(
        r#"
        SELECT
            v.tailor_id, v.full_name, v.phone, v.compensation_type, v.monthly_salary_dzd,
            v.is_default_pool, v.is_active, v.total_accrued_dzd, v.total_paid_or_reversed_dzd,
            v.net_balance_dzd, v.current_payable_dzd, v.current_advance_dzd,
            COALESCE((SELECT COUNT(*) FROM tailor_work_allocation_lines WHERE tailor_id = v.tailor_id), 0)::BIGINT AS pieces_worked_count,
            COALESCE((SELECT SUM(GREATEST(payable_amount_dzd, productivity_value_dzd)) FROM tailor_work_allocation_lines WHERE tailor_id = v.tailor_id), 0)::BIGINT AS total_productivity_dzd
        FROM v_tailor_balances v
        WHERE v.tailor_id = $1
        "#,
    )
    .bind(tailor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(AdminTailorSummaryDto::from(row))
}

#[derive(Debug, FromRow)]
struct UnallocatedRow {
    source_type: String,
    source_id: Uuid,
    work_category: String,
    item_kind: Option<OrderItemKind>,
    title: String,
    order_number: Option<i64>,
    order_type: Option<OrderType>,
    customer_name: Option<String>,
    batch_id: Option<Uuid>,
    batch_number: Option<i64>,
    batch_title: Option<String>,
    model_style: Option<String>,
    size_label: Option<String>,
    status_label: String,
    pool_amount_dzd: i64,
    created_at: DateTime<Utc>,
}

/// Lists all accrued tailoring items sitting in `UNIFIED_POOL` awaiting Admin allocation,
/// cleanly tagged by isolated Atelier category (`TAILORING` | `BRICOLE` | `READY_MADE`).
pub async fn list_unallocated_tailor_work(
    pool: &PgPool,
) -> Result<Vec<UnallocatedTailorWorkDto>, AppError> {
    let rows: Vec<UnallocatedRow> = sqlx::query_as(
        r#"
        SELECT
            'ORDER_ITEM'::TEXT AS source_type,
            oi.id AS source_id,
            CASE WHEN oi.item_kind = 'BRICOLE' THEN 'BRICOLE' ELSE 'TAILORING' END::TEXT AS work_category,
            oi.item_kind AS item_kind,
            oi.description AS title,
            o.order_number AS order_number,
            o.order_type AS order_type,
            o.customer_name_snapshot AS customer_name,
            NULL::UUID AS batch_id,
            NULL::BIGINT AS batch_number,
            NULL::TEXT AS batch_title,
            NULL::TEXT AS model_style,
            NULL::TEXT AS size_label,
            oi.item_status::TEXT AS status_label,
            tle.amount_dzd AS pool_amount_dzd,
            tle.created_at AS created_at
        FROM tailor_ledger_entries tle
        JOIN tailors t ON t.id = tle.tailor_id AND t.is_default_pool = TRUE
        JOIN order_items oi ON oi.id = tle.order_item_id
        JOIN orders o ON o.id = oi.order_id
        WHERE tle.entry_type = 'ORDER_ACCRUAL'
          AND tle.amount_dzd > 0
          AND NOT EXISTS (
              SELECT 1 FROM tailor_work_allocations a WHERE a.order_item_id = oi.id
          )
        UNION ALL
        SELECT
            'READY_MADE'::TEXT AS source_type,
            rm.id AS source_id,
            'READY_MADE'::TEXT AS work_category,
            NULL::order_item_kind AS item_kind,
            rm.title AS title,
            NULL::BIGINT AS order_number,
            NULL::order_type AS order_type,
            NULL::TEXT AS customer_name,
            b.id AS batch_id,
            b.batch_number AS batch_number,
            b.title AS batch_title,
            rm.model_style AS model_style,
            rm.size_label AS size_label,
            rm.status::TEXT AS status_label,
            tle.amount_dzd AS pool_amount_dzd,
            tle.created_at AS created_at
        FROM tailor_ledger_entries tle
        JOIN tailors t ON t.id = tle.tailor_id AND t.is_default_pool = TRUE
        JOIN ready_made_abayas rm ON rm.id = tle.ready_made_abaya_id
        LEFT JOIN ready_made_batches b ON b.id = rm.batch_id
        WHERE tle.entry_type = 'READY_MADE_ACCRUAL'
          AND tle.amount_dzd > 0
          AND NOT EXISTS (
              SELECT 1 FROM tailor_work_allocations a WHERE a.ready_made_abaya_id = rm.id
          )
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    Ok(rows
        .into_iter()
        .map(|r| UnallocatedTailorWorkDto {
            source_type: r.source_type,
            source_id: r.source_id,
            work_category: r.work_category,
            item_kind: r.item_kind,
            title: r.title,
            order_number: r.order_number,
            order_type: r.order_type,
            customer_name: r.customer_name,
            batch_id: r.batch_id,
            batch_number: r.batch_number,
            batch_title: r.batch_title,
            model_style: r.model_style,
            size_label: r.size_label,
            status_label: r.status_label,
            pool_amount_dzd: r.pool_amount_dzd,
            created_at: r.created_at,
        })
        .collect())
}

/// Allocates an unallocated tailoring work item (`ORDER_ITEM` or `READY_MADE`) from `UNIFIED_POOL`
/// to one or more tailors (`PIECE_RATE` and/or `MONTHLY_SALARY`).
///
/// Key Shop Rule ("كاس لاتولي / Atelier Margin"):
/// - `SUM(piece_rate_payable) <= pool_amount_dzd`
/// - `atelier_retained_dzd = pool_amount_dzd - piece_rate_total` automatically stays in the Atelier
///   and reduces the corresponding WIP / COGS / Ready-Made Inventory cost so True Net Profit is exact!
/// - Piece-rate allocations auto-net any existing tailor advance (`1150`) before crediting `2200`.
pub async fn allocate_tailor_work_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &AllocateTailorWorkRequest,
) -> Result<TailorWorkAllocationDto, AppError> {
    if req.lines.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار خياط واحد على الأقل لتوزيع العمل",
        ));
    }

    let source_type = req.source_type.trim().to_uppercase();
    if source_type != "ORDER_ITEM" && source_type != "READY_MADE" {
        return Err(AppError::validation(
            "نوع العمل يجب أن يكون ORDER_ITEM أو READY_MADE",
        ));
    }

    // Deduplicate tailor IDs check
    let mut seen_tailors = HashSet::with_capacity(req.lines.len());
    for line in &req.lines {
        if !seen_tailors.insert(line.tailor_id) {
            return Err(AppError::validation(
                "لا يمكن تكرار نفس الخياط مرتين في نفس التوزيع",
            ));
        }
    }

    let pool_tailor_id = get_default_tailor_id(tx).await?;
    if seen_tailors.contains(&pool_tailor_id) {
        return Err(AppError::validation(
            "لا يمكن التوزيع على حساب الخياطة الموحد؛ اختر خياطاً محدداً",
        ));
    }

    // Acquire locks strictly in Global Lock Order:
    // Level 2: orders (if ORDER_ITEM)
    // Level 3: ready_made_abayas (if READY_MADE or cancelled ORDER_ITEM converted to Ready-Made)
    // Level 6: tailors (pool + all assigned tailors sorted ascending)
    let (pool_amount_dzd, item_desc, offset_account, order_item_id_opt, ready_made_id_opt, rm_to_adjust_id_opt): (
        i64,
        String,
        i16,
        Option<Uuid>,
        Option<Uuid>,
        Option<Uuid>,
    ) = if source_type == "ORDER_ITEM" {
        #[derive(FromRow)]
        struct AllocOrderItemRow {
            item_status: OrderItemStatus,
            delivered_at: Option<DateTime<Utc>>,
            description: String,
            wip_tailoring_cost_dzd: i64,
        }

        let row_opt: Option<AllocOrderItemRow> = sqlx::query_as(
            r#"
            SELECT oi.item_status, oi.delivered_at, oi.description, oi.wip_tailoring_cost_dzd
            FROM order_items oi
            JOIN orders o ON o.id = oi.order_id
            WHERE oi.id = $1
            FOR UPDATE OF o
            "#,
        )
        .bind(req.source_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let AllocOrderItemRow {
            item_status,
            delivered_at: item_delivered_at,
            description: item_desc,
            wip_tailoring_cost_dzd: wip_cost,
        } = row_opt.ok_or_else(|| AppError::NotFound("بند الطلب غير موجود".to_string()))?;

        // Check not already allocated
        let already_alloc: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM tailor_work_allocations WHERE order_item_id = $1)",
        )
        .bind(req.source_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        if already_alloc {
            return Err(AppError::Conflict {
                code: "WORK_ALREADY_ALLOCATED",
                message: "تم توزيع عمل الخياطة لهذا البند مسبقاً".to_string(),
                retry_after_secs: None,
            });
        }

        let pool_amt_opt: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT amount_dzd
            FROM tailor_ledger_entries
            WHERE tailor_id = $1 AND order_item_id = $2 AND entry_type = 'ORDER_ACCRUAL' AND amount_dzd > 0
            LIMIT 1
            "#,
        )
        .bind(pool_tailor_id)
        .bind(req.source_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let pool_amt = pool_amt_opt.ok_or_else(|| AppError::Unprocessable {
            code: "WORK_NOT_ACCRUED_YET",
            message: "لم يتم ترحيل خياطة هذا البند بعد (انقل القطعة أو الطلب إلى جاهز أو مسلّم أولاً)".to_string(),
        })?;

        // Determine exact offset account for Atelier Retained share based on per-item delivery/lifecycle state
        let (offset_acct, rm_adjust_id) = if item_delivered_at.is_some() {
            (coa::TAILORING_COGS, None)
        } else {
            match item_status {
                OrderItemStatus::Ready | OrderItemStatus::InAlteration => {
                    if wip_cost < pool_amt {
                        return Err(AppError::Internal(
                            "تعارض في رصيد خياطة قيد التسليم (WIP)".to_string(),
                        ));
                    }
                    (coa::WIP_TAILORING, None)
                }
                OrderItemStatus::Delivered => (coa::TAILORING_COGS, None),
                OrderItemStatus::Cancelled => {
                    // Check if converted into Ready-Made Abaya (Lock Level 3)
                    let rm_opt: Option<(Uuid, ReadyMadeStatus)> = sqlx::query_as(
                        "SELECT id, status FROM ready_made_abayas WHERE source_order_item_id = $1 FOR UPDATE",
                    )
                    .bind(req.source_id)
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(AppError::from_db_err)?;

                    match rm_opt {
                        Some((rm_id, ReadyMadeStatus::InStock)) => {
                            (coa::READY_MADE_INVENTORY, Some(rm_id))
                        }
                        Some((_rm_id, ReadyMadeStatus::Sold)) => (coa::READY_MADE_COGS, None),
                        Some((_rm_id, ReadyMadeStatus::Damaged)) => {
                            (coa::DAMAGED_READY_MADE_LOSS, None)
                        }
                        None => (coa::SPOILED_CUT_FABRIC_LOSS, None),
                    }
                }
                OrderItemStatus::InProgress => {
                    return Err(AppError::Unprocessable {
                        code: "ORDER_NOT_READY",
                        message: "هذه القطعة ما زالت قيد التنفيذ ولم تُجهّز بعد".to_string(),
                    });
                }
            }
        };

        (
            pool_amt,
            item_desc,
            offset_acct,
            Some(req.source_id),
            None,
            rm_adjust_id,
        )
    } else {
        // READY_MADE (Lock Level 3)
        let rm_opt: Option<(String, ReadyMadeStatus)> = sqlx::query_as(
            "SELECT title, status FROM ready_made_abayas WHERE id = $1 FOR UPDATE",
        )
        .bind(req.source_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let (rm_title, rm_status) =
            rm_opt.ok_or_else(|| AppError::NotFound("العباية الجاهزة غير موجودة".to_string()))?;

        let already_alloc: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM tailor_work_allocations WHERE ready_made_abaya_id = $1)",
        )
        .bind(req.source_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
        if already_alloc {
            return Err(AppError::Conflict {
                code: "WORK_ALREADY_ALLOCATED",
                message: "تم توزيع عمل الخياطة لهذه العباية الجاهزة مسبقاً".to_string(),
                retry_after_secs: None,
            });
        }

        let pool_amt_opt: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT amount_dzd
            FROM tailor_ledger_entries
            WHERE tailor_id = $1 AND ready_made_abaya_id = $2 AND entry_type = 'READY_MADE_ACCRUAL' AND amount_dzd > 0
            LIMIT 1
            "#,
        )
        .bind(pool_tailor_id)
        .bind(req.source_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let pool_amt = pool_amt_opt.ok_or_else(|| AppError::Unprocessable {
            code: "READY_MADE_NO_TAILORING_POOL",
            message: "لا يوجد مبلغ خياطة غير موزّع لهذه العباية الجاهزة".to_string(),
        })?;

        let (offset_acct, rm_adjust_id) = match rm_status {
            ReadyMadeStatus::InStock => (coa::READY_MADE_INVENTORY, Some(req.source_id)),
            ReadyMadeStatus::Sold => (coa::READY_MADE_COGS, None),
            ReadyMadeStatus::Damaged => (coa::DAMAGED_READY_MADE_LOSS, None),
        };

        (
            pool_amt,
            rm_title,
            offset_acct,
            None,
            Some(req.source_id),
            rm_adjust_id,
        )
    };

    // Global Lock Level 6: lock UNIFIED_POOL + all target tailors in deterministic ascending UUID order
    let mut tailor_ids_to_lock: Vec<Uuid> = Vec::with_capacity(req.lines.len() + 1);
    tailor_ids_to_lock.push(pool_tailor_id);
    for l in &req.lines {
        tailor_ids_to_lock.push(l.tailor_id);
    }
    lock_tailors_asc(tx, &tailor_ids_to_lock).await?;

    // Verify UNIFIED_POOL has enough balance to release (protects against prior manual pool payouts)
    let pool_current_balance: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
    )
    .bind(pool_tailor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if pool_current_balance < pool_amount_dzd {
        return Err(AppError::Unprocessable {
            code: "POOL_BALANCE_INSUFFICIENT",
            message: format!(
                "رصيد صندوق الخياطة الموحد ({pool_current_balance} دج) أقل من قيمة العمل ({pool_amount_dzd} دج) بسبب صرف مسبق من المجمع"
            ),
        });
    }

    // Validate each assigned tailor and compute GL splits across 1150 (Advances) & 2200 (Payable)
    struct ResolvedAllocLine {
        tailor_id: Uuid,
        comp_type: TailorCompType,
        payable_dzd: i64,
        productivity_dzd: i64,
        role_note: Option<String>,
    }

    let mut resolved = Vec::with_capacity(req.lines.len());
    let mut piece_rate_total: i64 = 0;
    let mut total_cr_1150: i64 = 0;
    let mut total_cr_2200: i64 = 0;

    for line in &req.lines {
        let row_opt: Option<(String, TailorCompType, bool, bool)> = sqlx::query_as(
            "SELECT full_name, compensation_type, is_default_pool, is_active FROM tailors WHERE id = $1",
        )
        .bind(line.tailor_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        let (t_name, comp_type, is_pool, is_active) = row_opt.ok_or_else(|| {
            AppError::NotFound(format!("الخياط غير موجود: {}", line.tailor_id))
        })?;

        if is_pool || !is_active {
            return Err(AppError::validation(format!(
                "لا يمكن التوزيع على الخياط «{t_name}» لأنه غير نشط أو حساب مجمع"
            )));
        }

        let pay_amt = line.payable_amount_dzd.as_i64();
        let prod_val = match comp_type {
            TailorCompType::PieceRate => {
                if pay_amt <= 0 {
                    return Err(AppError::validation(format!(
                        "يجب تحديد مبلغ أكبر من الصفر للخياط بالقطعة «{t_name}»"
                    )));
                }
                line.productivity_value_dzd
                    .map(|v| v.as_i64())
                    .unwrap_or(pay_amt)
            }
            TailorCompType::MonthlySalary => {
                if pay_amt != 0 {
                    return Err(AppError::validation(format!(
                        "الخياط الشهري «{t_name}» له راتب شهري ثابت ولا يُضاف مبلغ بالقطعة لرصيده (اجعل الحصة المدفوعة 0)"
                    )));
                }
                line.productivity_value_dzd.map(|v| v.as_i64()).unwrap_or(0)
            }
            TailorCompType::UnifiedPool => {
                return Err(AppError::validation("لا يمكن التوزيع على الحساب الموحد"));
            }
        };

        if pay_amt > 0 {
            piece_rate_total = piece_rate_total
                .checked_add(pay_amt)
                .ok_or_else(|| AppError::validation("Overflow في مجموع حصص الخياطين"))?;

            let curr_net: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
            )
            .bind(line.tailor_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;

            let (cr_1150, cr_2200) = split_tailor_increase(curr_net, pay_amt);
            total_cr_1150 += cr_1150;
            total_cr_2200 += cr_2200;
        }

        resolved.push(ResolvedAllocLine {
            tailor_id: line.tailor_id,
            comp_type,
            payable_dzd: pay_amt,
            productivity_dzd: prod_val,
            role_note: line
                .role_note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
        });
    }

    if piece_rate_total > pool_amount_dzd {
        return Err(AppError::validation(format!(
            "مجموع حصص الخياطين ({piece_rate_total} دج) يتجاوز إجمالي حق الخياطة للقطعة ({pool_amount_dzd} دج)"
        )));
    }

    let atelier_retained = pool_amount_dzd - piece_rate_total;
    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    // Post balanced Journal Entry:
    // Dr 2200 TAILOR_PAYABLE = pool_amount_dzd (clears UNIFIED_POOL)
    // Cr 1150 TAILOR_ADVANCES = total_cr_1150 (auto-nets advances on piece-rate tailors)
    // Cr 2200 TAILOR_PAYABLE  = total_cr_2200 (adds payable to piece-rate tailors)
    // Cr offset_account       = atelier_retained (reduces WIP/COGS/Inventory -> Atelier Margin!)
    let je_id = JournalEntryBuilder::new(
        JournalEventType::TailorWorkAllocated,
        format!(
            "توزيع خياطة «{item_desc}»: للخياطين {piece_rate_total} دج / لورشة الخياطة {atelier_retained} دج"
        ),
        &source_type,
        Some(req.source_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::TAILOR_PAYABLE, pool_amount_dzd, Some("إخراج من مجمع الخياطة"))
    .credit(coa::TAILOR_ADVANCES, total_cr_1150, Some("تسوية سلفة خياط تلقائياً"))
    .credit(coa::TAILOR_PAYABLE, total_cr_2200, Some("استحقاق خياط بالقطعة"))
    .credit(offset_account, atelier_retained, Some("فائض ورشة الخياطة (كاس لاتولي)"))
    .post(tx)
    .await?;

    // Apply sub-ledger adjustments for WIP Tailoring (1235) or IN_STOCK Ready-Made (1220)
    if atelier_retained > 0 {
        if offset_account == coa::WIP_TAILORING {
            sqlx::query(
                "UPDATE order_items SET wip_tailoring_cost_dzd = wip_tailoring_cost_dzd - $2 WHERE id = $1",
            )
            .bind(req.source_id)
            .bind(atelier_retained)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        } else if let Some(rm_id) = rm_to_adjust_id_opt {
            sqlx::query(
                "UPDATE ready_made_abayas SET atelier_retained_dzd = atelier_retained_dzd + $2 WHERE id = $1",
            )
            .bind(rm_id)
            .bind(atelier_retained)
            .execute(&mut **tx)
            .await
            .map_err(AppError::from_db_err)?;
        }
    }

    // Insert allocation header & lines
    let (alloc_id, created_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO tailor_work_allocations (
            source_type, order_item_id, ready_made_abaya_id,
            pool_amount_dzd, piece_rate_total_dzd, atelier_retained_dzd,
            credit_offset_account, notes, journal_entry_id, allocated_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id, created_at
        "#,
    )
    .bind(&source_type)
    .bind(order_item_id_opt)
    .bind(ready_made_id_opt)
    .bind(pool_amount_dzd)
    .bind(piece_rate_total)
    .bind(atelier_retained)
    .bind(if atelier_retained > 0 {
        Some(offset_account)
    } else {
        None
    })
    .bind(clean_notes)
    .bind(je_id)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    // Debit UNIFIED_POOL sub-ledger (-pool_amount_dzd)
    sqlx::query(
        r#"
        INSERT INTO tailor_ledger_entries (
            tailor_id, entry_type, amount_dzd, order_item_id, ready_made_abaya_id,
            journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(pool_tailor_id)
    .bind(TailorLedgerType::AllocationOut)
    .bind(-pool_amount_dzd)
    .bind(order_item_id_opt)
    .bind(ready_made_id_opt)
    .bind(je_id)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    for line in &resolved {
        sqlx::query(
            r#"
            INSERT INTO tailor_work_allocation_lines (
                allocation_id, tailor_id, compensation_type_snapshot,
                payable_amount_dzd, productivity_value_dzd, role_note
            ) VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(alloc_id)
        .bind(line.tailor_id)
        .bind(line.comp_type)
        .bind(line.payable_dzd)
        .bind(line.productivity_dzd)
        .bind(line.role_note.as_deref())
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if line.payable_dzd > 0 {
            sqlx::query(
                r#"
                INSERT INTO tailor_ledger_entries (
                    tailor_id, entry_type, amount_dzd, order_item_id, ready_made_abaya_id,
                    journal_entry_id, created_by_user_id
                ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
            )
            .bind(line.tailor_id)
            .bind(TailorLedgerType::AllocationIn)
            .bind(line.payable_dzd)
            .bind(order_item_id_opt)
            .bind(ready_made_id_opt)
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
        "TAILOR_WORK_ALLOCATED",
        "TAILOR_ALLOCATION",
        Some(alloc_id),
        clean_notes,
        None,
        Some(serde_json::json!({
            "source_type": source_type,
            "source_id": req.source_id,
            "pool_amount_dzd": pool_amount_dzd,
            "piece_rate_total_dzd": piece_rate_total,
            "atelier_retained_dzd": atelier_retained
        })),
    )
    .await?;

    Ok(TailorWorkAllocationDto {
        id: alloc_id,
        source_type,
        source_id: req.source_id,
        pool_amount_dzd,
        piece_rate_total_dzd: piece_rate_total,
        atelier_retained_dzd: atelier_retained,
        journal_entry_id: je_id,
        created_at,
    })
}

/// Issues a cash advance (`سلفة / تسبيق`) from Cashbox (`1010`) to a specific tailor.
/// Allowed for BOTH Admin and Worker (Worker is subject to `max_worker_tailor_advance_dzd` cap).
/// Automatically draws down positive payable (`2200`) first and records any excess in `1150 TAILOR_ADVANCES`.
pub async fn create_tailor_advance_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    tailor_id: Uuid,
    req: &TailorAdvanceRequest,
) -> Result<TailorAdvanceDto, AppError> {
    let amount = req.amount_dzd.as_i64();

    if actor_role == UserRole::Worker {
        let cap_opt: Option<i64> = sqlx::query_scalar(
            "SELECT max_worker_tailor_advance_dzd FROM shop_settings WHERE id = 1",
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

        if let Some(cap) = cap_opt
            && amount > cap
        {
            return Err(AppError::Unprocessable {
                code: "WORKER_ADVANCE_LIMIT_EXCEEDED",
                message: format!(
                    "قيمة السلفة ({amount} دج) تتجاوز الحد الأقصى المسموح للعامل ({cap} دج)؛ اطلب من المدير تسجيلها"
                ),
            });
        }
    }

    // Global Lock Order Level 6: lock tailor row FOR UPDATE
    lock_tailors_asc(tx, &[tailor_id]).await?;

    let row_opt: Option<(String, bool, bool)> = sqlx::query_as(
        "SELECT full_name, is_default_pool, is_active FROM tailors WHERE id = $1",
    )
    .bind(tailor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (tailor_name, is_pool, is_active) =
        row_opt.ok_or_else(|| AppError::NotFound("الخياط غير موجود".to_string()))?;

    if is_pool || !is_active {
        return Err(AppError::validation(
            "لا يمكن صرف سلفة إلا لخياط محدد ونشط",
        ));
    }

    let current_net: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
    )
    .bind(tailor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (debit_2200, debit_1150) = split_tailor_decrease(current_net, amount);

    // Global Lock Order Level 7: advisory(1010) LAST
    lock_cashbox_advisory(tx).await?;

    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let je_id = JournalEntryBuilder::new(
        JournalEventType::TailorAdvance,
        format!("سلفة/تسبيق للخياط {tailor_name} ({amount} دج)"),
        "TAILOR_ADVANCE",
        Some(tailor_id),
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::TAILOR_PAYABLE, debit_2200, clean_notes)
    .debit(coa::TAILOR_ADVANCES, debit_1150, clean_notes)
    .credit(coa::CASHBOX, amount, None)
    .post(tx)
    .await?;

    let (payout_id, created_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO tailor_payouts (tailor_id, payout_kind, amount_dzd, notes, journal_entry_id, paid_by_user_id)
        VALUES ($1, 'ADVANCE', $2, $3, $4, $5)
        RETURNING id, created_at
        "#,
    )
    .bind(tailor_id)
    .bind(amount)
    .bind(clean_notes)
    .bind(je_id)
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO tailor_ledger_entries (
            tailor_id, entry_type, amount_dzd, tailor_payout_id, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(tailor_id)
    .bind(TailorLedgerType::Advance)
    .bind(-amount)
    .bind(payout_id)
    .bind(je_id)
    .bind(actor_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let given_by_name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(actor_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;

    record_audit_log(
        tx,
        Some(actor_user_id),
        "TAILOR_ADVANCE_GIVEN",
        "TAILOR_PAYOUT",
        Some(payout_id),
        clean_notes,
        Some(serde_json::json!({ "tailor_id": tailor_id, "previous_net_dzd": current_net })),
        Some(serde_json::json!({
            "amount_dzd": amount,
            "debit_2200_dzd": debit_2200,
            "debit_1150_dzd": debit_1150,
            "new_net_dzd": current_net - amount
        })),
    )
    .await?;

    Ok(TailorAdvanceDto {
        id: payout_id,
        tailor_id,
        tailor_name,
        amount_dzd: amount,
        notes: clean_notes.map(ToString::to_string),
        given_by_name,
        created_at,
    })
}

/// Posts a monthly salary accrual (`Dr 5110 MONTHLY_TAILOR_SALARIES`) for a `MONTHLY_SALARY` tailor.
/// Automatically nets any active cash advances (`Cr 1150`) first, and adds the exact net remaining
/// amount to `Cr 2200 TAILOR_PAYABLE`. Protected by `UNIQUE (tailor_id, salary_month)`.
pub async fn accrue_monthly_salary_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    tailor_id: Uuid,
    req: &AccrueMonthlySalaryRequest,
) -> Result<TailorMonthlySalaryDto, AppError> {
    let clean_month = req.salary_month.trim();
    if clean_month.len() != 7
        || clean_month.as_bytes()[4] != b'-'
        || !clean_month[..4].bytes().all(|b| b.is_ascii_digit())
        || !matches!(&clean_month[5..], "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12")
    {
        return Err(AppError::validation(
            "صيغة الشهر غير صالحة؛ يجب أن تكون YYYY-MM (مثلاً 2027-01)",
        ));
    }

    lock_tailors_asc(tx, &[tailor_id]).await?;

    let row_opt: Option<(String, TailorCompType, Option<i64>, bool)> = sqlx::query_as(
        "SELECT full_name, compensation_type, monthly_salary_dzd, is_active FROM tailors WHERE id = $1",
    )
    .bind(tailor_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (tailor_name, comp_type, default_salary, is_active) =
        row_opt.ok_or_else(|| AppError::NotFound("الخياط غير موجود".to_string()))?;

    if !is_active {
        return Err(AppError::validation("الخياط معطّل حالياً"));
    }
    if comp_type != TailorCompType::MonthlySalary {
        return Err(AppError::Unprocessable {
            code: "NOT_MONTHLY_TAILOR",
            message: format!("الخياط «{tailor_name}» يعمل بالقطعة وليس بالراتب الشهري"),
        });
    }

    let gross_salary = req
        .gross_salary_dzd
        .map(|v| v.as_i64())
        .or(default_salary)
        .ok_or_else(|| AppError::validation("لم يتم تحديد مبلغ الراتب الشهري"))?;

    let already_posted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM tailor_monthly_salaries WHERE tailor_id = $1 AND salary_month = $2)",
    )
    .bind(tailor_id)
    .bind(clean_month)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    if already_posted {
        return Err(AppError::Conflict {
            code: "SALARY_MONTH_ALREADY_POSTED",
            message: format!("تم اعتماد راتب شهر {clean_month} للخياط «{tailor_name}» مسبقاً"),
            retry_after_secs: None,
        });
    }

    let current_net: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_dzd), 0)::BIGINT FROM tailor_ledger_entries WHERE tailor_id = $1",
    )
    .bind(tailor_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let (credit_1150, credit_2200) = split_tailor_increase(current_net, gross_salary);
    let clean_notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let je_id = JournalEntryBuilder::new(
        JournalEventType::TailorSalaryAccrual,
        format!("راتب شهر {clean_month} للخياط {tailor_name} ({gross_salary} دج)"),
        "TAILOR_SALARY",
        Some(tailor_id),
        admin_user_id,
        Some(idempotency_key),
    )
    .debit(coa::MONTHLY_TAILOR_SALARIES, gross_salary, clean_notes)
    .credit(coa::TAILOR_ADVANCES, credit_1150, Some("خصم سلفيات الشهر تلقائياً"))
    .credit(coa::TAILOR_PAYABLE, credit_2200, Some("الباقي المستحق للدفع"))
    .post(tx)
    .await?;

    let (salary_id, created_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO tailor_monthly_salaries (
            tailor_id, salary_month, gross_salary_dzd, advances_offset_dzd,
            net_payable_added_dzd, notes, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, created_at
        "#,
    )
    .bind(tailor_id)
    .bind(clean_month)
    .bind(gross_salary)
    .bind(credit_1150)
    .bind(credit_2200)
    .bind(clean_notes)
    .bind(je_id)
    .bind(admin_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO tailor_ledger_entries (
            tailor_id, entry_type, amount_dzd, journal_entry_id, created_by_user_id
        ) VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(tailor_id)
    .bind(TailorLedgerType::MonthlySalaryAccrual)
    .bind(gross_salary)
    .bind(je_id)
    .bind(admin_user_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let new_net = current_net + gross_salary;

    record_audit_log(
        tx,
        Some(admin_user_id),
        "TAILOR_MONTHLY_SALARY_ACCRUED",
        "TAILOR_SALARY",
        Some(salary_id),
        clean_notes,
        Some(serde_json::json!({ "tailor_id": tailor_id, "previous_net_dzd": current_net })),
        Some(serde_json::json!({
            "salary_month": clean_month,
            "gross_salary_dzd": gross_salary,
            "advances_offset_dzd": credit_1150,
            "net_payable_added_dzd": credit_2200,
            "new_net_balance_dzd": new_net
        })),
    )
    .await?;

    Ok(TailorMonthlySalaryDto {
        id: salary_id,
        tailor_id,
        salary_month: clean_month.to_string(),
        gross_salary_dzd: gross_salary,
        advances_offset_dzd: credit_1150,
        net_payable_added_dzd: credit_2200,
        new_net_balance_dzd: new_net,
        notes: clean_notes.map(ToString::to_string),
        journal_entry_id: je_id,
        created_at,
    })
}

/// Admin: atomically allocates a uniform per-piece tailor split across 1..=100 unallocated work items
/// (e.g., all abayas produced in one Ready-Made batch). Fails atomically if any item is invalid or already allocated.
pub async fn bulk_allocate_tailor_work_tx(
    tx: &mut Transaction<'_, Postgres>,
    admin_user_id: Uuid,
    idempotency_key: Uuid,
    req: &BulkAllocateTailorWorkRequest,
) -> Result<BulkTailorWorkAllocationDto, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار قطعة واحدة على الأقل للتوزيع الجماعي",
        ));
    }
    if req.items.len() > 100 {
        return Err(AppError::validation(
            "لا يمكن توزيع أكثر من 100 قطعة في عملية واحدة",
        ));
    }
    if req.lines.is_empty() {
        return Err(AppError::validation(
            "يجب اختيار خياط واحد على الأقل للتوزيع الجماعي",
        ));
    }

    let mut seen_targets: HashSet<(String, Uuid)> = HashSet::with_capacity(req.items.len());
    let mut normalized_items: Vec<(String, Uuid)> = Vec::with_capacity(req.items.len());
    for item in &req.items {
        let st = item.source_type.trim().to_uppercase();
        if st != "ORDER_ITEM" && st != "READY_MADE" {
            return Err(AppError::validation(
                "نوع العمل يجب أن يكون ORDER_ITEM أو READY_MADE",
            ));
        }
        if !seen_targets.insert((st.clone(), item.source_id)) {
            return Err(AppError::validation(
                "تم تكرار نفس القطعة أكثر من مرة في التوزيع الجماعي",
            ));
        }
        normalized_items.push((st, item.source_id));
    }

    // Preserve Global Lock Order: Level 2 (orders / ORDER_ITEM) before Level 3 (ready_made_abayas / READY_MADE)
    normalized_items.sort_by_key(|(st, id)| (if st == "ORDER_ITEM" { 0u8 } else { 1u8 }, *id));

    let mut allocated_count: usize = 0;
    let mut total_pool_dzd: i64 = 0;
    let mut total_piece_rate_dzd: i64 = 0;
    let mut total_atelier_retained_dzd: i64 = 0;

    for (source_type, source_id) in normalized_items {
        let lines = req
            .lines
            .iter()
            .map(|l| crate::api::dto::tailors::AllocateWorkLineInput {
                tailor_id: l.tailor_id,
                payable_amount_dzd: l.payable_amount_dzd,
                productivity_value_dzd: l.productivity_value_dzd,
                role_note: l.role_note.clone(),
            })
            .collect();
        let single_req = AllocateTailorWorkRequest {
            source_type,
            source_id,
            lines,
            notes: req.notes.clone(),
        };
        let dto = allocate_tailor_work_tx(tx, admin_user_id, idempotency_key, &single_req).await?;
        allocated_count += 1;
        total_pool_dzd += dto.pool_amount_dzd;
        total_piece_rate_dzd += dto.piece_rate_total_dzd;
        total_atelier_retained_dzd += dto.atelier_retained_dzd;
    }

    record_audit_log(
        tx,
        Some(admin_user_id),
        "TAILOR_WORK_BULK_ALLOCATED",
        "TAILOR_WORK_ALLOCATION",
        None,
        req.notes.as_deref(),
        None,
        Some(serde_json::json!({
            "allocated_count": allocated_count,
            "total_pool_dzd": total_pool_dzd,
            "total_piece_rate_dzd": total_piece_rate_dzd,
            "total_atelier_retained_dzd": total_atelier_retained_dzd
        })),
    )
    .await?;

    Ok(BulkTailorWorkAllocationDto {
        allocated_count,
        total_pool_dzd,
        total_piece_rate_dzd,
        total_atelier_retained_dzd,
    })
}

#[derive(Debug, FromRow)]
struct WorkLineHistRow {
    allocation_id: Uuid,
    source_type: String,
    source_id: Uuid,
    work_category: String,
    title: String,
    pool_amount_dzd: i64,
    payable_amount_dzd: i64,
    productivity_value_dzd: i64,
    atelier_retained_dzd: i64,
    role_note: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct PayoutHistRow {
    id: Uuid,
    payout_kind: String,
    amount_dzd: i64,
    notes: Option<String>,
    paid_by_name: String,
    journal_entry_id: Uuid,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct SalaryHistRow {
    id: Uuid,
    tailor_id: Uuid,
    salary_month: String,
    gross_salary_dzd: i64,
    advances_offset_dzd: i64,
    net_payable_added_dzd: i64,
    notes: Option<String>,
    journal_entry_id: Uuid,
    created_at: DateTime<Utc>,
}

/// Returns the complete financial statement for one tailor (work done, advances, settlements, salaries).
pub async fn get_tailor_statement(
    pool: &PgPool,
    tailor_id: Uuid,
) -> Result<TailorStatementDto, AppError> {
    let summary_opt: Option<AdminTailorSummaryRow> = sqlx::query_as(
        r#"
        SELECT
            v.tailor_id, v.full_name, v.phone, v.compensation_type, v.monthly_salary_dzd,
            v.is_default_pool, v.is_active, v.total_accrued_dzd, v.total_paid_or_reversed_dzd,
            v.net_balance_dzd, v.current_payable_dzd, v.current_advance_dzd,
            COALESCE((SELECT COUNT(*) FROM tailor_work_allocation_lines WHERE tailor_id = v.tailor_id), 0)::BIGINT AS pieces_worked_count,
            COALESCE((SELECT SUM(GREATEST(payable_amount_dzd, productivity_value_dzd)) FROM tailor_work_allocation_lines WHERE tailor_id = v.tailor_id), 0)::BIGINT AS total_productivity_dzd
        FROM v_tailor_balances v
        WHERE v.tailor_id = $1
        "#,
    )
    .bind(tailor_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let summary = summary_opt
        .ok_or_else(|| AppError::NotFound("الخياط غير موجود".to_string()))?;

    let work_rows: Vec<WorkLineHistRow> = sqlx::query_as(
        r#"
        SELECT
            a.id AS allocation_id,
            a.source_type,
            COALESCE(a.order_item_id, a.ready_made_abaya_id) AS source_id,
            CASE
                WHEN a.source_type = 'READY_MADE' THEN 'READY_MADE'
                WHEN (SELECT oi.item_kind FROM order_items oi WHERE oi.id = a.order_item_id) = 'BRICOLE' THEN 'BRICOLE'
                ELSE 'TAILORING'
            END::TEXT AS work_category,
            COALESCE(
                (SELECT CONCAT('طلب #', o.order_number, ' — ', oi.description)
                 FROM order_items oi JOIN orders o ON o.id = oi.order_id
                 WHERE oi.id = a.order_item_id),
                (SELECT CONCAT('جاهز — ', rm.title) FROM ready_made_abayas rm WHERE rm.id = a.ready_made_abaya_id),
                'عمل خياطة'
            ) AS title,
            a.pool_amount_dzd,
            l.payable_amount_dzd,
            l.productivity_value_dzd,
            a.atelier_retained_dzd,
            l.role_note,
            l.created_at
        FROM tailor_work_allocation_lines l
        JOIN tailor_work_allocations a ON a.id = l.allocation_id
        WHERE l.tailor_id = $1
        ORDER BY l.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(tailor_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let payout_rows: Vec<PayoutHistRow> = sqlx::query_as(
        r#"
        SELECT
            p.id, p.payout_kind, p.amount_dzd, p.notes,
            u.full_name AS paid_by_name, p.journal_entry_id, p.created_at
        FROM tailor_payouts p
        JOIN users u ON u.id = p.paid_by_user_id
        WHERE p.tailor_id = $1
        ORDER BY p.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(tailor_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let salary_rows: Vec<SalaryHistRow> = sqlx::query_as(
        r#"
        SELECT
            id, tailor_id, salary_month, gross_salary_dzd,
            advances_offset_dzd, net_payable_added_dzd, notes, journal_entry_id, created_at
        FROM tailor_monthly_salaries
        WHERE tailor_id = $1
        ORDER BY salary_month DESC
        LIMIT 36
        "#,
    )
    .bind(tailor_id)
    .fetch_all(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let net_now = summary.net_balance_dzd;
    Ok(TailorStatementDto {
        tailor: AdminTailorSummaryDto::from(summary),
        work_lines: work_rows
            .into_iter()
            .map(|r| TailorWorkLineHistoryDto {
                allocation_id: r.allocation_id,
                source_type: r.source_type,
                source_id: r.source_id,
                work_category: r.work_category,
                title: r.title,
                pool_amount_dzd: r.pool_amount_dzd,
                payable_amount_dzd: r.payable_amount_dzd,
                productivity_value_dzd: r.productivity_value_dzd,
                atelier_retained_dzd: r.atelier_retained_dzd,
                role_note: r.role_note,
                created_at: r.created_at,
            })
            .collect(),
        payouts_and_advances: payout_rows
            .into_iter()
            .map(|r| TailorPayoutHistoryDto {
                id: r.id,
                payout_kind: r.payout_kind,
                amount_dzd: r.amount_dzd,
                notes: r.notes,
                paid_by_name: r.paid_by_name,
                journal_entry_id: r.journal_entry_id,
                created_at: r.created_at,
            })
            .collect(),
        monthly_salaries: salary_rows
            .into_iter()
            .map(|r| TailorMonthlySalaryDto {
                id: r.id,
                tailor_id: r.tailor_id,
                salary_month: r.salary_month,
                gross_salary_dzd: r.gross_salary_dzd,
                advances_offset_dzd: r.advances_offset_dzd,
                net_payable_added_dzd: r.net_payable_added_dzd,
                new_net_balance_dzd: net_now,
                notes: r.notes,
                journal_entry_id: r.journal_entry_id,
                created_at: r.created_at,
            })
            .collect(),
    })
}

#[derive(Debug, FromRow)]
struct AtelierCategoryBreakdownRow {
    tailoring_allocated_pool_dzd: i64,
    tailoring_atelier_retained_dzd: i64,
    tailoring_allocated_count: i64,
    bricole_allocated_pool_dzd: i64,
    bricole_atelier_retained_dzd: i64,
    bricole_allocated_count: i64,
    ready_made_allocated_pool_dzd: i64,
    ready_made_atelier_retained_dzd: i64,
    ready_made_allocated_count: i64,
}

/// Computes the Atelier P&L ("كاس وفائدة لاتولي") summary for Admin with isolated category breakdowns.
pub async fn get_atelier_summary(pool: &PgPool) -> Result<AtelierSummaryDto, AppError> {
    let unallocated_items_count: i64 = sqlx::query_scalar(
        r#"
        SELECT (
            (SELECT COUNT(*) FROM tailor_ledger_entries tle
             JOIN tailors t ON t.id = tle.tailor_id AND t.is_default_pool = TRUE
             WHERE tle.entry_type = 'ORDER_ACCRUAL' AND tle.amount_dzd > 0
               AND NOT EXISTS (SELECT 1 FROM tailor_work_allocations a WHERE a.order_item_id = tle.order_item_id))
            +
            (SELECT COUNT(*) FROM tailor_ledger_entries tle
             JOIN tailors t ON t.id = tle.tailor_id AND t.is_default_pool = TRUE
             WHERE tle.entry_type = 'READY_MADE_ACCRUAL' AND tle.amount_dzd > 0
               AND NOT EXISTS (SELECT 1 FROM tailor_work_allocations a WHERE a.ready_made_abaya_id = tle.ready_made_abaya_id))
        )::BIGINT
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let (unallocated_pool_dzd, named_tailors_payable_dzd, total_tailor_advances_dzd): (
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        r#"
        SELECT
            COALESCE(SUM(current_payable_dzd) FILTER (WHERE is_default_pool = TRUE), 0)::BIGINT,
            COALESCE(SUM(current_payable_dzd) FILTER (WHERE is_default_pool = FALSE), 0)::BIGINT,
            COALESCE(SUM(current_advance_dzd), 0)::BIGINT
        FROM v_tailor_balances
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let (total_allocated_pool_dzd, total_piece_rate_allocated_dzd, total_atelier_retained_dzd): (
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        r#"
        SELECT
            COALESCE(SUM(pool_amount_dzd), 0)::BIGINT,
            COALESCE(SUM(piece_rate_total_dzd), 0)::BIGINT,
            COALESCE(SUM(atelier_retained_dzd), 0)::BIGINT
        FROM tailor_work_allocations
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let breakdown: AtelierCategoryBreakdownRow = sqlx::query_as(
        r#"
        SELECT
            COALESCE(SUM(a.pool_amount_dzd) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND COALESCE(oi.item_kind::TEXT, '') <> 'BRICOLE'), 0)::BIGINT AS tailoring_allocated_pool_dzd,
            COALESCE(SUM(a.atelier_retained_dzd) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND COALESCE(oi.item_kind::TEXT, '') <> 'BRICOLE'), 0)::BIGINT AS tailoring_atelier_retained_dzd,
            COUNT(*) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND COALESCE(oi.item_kind::TEXT, '') <> 'BRICOLE')::BIGINT AS tailoring_allocated_count,
            COALESCE(SUM(a.pool_amount_dzd) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND oi.item_kind = 'BRICOLE'), 0)::BIGINT AS bricole_allocated_pool_dzd,
            COALESCE(SUM(a.atelier_retained_dzd) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND oi.item_kind = 'BRICOLE'), 0)::BIGINT AS bricole_atelier_retained_dzd,
            COUNT(*) FILTER (WHERE a.source_type = 'ORDER_ITEM' AND oi.item_kind = 'BRICOLE')::BIGINT AS bricole_allocated_count,
            COALESCE(SUM(a.pool_amount_dzd) FILTER (WHERE a.source_type = 'READY_MADE'), 0)::BIGINT AS ready_made_allocated_pool_dzd,
            COALESCE(SUM(a.atelier_retained_dzd) FILTER (WHERE a.source_type = 'READY_MADE'), 0)::BIGINT AS ready_made_atelier_retained_dzd,
            COUNT(*) FILTER (WHERE a.source_type = 'READY_MADE')::BIGINT AS ready_made_allocated_count
        FROM tailor_work_allocations a
        LEFT JOIN order_items oi ON oi.id = a.order_item_id
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let open_ready_made_batches_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM ready_made_batches WHERE status = 'OPEN'",
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let wip_ready_made_fabric_dzd: i64 = sqlx::query_scalar(
        "SELECT COALESCE(balance_dzd, 0)::BIGINT FROM v_account_balances WHERE code = 1232",
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let total_monthly_salaries_dzd: i64 = sqlx::query_scalar(
        "SELECT COALESCE(balance_dzd, 0)::BIGINT FROM v_account_balances WHERE code = 5110",
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::from_db_err)?;

    let atelier_net_profit_dzd = total_atelier_retained_dzd - total_monthly_salaries_dzd;

    Ok(AtelierSummaryDto {
        unallocated_pool_dzd,
        unallocated_items_count,
        total_allocated_pool_dzd,
        total_piece_rate_allocated_dzd,
        total_atelier_retained_dzd,
        total_monthly_salaries_dzd,
        atelier_net_profit_dzd,
        named_tailors_payable_dzd,
        total_tailor_advances_dzd,
        tailoring_allocated_pool_dzd: breakdown.tailoring_allocated_pool_dzd,
        tailoring_atelier_retained_dzd: breakdown.tailoring_atelier_retained_dzd,
        tailoring_allocated_count: breakdown.tailoring_allocated_count,
        bricole_allocated_pool_dzd: breakdown.bricole_allocated_pool_dzd,
        bricole_atelier_retained_dzd: breakdown.bricole_atelier_retained_dzd,
        bricole_allocated_count: breakdown.bricole_allocated_count,
        ready_made_allocated_pool_dzd: breakdown.ready_made_allocated_pool_dzd,
        ready_made_atelier_retained_dzd: breakdown.ready_made_atelier_retained_dzd,
        ready_made_allocated_count: breakdown.ready_made_allocated_count,
        open_ready_made_batches_count,
        wip_ready_made_fabric_dzd,
    })
}
