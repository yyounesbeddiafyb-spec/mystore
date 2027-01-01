use chrono::{DateTime, Utc};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::api::dto::{
    admin::AdminFabricSaleDto, common::CreateFabricSaleRequest, worker::WorkerFabricSaleDto,
};
use crate::db::{
    audit::record_audit_log,
    locking::{lock_and_deduct_fabrics_mwac, record_deducted_fabric_movements},
};
use crate::domain::{
    measurements::PositiveCm,
    money::{BasisPoints, NonNegativeDzd},
    pricing::calc_max_worker_concession_dzd,
    roles::{DebtSourceType, DebtStatus, FabricMovementType, JournalEventType, PaymentKind, UserRole},
};
use crate::error::AppError;
use crate::ledger::{JournalEntryBuilder, coa};
use crate::services::find_or_create_customer;

pub struct FabricSaleResult {
    pub id: Uuid,
    pub sale_number: i64,
    pub customer_id: Option<Uuid>,
    pub fabric_cost_total_dzd: i64,
    pub gross_sale_total_dzd: i64,
    pub discount_dzd: i64,
    pub discount_reason: Option<String>,
    pub net_sale_total_dzd: i64,
    pub cash_paid_dzd: i64,
    pub debt_created_dzd: i64,
    pub created_at: DateTime<Utc>,
}

impl FabricSaleResult {
    pub fn into_worker_dto(self) -> WorkerFabricSaleDto {
        WorkerFabricSaleDto {
            id: self.id,
            sale_number: self.sale_number,
            customer_id: self.customer_id,
            gross_sale_total_dzd: self.gross_sale_total_dzd,
            discount_dzd: self.discount_dzd,
            net_sale_total_dzd: self.net_sale_total_dzd,
            cash_paid_dzd: self.cash_paid_dzd,
            debt_created_dzd: self.debt_created_dzd,
            created_at: self.created_at,
        }
    }

    pub fn into_admin_dto(self) -> AdminFabricSaleDto {
        AdminFabricSaleDto {
            id: self.id,
            sale_number: self.sale_number,
            customer_id: self.customer_id,
            fabric_cost_total_dzd: self.fabric_cost_total_dzd,
            gross_sale_total_dzd: self.gross_sale_total_dzd,
            discount_dzd: self.discount_dzd,
            discount_reason: self.discount_reason,
            net_sale_total_dzd: self.net_sale_total_dzd,
            cash_paid_dzd: self.cash_paid_dzd,
            debt_created_dzd: self.debt_created_dzd,
            realized_profit_dzd: self.net_sale_total_dzd - self.fabric_cost_total_dzd,
            created_at: self.created_at,
        }
    }
}

