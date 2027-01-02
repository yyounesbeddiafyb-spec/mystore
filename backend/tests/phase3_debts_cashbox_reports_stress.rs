use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use mystore_server::{
    api::router::build_router,
    auth::{bootstrap::bootstrap_first_admin, jwt::JwtService, password::PasswordService},
    db::locking::fetch_accounting_integrity_checks,
    state::AppState,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn assert_all_7_integrity_zero(pool: &PgPool, label: &str) {
    let checks = fetch_accounting_integrity_checks(pool).await.unwrap();
    assert_eq!(checks.len(), 10);
    for c in checks {
        assert_eq!(
            c.discrepancy_dzd, 0,
            "Integrity check '{}' failed at [{}]: {} DZD",
            c.check_name, label, c.discrepancy_dzd
        );
    }
}

async fn build_test_app(pool: PgPool) -> (Router, AppState) {
    let (priv_pem, pub_pem) = JwtService::generate_keypair_pem().unwrap();
    let jwt = Arc::new(
        JwtService::from_pem(&SecretString::from(priv_pem), &pub_pem, 900).unwrap(),
    );
    let password = Arc::new(PasswordService::new_for_tests().unwrap());
    let state = AppState {
        db: pool,
        jwt,
        password,
        refresh_token_ttl_days: 30,
    };
    let app = build_router(state.clone());
    (app, state)
}

async fn send_json(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    idem_key: Option<Uuid>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    if let Some(key) = idem_key {
        builder = builder.header("Idempotency-Key", key.to_string());
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }));
    (status, parsed)
}

