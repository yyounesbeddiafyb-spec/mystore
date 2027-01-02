use mystore_server::db::locking::{
    fetch_accounting_integrity_checks, lock_and_add_fabric_mwac, lock_and_deduct_fabrics_mwac,
    lock_cashbox_advisory, record_deducted_fabric_movements,
};
use mystore_server::domain::measurements::PositiveCm;
use mystore_server::domain::money::{BasisPoints, NonNegativeDzd};
use mystore_server::domain::pricing::{
    TailoringCutRule, calc_fabric_amount_dzd, calc_mwac_deduction_dzd, split_tailoring_only_amount,
};
use mystore_server::domain::roles::{
    CancellationFabricAction, DebtSourceType, DebtStatus, ExpenseCategory, FabricMovementType,
    JournalEventType, OrderStatus, OrderType, PaymentKind, ReadyMadeStatus, ReconciliationStatus,
    TailorLedgerType, TailoringShareMode, UserRole,
};
use mystore_server::ledger::{JournalEntryBuilder, coa};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct DashboardSummary {
    cashbox_balance_dzd: i64,
    customer_debts_receivable_dzd: i64,
    fabric_inventory_value_dzd: i64,
    ready_made_inventory_value_dzd: i64,
    wip_fabric_value_dzd: i64,
    deferred_deposits_liability_dzd: i64,
    tailor_payable_liability_dzd: i64,
    owner_capital_dzd: i64,
    owner_draws_dzd: i64,
    true_net_profit_dzd: i64,
    balance_sheet_discrepancy_dzd: i64,
}

async fn assert_all_7_integrity_checks_zero(pool: &PgPool, step_label: &str) {
    let checks = fetch_accounting_integrity_checks(pool)
        .await
        .expect("fetch_accounting_integrity_checks failed");
    assert_eq!(checks.len(), 10, "Expected 10 accounting integrity checks");
    for check in checks {
        assert_eq!(
            check.discrepancy_dzd, 0,
            "Integrity check '{}' FAILED at [{}] with discrepancy {} DZD",
            check.check_name, step_label, check.discrepancy_dzd
        );
    }
}

async fn fetch_dashboard(pool: &PgPool) -> DashboardSummary {
    sqlx::query_as(
        r#"
        SELECT
            cashbox_balance_dzd,
            customer_debts_receivable_dzd,
            fabric_inventory_value_dzd,
            ready_made_inventory_value_dzd,
            wip_fabric_value_dzd,
            deferred_deposits_liability_dzd,
            tailor_payable_liability_dzd,
            owner_capital_dzd,
            owner_draws_dzd,
            true_net_profit_dzd,
            balance_sheet_discrepancy_dzd
        FROM v_financial_dashboard_summary
        "#,
    )
    .fetch_one(pool)
    .await
    .expect("dashboard summary query failed")
}

async fn seed_user(pool: &PgPool, username: &str, role: UserRole) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO users (username, full_name, password_hash, role)
        VALUES ($1, $2, 'argon2id$test_hash', $3)
        RETURNING id
        "#,
    )
    .bind(username)
    .bind(format!("User {username}"))
    .bind(role)
    .fetch_one(pool)
    .await
    .expect("seed user failed")
}

async fn get_default_tailor_id(pool: &PgPool) -> Uuid {
    sqlx::query_scalar("SELECT id FROM tailors WHERE is_default_pool = TRUE")
        .fetch_one(pool)
        .await
        .expect("default tailor pool missing")
}