/// Case 5 (`FABRIC_SALE`): Multi-fabric direct sale with deterministic server-side pricing,
/// Zero-Drift MWAC deduction, explicit audited discount (no silent `agreed_total_dzd`), and optional credit.
pub async fn create_fabric_sale_tx(
    tx: &mut Transaction<'_, Postgres>,
    actor_user_id: Uuid,
    actor_role: UserRole,
    idempotency_key: Uuid,
    req: &CreateFabricSaleRequest,
) -> Result<FabricSaleResult, AppError> {
    if req.items.is_empty() {
        return Err(AppError::validation("يجب اختيار قماش واحد على الأقل للبيع"));
    }

    let (allow_credit, max_concession_bps): (bool, Option<i32>) = sqlx::query_as(
        "SELECT allow_credit_on_fabric_sale, max_worker_concession_bps FROM shop_settings WHERE id = 1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    let debt = req.debt_created_dzd.as_i64();
    if debt > 0 && !allow_credit {
        return Err(AppError::Unprocessable {
            code: "CREDIT_NOT_ALLOWED",
            message: "البيع بالكريدي غير مفعّل لمبيعات القماش المباشرة في إعدادات المحل".to_string(),
        });
    }

    let customer_id = if debt > 0 {
        let name = req.customer_name.as_deref().ok_or_else(|| {
            AppError::validation("اسم الزبون إجباري عند تسجيل دين (كريدي)")
        })?;
        let (cid, _, _) = find_or_create_customer(tx, name, req.customer_phone.as_deref()).await?;
        Some(cid)
    } else if let Some(name) = req.customer_name.as_deref().filter(|s| !s.trim().is_empty()) {
        let (cid, _, _) = find_or_create_customer(tx, name, req.customer_phone.as_deref()).await?;
        Some(cid)
    } else {
        None
    };

    // Global Lock Order: fabrics (sorted ascending)
    let demands: Vec<(Uuid, PositiveCm)> = req
        .items
        .iter()
        .map(|i| (i.fabric_id, i.length_cm))
        .collect();
    let deducted = lock_and_deduct_fabrics_mwac(tx, &demands).await?;

    let mut gross_sale: i64 = 0;
    let mut total_cogs: i64 = 0;
    for d in &deducted {
        gross_sale = gross_sale
            .checked_add(d.fabric_sale_total_dzd.as_i64())
            .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى لإجمالي البيع"))?;
        total_cogs = total_cogs
            .checked_add(d.fabric_cogs_dzd.as_i64())
            .ok_or_else(|| AppError::validation("تجاوز الحد الأقصى للتكلفة"))?;
    }

    if gross_sale <= 0 {
        return Err(AppError::validation("إجمالي بيع القماش يجب أن يكون أكبر من الصفر"));
    }

    let discount = req.discount_dzd.as_i64();
    if discount > gross_sale {
        return Err(AppError::validation("التخفيض لا يمكن أن يتجاوز سعر القماش الإجمالي"));
    }
    let clean_reason = req
        .discount_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if discount > 0 {
        if clean_reason.as_deref().map(|s| s.chars().count()).unwrap_or(0) < 3 {
            return Err(AppError::validation("سبب التخفيض إجباري (3 أحرف على الأقل)"));
        }
        if actor_role == UserRole::Worker
            && let Some(cap_bps) = max_concession_bps
        {
            let max_allowed = calc_max_worker_concession_dzd(
                NonNegativeDzd::new(gross_sale).map_err(AppError::validation)?,
                BasisPoints::new(cap_bps).map_err(AppError::validation)?,
            )
            .map_err(AppError::validation)?
            .as_i64();
            if discount > max_allowed {
                return Err(AppError::Unprocessable {
                    code: "CONCESSION_LIMIT_EXCEEDED",
                    message: format!(
                        "التخفيض المطلوب ({discount} دج) يتجاوز الحد الأقصى المسموح للعامل ({max_allowed} دج)"
                    ),
                });
            }
        }
    }

    let net_sale = gross_sale - discount;
    let cash_paid = req.cash_paid_dzd.as_i64();
    if cash_paid + debt != net_sale {
        return Err(AppError::validation(format!(
            "مجموع المقبوض ({cash_paid}) + الدين ({debt}) يجب أن يساوي الصافي ({net_sale} دج)"
        )));
    }

    // Balanced double-entry journal posting
    let je_id = JournalEntryBuilder::new(
        JournalEventType::FabricSale,
        format!("بيع قماش مباشر ({} صنف)", deducted.len()),
        "FABRIC_SALE",
        None,
        actor_user_id,
        Some(idempotency_key),
    )
    .debit(coa::CASHBOX, cash_paid, None)
    .debit(coa::ACCOUNTS_RECEIVABLE, debt, None)
    .debit(coa::SALES_CONCESSIONS, discount, clean_reason.as_deref())
    .credit(coa::DIRECT_FABRIC_SALES_REV, gross_sale, None)
    .debit(coa::FABRIC_COGS, total_cogs, None)
    .credit(coa::FABRIC_INVENTORY, total_cogs, None)
    .post(tx)
    .await?;

    let (sale_id, sale_number, created_at): (Uuid, i64, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO fabric_sales (
            customer_id, fabric_cost_total_dzd, gross_sale_total_dzd,
            discount_dzd, discount_reason, discount_by_user_id,
            net_sale_total_dzd, cash_paid_dzd, debt_created_dzd,
            journal_entry_id, created_by_user_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING id, sale_number, created_at
        "#,
    )
    .bind(customer_id)
    .bind(total_cogs)
    .bind(gross_sale)
    .bind(discount)
    .bind(&clean_reason)
    .bind(if discount > 0 { Some(actor_user_id) } else { None })
    .bind(net_sale)
    .bind(cash_paid)
    .bind(debt)
    .bind(je_id)
    .bind(actor_user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from_db_err)?;

    for (idx, line) in deducted.iter().enumerate() {
        let item_index = i16::try_from(idx + 1).map_err(|_| AppError::validation("عدد البنود كبير جداً"))?;
        sqlx::query(
            r#"
            INSERT INTO fabric_sale_items (
                fabric_sale_id, item_index, fabric_id, fabric_name_snapshot,
                length_cm, purchase_price_snapshot_dzd, sale_price_snapshot_dzd,
                fabric_cost_total_dzd, line_sale_total_dzd
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(sale_id)
        .bind(item_index)
        .bind(line.fabric_id)
        .bind(&line.fabric_name)
        .bind(line.length_cm.as_i32())
        .bind(line.purchase_price_per_meter_dzd.as_i64())
        .bind(line.sale_price_per_meter_dzd.as_i64())
        .bind(line.fabric_cogs_dzd.as_i64())
        .bind(line.fabric_sale_total_dzd.as_i64())
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_deducted_fabric_movements(
        tx,
        &deducted,
        FabricMovementType::FabricSale,
        "FABRIC_SALE",
        Some(sale_id),
        je_id,
        actor_user_id,
    )
    .await?;

    if cash_paid > 0 {
        sqlx::query(
            r#"
            INSERT INTO payment_records (
                payment_kind, direction, amount_dzd, fabric_sale_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, 'IN', $2, $3, $4, $5)
            "#,
        )
        .bind(PaymentKind::FabricSalePayment)
        .bind(cash_paid)
        .bind(sale_id)
        .bind(je_id)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    if debt > 0
        && let Some(cid) = customer_id
    {
        sqlx::query(
            r#"
            INSERT INTO customer_debts (
                customer_id, source_type, source_id, original_amount_dzd, status, due_date, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(cid)
        .bind(DebtSourceType::FabricSale)
        .bind(sale_id)
        .bind(debt)
        .bind(DebtStatus::Open)
        .bind(req.debt_due_date)
        .bind(actor_user_id)
        .execute(&mut **tx)
        .await
        .map_err(AppError::from_db_err)?;
    }

    record_audit_log(
        tx,
        Some(actor_user_id),
        "FABRIC_SALE_CREATED",
        "FABRIC_SALE",
        Some(sale_id),
        clean_reason.as_deref(),
        None,
        Some(serde_json::json!({
            "sale_number": sale_number,
            "gross_sale_total_dzd": gross_sale,
            "discount_dzd": discount,
            "cash_paid_dzd": cash_paid,
            "debt_created_dzd": debt
        })),
    )
    .await?;

    Ok(FabricSaleResult {
        id: sale_id,
        sale_number,
        customer_id,
        fabric_cost_total_dzd: total_cogs,
        gross_sale_total_dzd: gross_sale,
        discount_dzd: discount,
        discount_reason: clean_reason,
        net_sale_total_dzd: net_sale,
        cash_paid_dzd: cash_paid,
        debt_created_dzd: debt,
        created_at,
    })
}