#[sqlx::test(migrations = "./migrations")]
async fn debts_cashbox_reversals_admin_mgmt_and_algiers_dashboard(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    let _admin_id = bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_p3",
        "المدير الرئيسي",
        "AdminPass123!".to_string(),
    )
    .await
    .unwrap();

    let (_, a_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_p3", "password": "AdminPass123!" })),
    )
    .await;
    let admin_tok = a_login["access_token"].as_str().unwrap().to_string();

    // 1. Opening balance succeeds once, second attempt rejected 409
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/opening-balance",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "opening_cash_dzd": 50000, "note": "رصيد بداية النشاط" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, err_dup) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/opening-balance",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "opening_cash_dzd": 10000 })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(err_dup["code"], "OPENING_BALANCE_ALREADY_SET");

    // 2. Admin creates Worker & configures Case 3 percentage (2000 bps = 20%) + max_worker_expense_dzd = 5000
    let (st, w_created) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "username": "worker_p3",
            "full_name": "العامل كريم",
            "password": "WorkerPass123!",
            "role": "WORKER"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let worker_id = Uuid::parse_str(w_created["id"].as_str().unwrap()).unwrap();

    let (st, settings) = send_json(
        &app,
        Method::PUT,
        "/api/v1/admin/settings/tailoring-cut",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "mode": "PERCENTAGE_BPS",
            "percentage_bps": 2000,
            "max_worker_expense_dzd": 5000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(settings["tailoring_only_share_mode"], "PERCENTAGE_BPS");
    assert_eq!(settings["max_worker_expense_dzd"], 5000);

    let (_, w_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "worker_p3", "password": "WorkerPass123!" })),
    )
    .await;
    let worker_tok = w_login["access_token"].as_str().unwrap().to_string();

    // Worker expense above cap -> rejected
    let (st, cap_err) = send_json(
        &app,
        Method::POST,
        "/api/v1/expenses",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "category": "SUPPLIES_THREAD_BUTTONS",
            "amount_dzd": 6000,
            "description": "شراء مستلزمات كثيرة"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(cap_err["code"], "WORKER_EXPENSE_LIMIT_EXCEEDED");

    // Worker expense within cap -> succeeds; then Admin reverses it safely!
    let (st, exp_dto) = send_json(
        &app,
        Method::POST,
        "/api/v1/expenses",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "category": "SUPPLIES_THREAD_BUTTONS",
            "amount_dzd": 1500,
            "description": "خيط وأزرار"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let exp_id = Uuid::parse_str(exp_dto["id"].as_str().unwrap()).unwrap();
    let exp_je_id: Uuid = sqlx::query_scalar("SELECT journal_entry_id FROM expenses WHERE id = $1")
        .bind(exp_id)
        .fetch_one(&pool)
        .await
        .unwrap();

    let (st, rev_res) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ledger/{exp_je_id}/reverse"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "إدخال مصروف بالخطأ" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(rev_res["event_type"], "REVERSAL");

    // Double reversal MUST fail!
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ledger/{exp_je_id}/reverse"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "محاولة عكس ثانية" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 3. ATK-06 PROOF: Ready-Made sold on credit -> partial repay -> Admin write-off -> Customer Return!
    let (_, fab) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "ساتان ملكي",
            "purchase_price_per_meter_dzd": 1100,
            "sale_price_per_meter_dzd": 1700,
            "initial_available_cm": 1000,
            "pay_from_cashbox": true
        })),
    )
    .await;
    let fab_id = Uuid::parse_str(fab["id"].as_str().unwrap()).unwrap();

    let (_, rm) = send_json(
        &app,
        Method::POST,
        "/api/v1/ready-made/produce",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "fabric_id": fab_id,
            "length_cm": 300,
            "tailoring_cost_dzd": 2200,
            "title": "عباية ساتان"
        })),
    )
    .await;
    let rm_id = Uuid::parse_str(rm["id"].as_str().unwrap()).unwrap();

    // Sell for 7000 (2000 cash + 5000 debt)
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{rm_id}/sell"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "agreed_sale_price_dzd": 7000,
            "cash_paid_dzd": 2000,
            "debt_created_dzd": 5000,
            "customer_name": "ياسمين"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // List open debts, repay 1000 -> remaining 4000
    let (st, debts_list) = send_json(
        &app,
        Method::GET,
        "/api/v1/debts?status=OPEN",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let debt_id = Uuid::parse_str(debts_list[0]["id"].as_str().unwrap()).unwrap();

    let (st, repaid) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/debts/{debt_id}/payments"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "paid_dzd": 1000, "notes": "دفعة أولى" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(repaid["status"], "PARTIALLY_PAID");
    assert_eq!(repaid["remaining_amount_dzd"], 4000);

    // Admin writes off remaining 4000
    let (st, written_off) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/debts/{debt_id}/write-off"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تعذر التحصيل" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(written_off["status"], "WRITTEN_OFF");

    // Now customer returns the Ready-Made Abaya undamaged -> refunds 3000 cash & recovers 4000 Cr 5050!
    let (st, returned) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{rm_id}/return"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "return_condition": "IN_STOCK", "reason": "إرجاع بعد الإعدام" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(returned["status"], "IN_STOCK");
    assert_all_7_integrity_zero(&pool, "After ATK-06 Ready-Made Return Post Write-Off").await;

    // 4. Case 3 with 20% bps -> 5000 DZD => shop 1000, tailor 4000; deliver with 500 concession
    let (_, o_c3) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/tailoring-only",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "customer_name": "هدى", "total_amount_dzd": 5000 })),
    )
    .await;
    let o_c3_id = Uuid::parse_str(o_c3["id"].as_str().unwrap()).unwrap();
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{o_c3_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 4500,
            "delivery_concession_dzd": 500,
            "concession_reason": "تخفيض زبونة"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Unsafe raw reversal on ORDER_DELIVERED MUST be rejected!
    let del_je_id: Uuid =
        sqlx::query_scalar("SELECT delivery_journal_entry_id FROM orders WHERE id = $1")
            .bind(o_c3_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (st, unsafe_err) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ledger/{del_je_id}/reverse"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "محاولة عكس خام لطلب" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unsafe_err["code"], "UNSAFE_RAW_REVERSAL");

    // 5. Tailor Payout (2,000) -> then safely reverse it (checks subledger sync!) -> then payout 2,000 again
    let (st, payout) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/payouts",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 2000, "notes": "دفعة أسبوعية" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tp_je_id = Uuid::parse_str(payout["journal_entry_id"].as_str().unwrap()).unwrap();

    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ledger/{tp_je_id}/reverse"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تصحيح دفعة خياط" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_all_7_integrity_zero(&pool, "After Tailor Payout Reversal").await;

    // 6. Owner Draw (10,000) + Cashbox Reconciliation (shortage -200)
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/owner-draws",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 10000, "reason": "سحب شخصي للمدير" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, dash_before_rec) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/reports/dashboard?period=daily",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    // True net profit before shortage = 1000 (Case 3 shop cut) - 500 (concession) = +500 DZD!
    // Owner draw (10,000) MUST NOT distort operating net profit!
    assert_eq!(dash_before_rec["period_true_net_profit_dzd"], 500);
    assert_eq!(dash_before_rec["period_owner_draws_dzd"], 10_000);
    assert_eq!(dash_before_rec["concessions_by_worker"][0]["total_concession_dzd"], 500);
    let expected_cash = dash_before_rec["cashbox_balance_dzd"].as_i64().unwrap();

    // Cashbox reconciliation with -200 shortage
    let (st, rec) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/cashbox/reconciliations",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "counted_cash_dzd": expected_cash - 200, "notes": "فارق بسيط في الفكة" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(rec["status"], "SHORTAGE");
    assert_eq!(rec["variance_dzd"], -200);

    // 7. Disable Worker -> Zero-Window instant rejection!
    let (st, _) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/admin/users/{worker_id}/status"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "is_active": false, "reason": "انتهاء العمل" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, disabled_err) = send_json(
        &app,
        Method::GET,
        "/api/v1/auth/me",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(disabled_err["code"], "ACCOUNT_DISABLED");

    // 8. Integrity Endpoint returns all 7 checks = OK
    let (st, integrity) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/reports/integrity",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let arr = integrity.as_array().unwrap();
    assert_eq!(arr.len(), 10);
    for item in arr {
        assert_eq!(item["ok"], true, "Integrity failed: {item}");
        assert_eq!(item["discrepancy_dzd"], 0);
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_multi_fabric_and_tailor_payout_stress_zero_deadlocks(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    let _admin_id = bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_stress",
        "مدير الضغط",
        "AdminPass123!".to_string(),
    )
    .await
    .unwrap();

    let (_, a_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_stress", "password": "AdminPass123!" })),
    )
    .await;
    let admin_tok = a_login["access_token"].as_str().unwrap().to_string();

    // Seed 200,000 DZD cashbox + 2 fabrics (1000 cm each = 10 x 100 cm)
    send_json(
        &app,
        Method::POST,
        "/api/v1/admin/opening-balance",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "opening_cash_dzd": 200_000 })),
    )
    .await;

    let (_, fab_a) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "قماش أ",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1500,
            "initial_available_cm": 1000,
            "pay_from_cashbox": true
        })),
    )
    .await;
    let fab_a_id = Uuid::parse_str(fab_a["id"].as_str().unwrap()).unwrap();

    let (_, fab_b) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "قماش ب",
            "purchase_price_per_meter_dzd": 1200,
            "sale_price_per_meter_dzd": 1800,
            "initial_available_cm": 1000,
            "pay_from_cashbox": true
        })),
    )
    .await;
    let fab_b_id = Uuid::parse_str(fab_b["id"].as_str().unwrap()).unwrap();

    // STRESS TEST 1: 20 concurrent multi-fabric orders requesting [A, B] and [B, A] in reverse order!
    // Only 10 can succeed (100 cm each = 1000 cm total), 10 MUST fail 422 INSUFFICIENT_FABRIC_STOCK, 0 Deadlocks!
    let mut handles = Vec::new();
    for i in 0..20 {
        let app_c = app.clone();
        let tok_c = admin_tok.clone();
        let items = if i % 2 == 0 {
            json!([
                { "fabric_id": fab_a_id, "length_cm": 100, "tailoring_price_dzd": 1000, "description": "عباية أ" },
                { "fabric_id": fab_b_id, "length_cm": 100, "tailoring_price_dzd": 1000, "description": "عباية ب" }
            ])
        } else {
            json!([
                { "fabric_id": fab_b_id, "length_cm": 100, "tailoring_price_dzd": 1000, "description": "عباية ب" },
                { "fabric_id": fab_a_id, "length_cm": 100, "tailoring_price_dzd": 1000, "description": "عباية أ" }
            ])
        };
        handles.push(tokio::spawn(async move {
            send_json(
                &app_c,
                Method::POST,
                "/api/v1/orders/custom",
                Some(&tok_c),
                Some(Uuid::now_v7()),
                Some(json!({
                    "customer_name": format!("زبونة {i}"),
                    "items": items,
                    "deposit_paid_dzd": 1000
                })),
            )
            .await
        }));
    }

    let mut ok_orders = 0;
    let mut out_of_stock = 0;
    for h in handles {
        let (st, body) = h.await.unwrap();
        if st == StatusCode::CREATED {
            ok_orders += 1;
        } else if st == StatusCode::UNPROCESSABLE_ENTITY
            && body["code"] == "INSUFFICIENT_FABRIC_STOCK"
        {
            out_of_stock += 1;
        } else {
            panic!("Unexpected status/body in fabric contention stress test: {st} {body}");
        }
    }
    assert_eq!(ok_orders, 10, "Exactly 10 multi-fabric orders should succeed");
    assert_eq!(out_of_stock, 10, "Exactly 10 should fail out-of-stock");

    // Verify both fabrics hit EXACTLY 0 cm AND 0 DZD book value (Zero-Drift MWAC!)
    let rem_sum: (i64, i64) =
        sqlx::query_as("SELECT SUM(available_cm)::BIGINT, SUM(inventory_value_dzd)::BIGINT FROM fabrics")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(rem_sum, (0, 0));

    // STRESS TEST 2 (ATK-12): Accrue 4,500 DZD tailor payable via Case 3 (5500 - 1000 shop cut = 4500)
    // Then launch 10 concurrent 1,000 DZD payouts -> EXACTLY 4 succeed, 6 rejected, remaining = 500 DZD!
    let (_, o_t) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/tailoring-only",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "customer_name": "زبونة خياطة", "total_amount_dzd": 5500 })),
    )
    .await;
    let o_t_id = Uuid::parse_str(o_t["id"].as_str().unwrap()).unwrap();
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{o_t_id}/deliver"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "delivery_cash_paid_dzd": 5500 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let mut payout_handles = Vec::new();
    for i in 0..10 {
        let app_c = app.clone();
        let tok_c = admin_tok.clone();
        payout_handles.push(tokio::spawn(async move {
            send_json(
                &app_c,
                Method::POST,
                "/api/v1/admin/tailors/payouts",
                Some(&tok_c),
                Some(Uuid::now_v7()),
                Some(json!({ "amount_dzd": 1000, "notes": format!("دفعة متزامنة {i}") })),
            )
            .await
        }));
    }

    let mut ok_payouts = 0;
    let mut rejected_payouts = 0;
    for h in payout_handles {
        let (st, body) = h.await.unwrap();
        if st == StatusCode::CREATED {
            ok_payouts += 1;
        } else if st == StatusCode::UNPROCESSABLE_ENTITY
            && body["code"] == "TAILOR_PAYOUT_EXCEEDS_PAYABLE"
        {
            rejected_payouts += 1;
        } else {
            panic!("Unexpected status/body in tailor payout race test: {st} {body}");
        }
    }
    assert_eq!(ok_payouts, 4);
    assert_eq!(rejected_payouts, 6);

    let (_, balances) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/tailors/balance",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(balances[0]["current_payable_dzd"], 500);

    assert_all_7_integrity_zero(&pool, "After Concurrent Fabric & Tailor Payout Stress").await;
}