#[sqlx::test(migrations = "./migrations")]
async fn sql_and_rust_math_exact_parity(pool: PgPool) {
    let fabric_cases = [
        (325_i32, 1600_i64),
        (150, 1001),
        (149, 1001),
        (250, 1350),
        (1, 50),
        (1, 49),
    ];
    for (cm, price) in fabric_cases {
        let sql_val: i64 = sqlx::query_scalar("SELECT calc_fabric_amount_dzd($1, $2)")
            .bind(i64::from(cm))
            .bind(price)
            .fetch_one(&pool)
            .await
            .unwrap();
        let rust_val = calc_fabric_amount_dzd(
            PositiveCm::new(cm).unwrap(),
            NonNegativeDzd::new(price).unwrap(),
        )
        .unwrap()
        .as_i64();
        assert_eq!(sql_val, rust_val, "Mismatch for cm={cm}, price={price}");
    }

    let mwac_cases = [
        (325_i64, 650_i64, 1001_i64),
        (325, 325, 500),
        (325, 3000, 33_000),
        (275, 1975, 21_725),
    ];
    for (qty, avail, val) in mwac_cases {
        let sql_val: i64 = sqlx::query_scalar("SELECT calc_mwac_deduction_dzd($1, $2, $3)")
            .bind(qty)
            .bind(avail)
            .bind(val)
            .fetch_one(&pool)
            .await
            .unwrap();
        let rust_val = calc_mwac_deduction_dzd(qty, avail, val).unwrap().as_i64();
        assert_eq!(sql_val, rust_val, "MWAC mismatch for ({qty}, {avail}, {val})");
    }

    for (amt, bps) in [(4500_i64, 2250_i32), (3700, 1550), (1000, 3333)] {
        let sql_val: i64 = sqlx::query_scalar("SELECT calc_bps_share_dzd($1, $2)")
            .bind(amt)
            .bind(bps)
            .fetch_one(&pool)
            .await
            .unwrap();
        let (rust_shop, _) = split_tailoring_only_amount(
            NonNegativeDzd::new(amt).unwrap(),
            TailoringCutRule::PercentageBps(BasisPoints::new(bps).unwrap()),
        )
        .unwrap();
        assert_eq!(sql_val, rust_shop.as_i64());
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn database_triggers_enforce_immutability_balance_and_non_negative_cashbox(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin_trig", UserRole::Admin).await;

    // 1. Seed 10,000 DZD opening balance
    let mut tx = pool.begin().await.unwrap();
    let entry_id = JournalEntryBuilder::new(
        JournalEventType::OpeningBalance,
        "Opening cash",
        "OPENING",
        None,
        admin_id,
        None,
    )
    .debit(coa::CASHBOX, 10_000, None)
    .credit(coa::OWNER_CAPITAL, 10_000, None)
    .post(&mut tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // 2. Append-only immutability: UPDATE and DELETE MUST fail on journal_entries & journal_lines
    let upd_err = sqlx::query("UPDATE journal_entries SET description = 'tampered' WHERE id = $1")
        .bind(entry_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        upd_err.to_string().contains("IMMUTABLE_LEDGER_VIOLATION"),
        "Expected IMMUTABLE_LEDGER_VIOLATION, got: {upd_err}"
    );

    let del_err = sqlx::query("DELETE FROM journal_lines WHERE journal_entry_id = $1")
        .bind(entry_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        del_err.to_string().contains("IMMUTABLE_LEDGER_VIOLATION"),
        "Expected IMMUTABLE_LEDGER_VIOLATION, got: {del_err}"
    );

    // 3. Deferred balance trigger: raw unbalanced SQL insert MUST fail at COMMIT
    let mut bad_tx = pool.begin().await.unwrap();
    let bad_entry_id: Uuid = sqlx::query_scalar(
        "INSERT INTO journal_entries (event_type, description, reference_type, created_by_user_id) VALUES ('OPERATING_EXPENSE', 'Bad', 'TEST', $1) RETURNING id",
    )
    .bind(admin_id)
    .fetch_one(&mut *bad_tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO journal_lines (journal_entry_id, account_code, debit_dzd, credit_dzd) VALUES ($1, 5100, 1000, 0), ($1, 1010, 0, 900)")
        .bind(bad_entry_id)
        .execute(&mut *bad_tx)
        .await
        .unwrap();
    let commit_err = bad_tx.commit().await.unwrap_err();
    assert!(
        commit_err.to_string().contains("UNBALANCED_JOURNAL_ENTRY"),
        "Expected UNBALANCED_JOURNAL_ENTRY, got: {commit_err}"
    );

    // 4. Negative cashbox trigger: spending 15,000 DZD out of 10,000 DZD MUST fail at COMMIT
    let mut over_tx = pool.begin().await.unwrap();
    let _ = JournalEntryBuilder::new(
        JournalEventType::OperatingExpense,
        "Overdraft attempt",
        "EXPENSE",
        None,
        admin_id,
        None,
    )
    .debit(coa::OPERATING_EXPENSES, 15_000, None)
    .credit(coa::CASHBOX, 15_000, None)
    .post(&mut over_tx)
    .await
    .unwrap();
    let cash_err = over_tx.commit().await.unwrap_err();
    assert!(
        cash_err.to_string().contains("NEGATIVE_CASHBOX_VIOLATION"),
        "Expected NEGATIVE_CASHBOX_VIOLATION, got: {cash_err}"
    );

    assert_all_7_integrity_checks_zero(&pool, "after trigger rejection tests").await;
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_cashbox_outflows_zero_deadlocks_and_zero_overdraft(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin_conc", UserRole::Admin).await;

    // Opening balance = 10,000 DZD. Launch 20 concurrent 1,000 DZD outflows.
    // Exactly 10 MUST succeed, 10 MUST fail with NEGATIVE_CASHBOX_VIOLATION, and 0 deadlocks (40P01)!
    let mut tx = pool.begin().await.unwrap();
    JournalEntryBuilder::new(
        JournalEventType::OpeningBalance,
        "Opening 10k",
        "OPENING",
        None,
        admin_id,
        None,
    )
    .debit(coa::CASHBOX, 10_000, None)
    .credit(coa::OWNER_CAPITAL, 10_000, None)
    .post(&mut tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let mut handles = Vec::new();
    for i in 0..20 {
        let pool_c = pool.clone();
        handles.push(tokio::spawn(async move {
            let mut t = pool_c.begin().await.unwrap();
            lock_cashbox_advisory(&mut t).await.unwrap();
            let entry_res = JournalEntryBuilder::new(
                JournalEventType::OperatingExpense,
                format!("Concurrent expense #{i}"),
                "EXPENSE",
                None,
                admin_id,
                None,
            )
            .debit(coa::OPERATING_EXPENSES, 1_000, None)
            .credit(coa::CASHBOX, 1_000, None)
            .post(&mut t)
            .await;
            match entry_res {
                Ok(_) => t.commit().await,
                Err(e) => Err(sqlx::Error::Protocol(e.to_string())),
            }
        }));
    }

    let mut succeeded = 0;
    let mut rejected_cashbox = 0;
    for h in handles {
        match h.await.unwrap() {
            Ok(()) => succeeded += 1,
            Err(e) => {
                let s = e.to_string();
                assert!(
                    !s.contains("deadlock detected") && !s.contains("40P01"),
                    "DEADLOCK DETECTED: {s}"
                );
                assert!(
                    s.contains("NEGATIVE_CASHBOX_VIOLATION"),
                    "Unexpected error: {s}"
                );
                rejected_cashbox += 1;
            }
        }
    }

    assert_eq!(succeeded, 10, "Exactly 10 outflows should succeed");
    assert_eq!(rejected_cashbox, 10, "Exactly 10 outflows should be rejected");

    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 0);
    assert_all_7_integrity_checks_zero(&pool, "after 20 concurrent cashbox outflows").await;
}

#[sqlx::test(migrations = "./migrations")]
async fn full_14_step_financial_proof_and_adversarial_edge_cases(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin_proof", UserRole::Admin).await;
    let worker_id = seed_user(&pool, "worker_proof", UserRole::Worker).await;
    let tailor_id = get_default_tailor_id(&pool).await;

    let customer_id: Uuid = sqlx::query_scalar(
        "INSERT INTO customers (full_name, phone) VALUES ('أمينة بن علي', '0550112233') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    // =========================================================================
    // STEP 0: Opening Balance = 100,000 DZD
    // =========================================================================
    let mut tx = pool.begin().await.unwrap();
    JournalEntryBuilder::new(
        JournalEventType::OpeningBalance,
        "الرصيد الافتتاحي",
        "OPENING_BALANCE",
        None,
        admin_id,
        None,
    )
    .debit(coa::CASHBOX, 100_000, None)
    .credit(coa::OWNER_CAPITAL, 100_000, None)
    .post(&mut tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_all_7_integrity_checks_zero(&pool, "Step 0: Opening").await;

    // =========================================================================
    // STEP 1 & 2: Create Fabric + Restock Batch 1 (2000cm @ 1000 = 20,000)
    //             + Restock Batch 2 (1000cm @ 1300 = 13,000) -> 3000cm / 33,000 (MWAC 1100/m)
    // =========================================================================
    let fabric_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO fabrics (sku, name, color, purchase_price_per_meter_dzd, sale_price_per_meter_dzd)
        VALUES ('CREPE-KR-BLK', 'كريب كوري', 'أسود', 1000, 1600)
        RETURNING id
        "#,
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    for (cm, unit_p, total_c) in [(2000_i64, 1000_i64, 20_000_i64), (1000, 1300, 13_000)] {
        let mut tx = pool.begin().await.unwrap();
        let (new_cm, new_val, _, new_avg) =
            lock_and_add_fabric_mwac(&mut tx, fabric_id, cm, total_c)
                .await
                .unwrap();
        lock_cashbox_advisory(&mut tx).await.unwrap();
        let je_id = JournalEntryBuilder::new(
            JournalEventType::FabricRestock,
            "تموين قماش كريب كوري",
            "FABRIC_RESTOCK",
            Some(fabric_id),
            admin_id,
            None,
        )
        .debit(coa::FABRIC_INVENTORY, total_c, None)
        .credit(coa::CASHBOX, total_c, None)
        .post(&mut tx)
        .await
        .unwrap();
        let restock_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO fabric_restocks (fabric_id, added_cm, unit_purchase_price_dzd, total_cost_dzd, journal_entry_id, created_by_user_id)
            VALUES ($1, $2, $3, $4, $5, $6) RETURNING id
            "#,
        )
        .bind(fabric_id)
        .bind(cm)
        .bind(unit_p)
        .bind(total_c)
        .bind(je_id)
        .bind(admin_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            r#"
            INSERT INTO fabric_movements (
                fabric_id, movement_type, delta_cm, balance_after_cm,
                cost_delta_dzd, value_after_dzd, unit_cost_snapshot_dzd,
                reference_type, reference_id, journal_entry_id, created_by_user_id
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'FABRIC_RESTOCK', $8, $9, $10)
            "#,
        )
        .bind(fabric_id)
        .bind(FabricMovementType::Restock)
        .bind(cm)
        .bind(new_cm)
        .bind(total_c)
        .bind(new_val)
        .bind(new_avg)
        .bind(restock_id)
        .bind(je_id)
        .bind(admin_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 67_000);
    assert_eq!(dash.fabric_inventory_value_dzd, 33_000);
    assert_eq!(dash.true_net_profit_dzd, 0);
    assert_all_7_integrity_checks_zero(&pool, "Step 2: MWAC Restocks").await;

    // =========================================================================
    // STEP 3: Case 5 — Direct Fabric Sale (325 cm @ 1600 = 5,200; COGS = 3,575; Profit = +1,625)
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        let deducted = lock_and_deduct_fabrics_mwac(
            &mut tx,
            &[(fabric_id, PositiveCm::new(325).unwrap())],
        )
        .await
        .unwrap();
        let line = &deducted[0];
        assert_eq!(line.fabric_sale_total_dzd.as_i64(), 5_200);
        assert_eq!(line.fabric_cogs_dzd.as_i64(), 3_575);

        let je_id = JournalEntryBuilder::new(
            JournalEventType::FabricSale,
            "بيع قماش مباشر 3.25م",
            "FABRIC_SALE",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 5_200, None)
        .credit(coa::DIRECT_FABRIC_SALES_REV, 5_200, None)
        .debit(coa::FABRIC_COGS, 3_575, None)
        .credit(coa::FABRIC_INVENTORY, 3_575, None)
        .post(&mut tx)
        .await
        .unwrap();

        let sale_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO fabric_sales (
                customer_id, fabric_cost_total_dzd, gross_sale_total_dzd,
                discount_dzd, net_sale_total_dzd, cash_paid_dzd, debt_created_dzd,
                journal_entry_id, created_by_user_id
            ) VALUES ($1, 3575, 5200, 0, 5200, 5200, 0, $2, $3) RETURNING id
            "#,
        )
        .bind(customer_id)
        .bind(je_id)
        .bind(worker_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            INSERT INTO fabric_sale_items (
                fabric_sale_id, item_index, fabric_id, fabric_name_snapshot,
                length_cm, purchase_price_snapshot_dzd, sale_price_snapshot_dzd,
                fabric_cost_total_dzd, line_sale_total_dzd
            ) VALUES ($1, 1, $2, $3, 325, 1100, 1600, 3575, 5200)
            "#,
        )
        .bind(sale_id)
        .bind(fabric_id)
        .bind(&line.fabric_name)
        .execute(&mut *tx)
        .await
        .unwrap();

        record_deducted_fabric_movements(
            &mut tx,
            &deducted,
            FabricMovementType::FabricSale,
            "FABRIC_SALE",
            Some(sale_id),
            je_id,
            worker_id,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 72_200);
    assert_eq!(dash.fabric_inventory_value_dzd, 29_425);
    assert_eq!(dash.true_net_profit_dzd, 1_625);
    assert_all_7_integrity_checks_zero(&pool, "Step 3: Direct Fabric Sale").await;

    // =========================================================================
    // STEP 4: Case 1 — Custom Order (2 abayas: 300cm + 350cm, tailoring 2000+2500=4500, deposit 5000)
    // =========================================================================
    let order1_id: Uuid;
    let item1_id: Uuid;
    let item2_id: Uuid;
    {
        let mut tx = pool.begin().await.unwrap();
        let deducted = lock_and_deduct_fabrics_mwac(
            &mut tx,
            &[
                (fabric_id, PositiveCm::new(300).unwrap()),
                (fabric_id, PositiveCm::new(350).unwrap()),
            ],
        )
        .await
        .unwrap();
        assert_eq!(deducted[0].fabric_sale_total_dzd.as_i64(), 4_800);
        assert_eq!(deducted[0].fabric_cogs_dzd.as_i64(), 3_300);
        assert_eq!(deducted[1].fabric_sale_total_dzd.as_i64(), 5_600);
        assert_eq!(deducted[1].fabric_cogs_dzd.as_i64(), 3_850);

        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderCreatedDeposit,
            "طلب تفصيل عبايتين + عربون 5000",
            "ORDER",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 5_000, None)
        .credit(coa::DEFERRED_DEPOSITS, 5_000, None)
        .debit(coa::WIP_FABRIC, 7_150, None)
        .credit(coa::FABRIC_INVENTORY, 7_150, None)
        .post(&mut tx)
        .await
        .unwrap();

        order1_id = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd,
                created_by_user_id
            ) VALUES ($1, $2, $3, 'أمينة بن علي', 10400, 4500, 14900, 0, 4500, 5000, 5000, $4)
            RETURNING id
            "#,
        )
        .bind(OrderType::CustomOrder)
        .bind(OrderStatus::InProgress)
        .bind(customer_id)
        .bind(worker_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        item1_id = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, description, fabric_id, fabric_name_snapshot,
                length_cm, fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 1, 'عباية 1', $2, 'كريب كوري', 300, 1100, 1600, 3300, 4800, $3, 2000, 0, 2000)
            RETURNING id
            "#,
        )
        .bind(order1_id)
        .bind(fabric_id)
        .bind(tailor_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        item2_id = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, description, fabric_id, fabric_name_snapshot,
                length_cm, fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 2, 'عباية 2', $2, 'كريب كوري', 350, 1100, 1600, 3850, 5600, $3, 2500, 0, 2500)
            RETURNING id
            "#,
        )
        .bind(order1_id)
        .bind(fabric_id)
        .bind(tailor_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        record_deducted_fabric_movements(
            &mut tx,
            &deducted,
            FabricMovementType::OrderAllocation,
            "ORDER",
            Some(order1_id),
            je_id,
            worker_id,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 77_200);
    assert_eq!(dash.fabric_inventory_value_dzd, 22_275);
    assert_eq!(dash.wip_fabric_value_dzd, 7_150);
    assert_eq!(dash.deferred_deposits_liability_dzd, 5_000);
    assert_eq!(dash.true_net_profit_dzd, 1_625);
    assert_all_7_integrity_checks_zero(&pool, "Step 4: Custom Order Created").await;

    // =========================================================================
    // STEP 5: Deliver Order #1 (Cash 7,000 + Concession 900 + Credit Debt 2,000)
    // =========================================================================
    let debt1_id: Uuid;
    {
        let mut tx = pool.begin().await.unwrap();
        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderDelivered,
            "تسليم الطلب #1",
            "ORDER",
            Some(order1_id),
            worker_id,
            None,
        )
        .debit(coa::DEFERRED_DEPOSITS, 5_000, None)
        .debit(coa::CASHBOX, 7_000, None)
        .debit(coa::SALES_CONCESSIONS, 900, Some("زبونة دائمة"))
        .debit(coa::ACCOUNTS_RECEIVABLE, 2_000, None)
        .credit(coa::CUSTOM_BRICOLE_FABRIC_REV, 10_400, None)
        .credit(coa::CUSTOM_BRICOLE_TAILORING_REV, 4_500, None)
        .debit(coa::FABRIC_COGS, 7_150, None)
        .credit(coa::WIP_FABRIC, 7_150, None)
        .debit(coa::TAILORING_COGS, 4_500, None)
        .credit(coa::TAILOR_PAYABLE, 4_500, None)
        .post(&mut tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            UPDATE orders
            SET status = 'DELIVERED',
                unapplied_deposit_dzd = 0,
                delivered_items_total_dzd = 14900,
                delivery_cash_paid_dzd = 7000,
                delivery_concession_dzd = 900,
                concession_by_user_id = $2,
                concession_at = NOW(),
                concession_reason = 'زبونة دائمة',
                debt_created_dzd = 2000,
                delivered_at = NOW(),
                delivered_by_user_id = $2,
                delivery_journal_entry_id = $3
            WHERE id = $1
            "#,
        )
        .bind(order1_id)
        .bind(worker_id)
        .bind(je_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            "UPDATE order_items SET item_status = 'DELIVERED', delivered_at = NOW(), delivered_by_user_id = $2, delivery_journal_entry_id = $3 WHERE order_id = $1",
        )
        .bind(order1_id)
        .bind(worker_id)
        .bind(je_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        debt1_id = sqlx::query_scalar(
            r#"
            INSERT INTO customer_debts (customer_id, source_type, source_id, original_amount_dzd, status, created_by_user_id)
            VALUES ($1, $2, $3, 2000, $4, $5) RETURNING id
            "#,
        )
        .bind(customer_id)
        .bind(DebtSourceType::Order)
        .bind(order1_id)
        .bind(DebtStatus::Open)
        .bind(worker_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        for (oid, share) in [(item1_id, 2000_i64), (item2_id, 2500_i64)] {
            sqlx::query(
                r#"
                INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id)
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(tailor_id)
            .bind(TailorLedgerType::OrderAccrual)
            .bind(share)
            .bind(oid)
            .bind(je_id)
            .bind(worker_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 84_200);
    assert_eq!(dash.customer_debts_receivable_dzd, 2_000);
    assert_eq!(dash.wip_fabric_value_dzd, 0);
    assert_eq!(dash.deferred_deposits_liability_dzd, 0);
    assert_eq!(dash.tailor_payable_liability_dzd, 4_500);
    assert_eq!(dash.true_net_profit_dzd, 3_975);
    assert_all_7_integrity_checks_zero(&pool, "Step 5: Order #1 Delivered").await;

    // =========================================================================
    // STEP 6: Customer Debt Repayment (2,000 DZD) — Cashbox +2000, Profit UNCHANGED!
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        let je_id = JournalEntryBuilder::new(
            JournalEventType::DebtRepayment,
            "سداد دين الزبونة",
            "CUSTOMER_DEBT",
            Some(debt1_id),
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 2_000, None)
        .credit(coa::ACCOUNTS_RECEIVABLE, 2_000, None)
        .post(&mut tx)
        .await
        .unwrap();

        sqlx::query("UPDATE customer_debts SET paid_amount_dzd = 2000, status = 'PAID' WHERE id = $1")
            .bind(debt1_id)
            .execute(&mut *tx)
            .await
            .unwrap();

        sqlx::query(
            r#"
            INSERT INTO payment_records (payment_kind, direction, amount_dzd, debt_id, journal_entry_id, created_by_user_id)
            VALUES ($1, 'IN', 2000, $2, $3, $4)
            "#,
        )
        .bind(PaymentKind::DebtRepayment)
        .bind(debt1_id)
        .bind(je_id)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 86_200);
    assert_eq!(dash.customer_debts_receivable_dzd, 0);
    assert_eq!(dash.true_net_profit_dzd, 3_975);
    assert_all_7_integrity_checks_zero(&pool, "Step 6: Debt Repaid").await;

    // =========================================================================
    // STEP 7: Case 2 — Bricole with optional 50 cm fabric (800 sale / 550 cost + 700 tailor = 1500)
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        let deducted = lock_and_deduct_fabrics_mwac(
            &mut tx,
            &[(fabric_id, PositiveCm::new(50).unwrap())],
        )
        .await
        .unwrap();
        assert_eq!(deducted[0].fabric_sale_total_dzd.as_i64(), 800);
        assert_eq!(deducted[0].fabric_cogs_dzd.as_i64(), 550);

        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderDelivered,
            "بريكول مع قماش 50سم",
            "ORDER",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 1_500, None)
        .credit(coa::CUSTOM_BRICOLE_FABRIC_REV, 800, None)
        .credit(coa::CUSTOM_BRICOLE_TAILORING_REV, 700, None)
        .debit(coa::FABRIC_COGS, 550, None)
        .credit(coa::FABRIC_INVENTORY, 550, None)
        .debit(coa::TAILORING_COGS, 700, None)
        .credit(coa::TAILOR_PAYABLE, 700, None)
        .post(&mut tx)
        .await
        .unwrap();

        let bricole_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd,
                deposit_paid_dzd, unapplied_deposit_dzd, delivered_items_total_dzd,
                delivery_cash_paid_dzd, delivered_at,
                delivered_by_user_id, delivery_journal_entry_id, created_by_user_id
            ) VALUES ($1, 'DELIVERED', $2, 'أمينة بن علي', 800, 700, 1500, 0, 700, 0, 0, 1500, 1500, NOW(), $3, $4, $3)
            RETURNING id
            "#,
        )
        .bind(OrderType::Bricole)
        .bind(customer_id)
        .bind(worker_id)
        .bind(je_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        let b_item_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, item_status, delivered_at, description, fabric_id, fabric_name_snapshot,
                length_cm, fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 1, 'BRICOLE', 'DELIVERED', NOW(), 'تعديل أكمام', $2, 'كريب كوري', 50, 1100, 1600, 550, 800, $3, 700, 0, 700)
            RETURNING id
            "#,
        )
        .bind(bricole_id)
        .bind(fabric_id)
        .bind(tailor_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id)
            VALUES ($1, $2, 700, $3, $4, $5)
            "#,
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::OrderAccrual)
        .bind(b_item_id)
        .bind(je_id)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        record_deducted_fabric_movements(
            &mut tx,
            &deducted,
            FabricMovementType::OrderAllocation,
            "ORDER",
            Some(bricole_id),
            je_id,
            worker_id,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 87_700);
    assert_eq!(dash.fabric_inventory_value_dzd, 21_725);
    assert_eq!(dash.tailor_payable_liability_dzd, 5_200);
    assert_eq!(dash.true_net_profit_dzd, 4_225);
    assert_all_7_integrity_checks_zero(&pool, "Step 7: Bricole").await;

    // =========================================================================
    // STEP 8: Case 3 — Tailoring Only (4,500 DZD; hidden shop cut 1,000, tailor 3,500)
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        let (shop_s, tailor_s) = split_tailoring_only_amount(
            NonNegativeDzd::new(4_500).unwrap(),
            TailoringCutRule::FixedDzd(NonNegativeDzd::new(1_000).unwrap()),
        )
        .unwrap();
        assert_eq!(shop_s.as_i64(), 1_000);
        assert_eq!(tailor_s.as_i64(), 3_500);

        let je_id = JournalEntryBuilder::new(
            JournalEventType::OrderDelivered,
            "خياطة فقط 4500",
            "ORDER",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 4_500, None)
        .credit(coa::TAILORING_ONLY_REV, 4_500, None)
        .debit(coa::TAILORING_COGS, 3_500, None)
        .credit(coa::TAILOR_PAYABLE, 3_500, None)
        .post(&mut tx)
        .await
        .unwrap();

        let o3_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd,
                deposit_paid_dzd, unapplied_deposit_dzd, delivered_items_total_dzd,
                delivery_cash_paid_dzd, delivered_at,
                delivered_by_user_id, delivery_journal_entry_id, created_by_user_id
            ) VALUES ($1, 'DELIVERED', $2, 'أمينة بن علي', 0, 4500, 4500, 1000, 3500, 0, 0, 4500, 4500, NOW(), $3, $4, $3)
            RETURNING id
            "#,
        )
        .bind(OrderType::TailoringOnly)
        .bind(customer_id)
        .bind(worker_id)
        .bind(je_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        let o3_item_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, item_kind, item_status, delivered_at, description, tailor_id, tailoring_price_dzd,
                shop_share_mode_snapshot, shop_share_param_snapshot, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 1, 'CUSTOMER_OWN_FABRIC', 'DELIVERED', NOW(), 'خياطة عباية', $2, 4500, $3, 1000, 1000, 3500)
            RETURNING id
            "#,
        )
        .bind(o3_id)
        .bind(tailor_id)
        .bind(TailoringShareMode::FixedDzd)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id)
            VALUES ($1, $2, 3500, $3, $4, $5)
            "#,
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::OrderAccrual)
        .bind(o3_item_id)
        .bind(je_id)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 92_200);
    assert_eq!(dash.tailor_payable_liability_dzd, 8_700);
    assert_eq!(dash.true_net_profit_dzd, 5_225);
    assert_all_7_integrity_checks_zero(&pool, "Step 8: Tailoring Only").await;

    // =========================================================================
    // STEP 9: Order Cancelled (300cm spoiled = 3300 loss, deposit 2000 -> refund 500, forfeit 1500)
    // =========================================================================
    {
        // Create order first
        let mut tx = pool.begin().await.unwrap();
        let deducted = lock_and_deduct_fabrics_mwac(
            &mut tx,
            &[(fabric_id, PositiveCm::new(300).unwrap())],
        )
        .await
        .unwrap();
        let je_create = JournalEntryBuilder::new(
            JournalEventType::OrderCreatedDeposit,
            "طلب سيُلغى",
            "ORDER",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 2_000, None)
        .credit(coa::DEFERRED_DEPOSITS, 2_000, None)
        .debit(coa::WIP_FABRIC, 3_300, None)
        .credit(coa::FABRIC_INVENTORY, 3_300, None)
        .post(&mut tx)
        .await
        .unwrap();

        let oc_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd, deposit_paid_dzd, unapplied_deposit_dzd, created_by_user_id
            ) VALUES ('CUSTOM_ORDER', 'IN_PROGRESS', $1, 'أمينة بن علي', 4800, 2000, 6800, 0, 2000, 2000, 2000, $2)
            RETURNING id
            "#,
        )
        .bind(customer_id)
        .bind(worker_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        let oc_item_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO order_items (
                order_id, item_index, description, fabric_id, fabric_name_snapshot,
                length_cm, fabric_purchase_price_snapshot_dzd, fabric_sale_price_snapshot_dzd,
                fabric_cost_total_dzd, fabric_sale_total_dzd,
                tailor_id, tailoring_price_dzd, shop_share_dzd, tailor_share_dzd
            ) VALUES ($1, 1, 'عباية ملغاة', $2, 'كريب كوري', 300, 1100, 1600, 3300, 4800, $3, 2000, 0, 2000)
            RETURNING id
            "#,
        )
        .bind(oc_id)
        .bind(fabric_id)
        .bind(tailor_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        record_deducted_fabric_movements(
            &mut tx,
            &deducted,
            FabricMovementType::OrderAllocation,
            "ORDER",
            Some(oc_id),
            je_create,
            worker_id,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        // Now cancel with partial refund 500, forfeit 1500, fabric spoiled 3300
        let mut tx = pool.begin().await.unwrap();
        lock_cashbox_advisory(&mut tx).await.unwrap();
        let je_cancel = JournalEntryBuilder::new(
            JournalEventType::OrderCancelled,
            "إلغاء الطلب بعد قص القماش",
            "ORDER",
            Some(oc_id),
            worker_id,
            None,
        )
        .debit(coa::DEFERRED_DEPOSITS, 2_000, None)
        .credit(coa::CASHBOX, 500, None)
        .credit(coa::FORFEITED_DEPOSIT_REV, 1_500, None)
        .debit(coa::SPOILED_CUT_FABRIC_LOSS, 3_300, None)
        .credit(coa::WIP_FABRIC, 3_300, None)
        .post(&mut tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            UPDATE orders
            SET status = 'CANCELLED',
                unapplied_deposit_dzd = 0,
                cancelled_items_total_dzd = 6800,
                cancelled_at = NOW(),
                cancelled_by_user_id = $2,
                cancellation_reason = 'الزبونة ألغت بعد القص',
                deposit_refunded_dzd = 500,
                deposit_forfeited_dzd = 1500,
                cancellation_journal_entry_id = $3
            WHERE id = $1
            "#,
        )
        .bind(oc_id)
        .bind(worker_id)
        .bind(je_cancel)
        .execute(&mut *tx)
        .await
        .unwrap();

        sqlx::query("UPDATE order_items SET item_status = 'CANCELLED', cancellation_fabric_action = $2 WHERE id = $1")
            .bind(oc_item_id)
            .bind(CancellationFabricAction::SpoiledCutLoss)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 93_700);
    assert_eq!(dash.fabric_inventory_value_dzd, 18_425);
    assert_eq!(dash.wip_fabric_value_dzd, 0);
    assert_eq!(dash.true_net_profit_dzd, 3_425);
    assert_all_7_integrity_checks_zero(&pool, "Step 9: Order Cancelled Spoiled").await;

    // =========================================================================
    // STEP 10 & 11: Case 4 — Produce Ready-Made (300cm = 3300 + tailor 2200 = 5500)
    //               then Sell at a Loss (4,900 -> -600 net profit)
    // =========================================================================
    let rm_id: Uuid;
    {
        let mut tx = pool.begin().await.unwrap();
        let deducted = lock_and_deduct_fabrics_mwac(
            &mut tx,
            &[(fabric_id, PositiveCm::new(300).unwrap())],
        )
        .await
        .unwrap();
        let je_prod = JournalEntryBuilder::new(
            JournalEventType::ReadyMadeProduced,
            "تحويل لعباية جاهزة",
            "READY_MADE",
            None,
            worker_id,
            None,
        )
        .debit(coa::READY_MADE_INVENTORY, 5_500, None)
        .credit(coa::FABRIC_INVENTORY, 3_300, None)
        .credit(coa::TAILOR_PAYABLE, 2_200, None)
        .post(&mut tx)
        .await
        .unwrap();

        rm_id = sqlx::query_scalar(
            r#"
            INSERT INTO ready_made_abayas (
                title, status, fabric_id, fabric_name_snapshot, fabric_length_cm,
                fabric_purchase_price_snapshot_dzd, fabric_cost_dzd,
                tailor_id, tailoring_cost_dzd, production_journal_entry_id, created_by_user_id
            ) VALUES ('عباية جاهزة كريب', $1, $2, 'كريب كوري', 300, 1100, 3300, $3, 2200, $4, $5)
            RETURNING id
            "#,
        )
        .bind(ReadyMadeStatus::InStock)
        .bind(fabric_id)
        .bind(tailor_id)
        .bind(je_prod)
        .bind(worker_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        sqlx::query(
            r#"
            INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, ready_made_abaya_id, journal_entry_id, created_by_user_id)
            VALUES ($1, $2, 2200, $3, $4, $5)
            "#,
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::ReadyMadeAccrual)
        .bind(rm_id)
        .bind(je_prod)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        record_deducted_fabric_movements(
            &mut tx,
            &deducted,
            FabricMovementType::ReadyMadeProduction,
            "READY_MADE",
            Some(rm_id),
            je_prod,
            worker_id,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 93_700);
    assert_eq!(dash.fabric_inventory_value_dzd, 15_125);
    assert_eq!(dash.ready_made_inventory_value_dzd, 5_500);
    assert_eq!(dash.tailor_payable_liability_dzd, 10_900);
    assert_eq!(dash.true_net_profit_dzd, 3_425);
    assert_all_7_integrity_checks_zero(&pool, "Step 10: Ready-Made Produced").await;

    // Sell ready-made at 4,900 (loss of 600)
    {
        let mut tx = pool.begin().await.unwrap();
        let je_sell = JournalEntryBuilder::new(
            JournalEventType::ReadyMadeSold,
            "بيع عباية جاهزة بسعر تصفية 4900",
            "READY_MADE",
            Some(rm_id),
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 4_900, None)
        .credit(coa::READY_MADE_SALES_REV, 4_900, None)
        .debit(coa::READY_MADE_COGS, 5_500, None)
        .credit(coa::READY_MADE_INVENTORY, 5_500, None)
        .post(&mut tx)
        .await
        .unwrap();

        sqlx::query("UPDATE ready_made_abayas SET status = 'SOLD' WHERE id = $1")
            .bind(rm_id)
            .execute(&mut *tx)
            .await
            .unwrap();

        sqlx::query(
            r#"
            INSERT INTO ready_made_sales (
                ready_made_abaya_id, unit_cost_snapshot_dzd, agreed_sale_price_dzd,
                cash_paid_dzd, debt_created_dzd, sale_journal_entry_id, created_by_user_id
            ) VALUES ($1, 5500, 4900, 4900, 0, $2, $3)
            "#,
        )
        .bind(rm_id)
        .bind(je_sell)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 98_600);
    assert_eq!(dash.ready_made_inventory_value_dzd, 0);
    assert_eq!(dash.true_net_profit_dzd, 2_825);
    assert_all_7_integrity_checks_zero(&pool, "Step 11: Ready-Made Sold at Loss").await;

    // =========================================================================
    // STEP 12: Expense (1,500) + Tailor Payout (6,000) + Owner Draw (10,000)
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        lock_cashbox_advisory(&mut tx).await.unwrap();

        // Expense 1,500
        let je_exp = JournalEntryBuilder::new(
            JournalEventType::OperatingExpense,
            "شراء خيط وأزرار",
            "EXPENSE",
            None,
            worker_id,
            None,
        )
        .debit(coa::OPERATING_EXPENSES, 1_500, None)
        .credit(coa::CASHBOX, 1_500, None)
        .post(&mut tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO expenses (category, amount_dzd, description, journal_entry_id, created_by_user_id) VALUES ($1, 1500, 'شراء خيط وأزرار', $2, $3)",
        )
        .bind(ExpenseCategory::SuppliesThreadButtons)
        .bind(je_exp)
        .bind(worker_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        // Tailor Payout 6,000
        let je_tp = JournalEntryBuilder::new(
            JournalEventType::TailorPayout,
            "دفع مستحقات خياطة",
            "TAILOR_PAYOUT",
            Some(tailor_id),
            admin_id,
            None,
        )
        .debit(coa::TAILOR_PAYABLE, 6_000, None)
        .credit(coa::CASHBOX, 6_000, None)
        .post(&mut tx)
        .await
        .unwrap();
        let tp_id: Uuid = sqlx::query_scalar(
            "INSERT INTO tailor_payouts (tailor_id, amount_dzd, journal_entry_id, paid_by_user_id) VALUES ($1, 6000, $2, $3) RETURNING id",
        )
        .bind(tailor_id)
        .bind(je_tp)
        .bind(admin_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, tailor_payout_id, journal_entry_id, created_by_user_id) VALUES ($1, $2, -6000, $3, $4, $5)",
        )
        .bind(tailor_id)
        .bind(TailorLedgerType::Payout)
        .bind(tp_id)
        .bind(je_tp)
        .bind(admin_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        // Owner Draw 10,000 (must NOT distort net profit!)
        let je_draw = JournalEntryBuilder::new(
            JournalEventType::OwnerDraw,
            "سحب شخصي للمدير",
            "OWNER_EQUITY",
            Some(admin_id),
            admin_id,
            None,
        )
        .debit(coa::OWNER_DRAWS, 10_000, None)
        .credit(coa::CASHBOX, 10_000, None)
        .post(&mut tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO owner_equity_transactions (transaction_type, owner_user_id, amount_dzd, reason, journal_entry_id, created_by_user_id) VALUES ('OWNER_DRAW', $1, 10000, 'سحب شخصي', $2, $1)",
        )
        .bind(admin_id)
        .bind(je_draw)
        .execute(&mut *tx)
        .await
        .unwrap();

        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 81_100);
    assert_eq!(dash.tailor_payable_liability_dzd, 4_900);
    assert_eq!(dash.owner_draws_dzd, 10_000);
    assert_eq!(dash.true_net_profit_dzd, 1_325);
    assert_all_7_integrity_checks_zero(&pool, "Step 12: Expense + Payout + Draw").await;

    // =========================================================================
    // STEP 13: Daily Cashbox Reconciliation — Shortage 200 DZD (Expected 81,100, Counted 80,900)
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        lock_cashbox_advisory(&mut tx).await.unwrap();
        let je_rec = JournalEntryBuilder::new(
            JournalEventType::CashboxShortage,
            "عجز جرد الصندوق اليومي",
            "CASHBOX_RECONCILIATION",
            None,
            admin_id,
            None,
        )
        .debit(coa::CASHBOX_SHORTAGE_EXPENSE, 200, None)
        .credit(coa::CASHBOX, 200, None)
        .post(&mut tx)
        .await
        .unwrap();
        sqlx::query(
            r#"
            INSERT INTO cashbox_reconciliations (
                expected_book_dzd, actual_counted_dzd, status, notes,
                adjustment_journal_entry_id, counted_by_user_id
            ) VALUES (81100, 80900, $1, 'فارق نقدي عند الإغلاق', $2, $3)
            "#,
        )
        .bind(ReconciliationStatus::Shortage)
        .bind(je_rec)
        .bind(admin_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }

    // FINAL STEP 13 VERIFICATION — exact match with Blueprint 01 Proof Table!
    let dash = fetch_dashboard(&pool).await;
    assert_eq!(dash.cashbox_balance_dzd, 80_900);
    assert_eq!(dash.customer_debts_receivable_dzd, 0);
    assert_eq!(dash.fabric_inventory_value_dzd, 15_125);
    assert_eq!(dash.ready_made_inventory_value_dzd, 0);
    assert_eq!(dash.wip_fabric_value_dzd, 0);
    assert_eq!(dash.deferred_deposits_liability_dzd, 0);
    assert_eq!(dash.tailor_payable_liability_dzd, 4_900);
    assert_eq!(dash.owner_capital_dzd, 100_000);
    assert_eq!(dash.owner_draws_dzd, 10_000);
    assert_eq!(dash.true_net_profit_dzd, 1_125);
    assert_eq!(dash.balance_sheet_discrepancy_dzd, 0);
    assert_all_7_integrity_checks_zero(&pool, "Step 13: Final 14-Step Proof").await;

    // =========================================================================
    // BONUS ADVERSARIAL CHECK (ATK-04): Case 3 Concession (1500) > Shop Share (1000) => -500 DZD Loss
    // =========================================================================
    {
        let mut tx = pool.begin().await.unwrap();
        let je_c3 = JournalEntryBuilder::new(
            JournalEventType::OrderDelivered,
            "حالة 3 بتخفيض أكبر من حصة المحل",
            "ORDER",
            None,
            worker_id,
            None,
        )
        .debit(coa::CASHBOX, 3_000, None)
        .debit(coa::SALES_CONCESSIONS, 1_500, Some("تخفيض استثنائي"))
        .credit(coa::TAILORING_ONLY_REV, 4_500, None)
        .debit(coa::TAILORING_COGS, 3_500, None)
        .credit(coa::TAILOR_PAYABLE, 3_500, None)
        .post(&mut tx)
        .await
        .unwrap();

        let o_c3: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO orders (
                order_type, status, customer_id, customer_name_snapshot,
                fabric_total_dzd, tailoring_total_dzd, total_amount_dzd,
                shop_share_total_dzd, tailor_share_total_dzd,
                deposit_paid_dzd, unapplied_deposit_dzd, delivered_items_total_dzd,
                delivery_cash_paid_dzd, delivery_concession_dzd,
                concession_by_user_id, concession_at, concession_reason,
                delivered_at, delivered_by_user_id, delivery_journal_entry_id, created_by_user_id
            ) VALUES ('TAILORING_ONLY', 'DELIVERED', $1, 'أمينة بن علي', 0, 4500, 4500, 1000, 3500, 0, 0, 4500, 3000, 1500, $2, NOW(), 'تخفيض استثنائي', NOW(), $2, $3, $2)
            RETURNING id
            "#,
        )
        .bind(customer_id)
        .bind(worker_id)
        .bind(je_c3)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        let oi_c3: Uuid = sqlx::query_scalar(
            "INSERT INTO order_items (order_id, item_index, item_kind, item_status, delivered_at, description, tailor_id, tailoring_price_dzd, shop_share_mode_snapshot, shop_share_param_snapshot, shop_share_dzd, tailor_share_dzd) VALUES ($1, 1, 'CUSTOMER_OWN_FABRIC', 'DELIVERED', NOW(), 'خياطة', $2, 4500, 'FIXED_DZD', 1000, 1000, 3500) RETURNING id",
        )
        .bind(o_c3)
        .bind(tailor_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();

        sqlx::query("INSERT INTO tailor_ledger_entries (tailor_id, entry_type, amount_dzd, order_item_id, journal_entry_id, created_by_user_id) VALUES ($1, 'ORDER_ACCRUAL', 3500, $2, $3, $4)")
            .bind(tailor_id)
            .bind(oi_c3)
            .bind(je_c3)
            .bind(worker_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let dash = fetch_dashboard(&pool).await;
    // Net profit drops cleanly by exactly 500 DZD (1,125 -> 625) while Tailor Payable gets full +3,500 (4,900 -> 8,400)
    assert_eq!(dash.true_net_profit_dzd, 625);
    assert_eq!(dash.tailor_payable_liability_dzd, 8_400);
    assert_all_7_integrity_checks_zero(&pool, "Bonus ATK-04: Case 3 Concession > Shop Share").await;
}
