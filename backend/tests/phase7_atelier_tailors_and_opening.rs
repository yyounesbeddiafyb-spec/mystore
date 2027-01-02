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

async fn assert_all_9_integrity_zero(pool: &PgPool, label: &str) {
    let checks = fetch_accounting_integrity_checks(pool).await.unwrap();
    assert_eq!(checks.len(), 10, "Expected 10 accounting integrity checks");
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
async fn full_atelier_allocation_advances_monthly_salary_and_opening_stock_audit(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_atelier",
        "المدير",
        "AdminPass123!".to_string(),
    )
    .await
    .unwrap();

    let (st, a_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_atelier", "password": "AdminPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_tok = a_login["access_token"].as_str().unwrap().to_string();

    // Create worker account
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "username": "worker_shop",
            "full_name": "العامل يوسف",
            "password": "WorkerPass123!",
            "role": "WORKER"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, w_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "worker_shop", "password": "WorkerPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = w_login["access_token"].as_str().unwrap().to_string();

    // 1. Opening Cashbox (100,000 DZD) + Opening Fabric (20m @ 1000 buy / 1600 sell) + Opening Ready-Made (3 pieces @ 3800)
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/opening-balance",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "opening_cash_dzd": 100000, "note": "رصيد بداية المحل" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, fab) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "كريب كوري أسود",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1600,
            "initial_available_cm": 2000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fabric_id = fab["id"].as_str().unwrap().to_string();

    let (st, opening_rms) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/ready-made/opening",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "title": "عباية كريب جاهزة قديمة",
            "unit_cost_dzd": 3800,
            "quantity": 3,
            "size_label": "L",
            "suggested_sale_price_dzd": 5500
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(opening_rms.as_array().unwrap().len(), 3);
    assert_eq!(opening_rms[0]["is_opening_stock"], true);
    assert_eq!(opening_rms[0]["unit_cost_dzd"], 3800);
    assert_all_9_integrity_zero(&pool, "after opening balances").await;

    // Sell 1 opening ready-made abaya for 5200 -> profit = +1400
    let opening_rm_id = opening_rms[0]["id"].as_str().unwrap();
    let (st, rm_sale) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{opening_rm_id}/sell"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "agreed_sale_price_dzd": 5200,
            "cash_paid_dzd": 5200,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rm_sale["realized_profit_dzd"], 1400);
    assert_all_9_integrity_zero(&pool, "after opening ready-made sale").await;

    // 2. Register 2 Tailors: Ahmed (PIECE_RATE) & Karim (MONTHLY_SALARY = 40,000 DZD)
    let (st, ahmed) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "full_name": "الخياط أحمد",
            "compensation_type": "PIECE_RATE"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ahmed_id = ahmed["tailor_id"].as_str().unwrap().to_string();

    let (st, karim) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "full_name": "الخياط كريم (شهري)",
            "compensation_type": "MONTHLY_SALARY",
            "monthly_salary_dzd": 40000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let karim_id = karim["tailor_id"].as_str().unwrap().to_string();

    // Anti-Leak check: Worker GET /api/v1/tailors must ONLY contain id + full_name
    let (st, w_tailors) = send_json(
        &app,
        Method::GET,
        "/api/v1/tailors",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let raw_w_tailors = w_tailors.to_string();
    assert!(!raw_w_tailors.contains("monthly_salary_dzd"));
    assert!(!raw_w_tailors.contains("current_payable_dzd"));
    assert!(!raw_w_tailors.contains("net_balance_dzd"));
    assert_eq!(w_tailors.as_array().unwrap().len(), 2);

    // 3. Custom Order (tailoring 3500 + 3m fabric = 4800 -> total 8300, deposit 2000)
    let (st, order) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/custom",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "الزبونة خديجة",
            "deposit_paid_dzd": 2000,
            "items": [{
                "description": "عباية سهرة مطرزة",
                "fabric_id": fabric_id,
                "length_cm": 300,
                "tailoring_price_dzd": 3500
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let order_id = order["id"].as_str().unwrap().to_string();
    let order_item_id = order["items"][0]["id"].as_str().unwrap().to_string();

    // Mark READY_FOR_PICKUP -> immediately accrues 3500 into 1235 WIP_TAILORING / 2200 UNIFIED_POOL
    let (st, _) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/orders/{order_id}/status"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "status": "READY_FOR_PICKUP" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after READY_FOR_PICKUP").await;

    // Admin sees item in unallocated queue BEFORE customer pickup!
    let (st, queue) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/tailors/unallocated-work",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(queue.as_array().unwrap().len(), 1);
    assert_eq!(queue[0]["pool_amount_dzd"], 3500);

    // Admin allocates: Ahmed gets 1200 (~1/3), Karim (monthly) helped (0 payable, 500 tracked productivity),
    // remaining 2300 automatically stays in Atelier Margin ("كاس لاتولي")!
    let (st, alloc) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": order_item_id,
            "lines": [
                { "tailor_id": ahmed_id, "payable_amount_dzd": 1200, "role_note": "تفصيل وخياطة" },
                { "tailor_id": karim_id, "payable_amount_dzd": 0, "productivity_value_dzd": 500, "role_note": "فينيصيون" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(alloc["piece_rate_total_dzd"], 1200);
    assert_eq!(alloc["atelier_retained_dzd"], 2300);
    assert_all_9_integrity_zero(&pool, "after READY allocation with atelier margin").await;

    // Pay Ahmed his 1200 DZD BEFORE customer even picks up the order!
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/payouts",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "tailor_id": ahmed_id, "amount_dzd": 1200, "notes": "خلاص عباية خديجة" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_all_9_integrity_zero(&pool, "after paying Ahmed before customer pickup").await;

    // Customer now picks up & pays remaining 6300
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 6300,
            "delivery_concession_dzd": 0,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after delivering pre-allocated READY order").await;

    // 4. Instant Bricole (300 DZD) -> Ahmed gets 100, Atelier keeps 200
    let (st, bricole) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/bricole",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "الزبون عمر",
            "description": "تقصير عباية",
            "tailoring_price_dzd": 300,
            "delivered_immediately": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "bricole failed: {bricole}");
    let bricole_item_id = bricole["items"][0]["id"].as_str().unwrap();

    let (st, bricole_alloc) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": bricole_item_id,
            "lines": [{ "tailor_id": ahmed_id, "payable_amount_dzd": 100 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(bricole_alloc["atelier_retained_dzd"], 200);
    assert_all_9_integrity_zero(&pool, "after bricole 300 allocation").await;

    // 5. Ready-Made Abaya produced (tailoring 3500) -> allocated while IN_STOCK (Ahmed 1200, Atelier 2300)
    let (st, rm_prod) = send_json(
        &app,
        Method::POST,
        "/api/v1/ready-made/produce",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "fabric_id": fabric_id,
            "length_cm": 300,
            "tailoring_cost_dzd": 3500,
            "title": "عباية جاهزة جديدة",
            "suggested_sale_price_dzd": 7500
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let rm_prod_id = rm_prod["id"].as_str().unwrap();
    assert_eq!(rm_prod["unit_cost_dzd"], 6500); // 3000 fabric + 3500 tailoring

    let (st, rm_alloc) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "READY_MADE",
            "source_id": rm_prod_id,
            "lines": [{ "tailor_id": ahmed_id, "payable_amount_dzd": 1200 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(rm_alloc["atelier_retained_dzd"], 2300);
    assert_all_9_integrity_zero(&pool, "after IN_STOCK ready-made allocation").await;

    // 6. Worker tries giving Karim 15,000 advance -> blocked by 10,000 cap; 10,000 succeeds!
    let (st, cap_err) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/tailors/{karim_id}/advance"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 15000, "notes": "سلفة كبيرة" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(cap_err["code"], "WORKER_ADVANCE_LIMIT_EXCEEDED");

    let (st, karim_adv) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/tailors/{karim_id}/advance"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 10000, "notes": "تسبيق نصف الشهر" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(karim_adv["given_by_name"], "العامل يوسف");
    assert_all_9_integrity_zero(&pool, "after worker advance to monthly tailor").await;

    // Month-end: Admin posts Karim's 2027-01 salary (40,000) -> auto-nets 10,000 advance -> +30,000 payable!
    let (st, sal) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/tailors/{karim_id}/accrue-salary"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "salary_month": "2027-01", "notes": "راتب جانفي" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(sal["gross_salary_dzd"], 40000);
    assert_eq!(sal["advances_offset_dzd"], 10000);
    assert_eq!(sal["net_payable_added_dzd"], 30000);
    assert_eq!(sal["new_net_balance_dzd"], 30000);
    assert_all_9_integrity_zero(&pool, "after monthly salary auto-netting").await;

    // Duplicate month salary must be rejected with 409 Conflict!
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/tailors/{karim_id}/accrue-salary"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "salary_month": "2027-01" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Admin settles Karim's exact remaining 30,000 DZD
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/payouts",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "tailor_id": karim_id, "amount_dzd": 30000, "notes": "تكملة راتب جانفي" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_all_9_integrity_zero(&pool, "after monthly tailor final settlement").await;

    // Check Karim's complete statement
    let (st, stmt) = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/tailors/{karim_id}/statement"),
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(stmt["tailor"]["net_balance_dzd"], 0);
    assert_eq!(stmt["tailor"]["pieces_worked_count"], 1);
    assert_eq!(stmt["payouts_and_advances"].as_array().unwrap().len(), 2);
    assert_eq!(stmt["monthly_salaries"].as_array().unwrap().len(), 1);

    // 7. READY_FOR_PICKUP -> CANCELLED (CONVERTED_TO_READY_MADE) after allocation!
    let (st, ord2) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/custom",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "الزبونة سارة",
            "deposit_paid_dzd": 1500,
            "items": [{
                "description": "عباية يومية",
                "fabric_id": fabric_id,
                "length_cm": 250,
                "tailoring_price_dzd": 3000
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ord2_id = ord2["id"].as_str().unwrap();
    let ord2_item_id = ord2["items"][0]["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/orders/{ord2_id}/status"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "status": "READY_FOR_PICKUP" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Allocate before cancellation: Ahmed gets 1000, Atelier keeps 2000
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": ord2_item_id,
            "lines": [{ "tailor_id": ahmed_id, "payable_amount_dzd": 1000 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Customer cancels & item is converted to Ready-Made Abaya -> must carry over 2000 atelier_retained!
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{ord2_id}/cancel"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "reason": "الزبونة ألغت بعد الجاهزية",
            "deposit_action": "FORFEIT_ALL",
            "tailoring_completed": true,
            "fabric_dispositions": [{
                "order_item_id": ord2_item_id,
                "action": "CONVERTED_TO_READY_MADE",
                "ready_made_title": "عباية محولة بعد إلغاء"
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after READY->ALLOCATE->CANCEL(CONVERT_TO_READY_MADE)").await;

    // 8. Verify Atelier P&L Summary ("كاس وفائدة لاتولي")
    let (st, atelier) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/atelier/summary",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(atelier["unallocated_items_count"], 0);
    assert_eq!(atelier["unallocated_pool_dzd"], 0);
    // Total allocated pool: 3500 + 300 + 3500 + 3000 = 10300
    assert_eq!(atelier["total_allocated_pool_dzd"], 10300);
    // Piece-rate total: 1200 + 100 + 1200 + 1000 = 3500
    assert_eq!(atelier["total_piece_rate_allocated_dzd"], 3500);
    // Atelier retained ("كاس لاتولي"): 2300 + 200 + 2300 + 2000 = 6800
    assert_eq!(atelier["total_atelier_retained_dzd"], 6800);
    assert_eq!(atelier["total_monthly_salaries_dzd"], 40000);
    assert_eq!(atelier["atelier_net_profit_dzd"], 6800 - 40000);
    // Ahmed still owed: 100 (bricole) + 1200 (rm) + 1000 (ord2) = 2300
    assert_eq!(atelier["named_tailors_payable_dzd"], 2300);
    assert_eq!(atelier["total_tailor_advances_dzd"], 0);

    // 9. Test Advance crossing zero on Ahmed (+2300 -> takes 5000 advance -> net -2700 -> reversed!)
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/tailors/{ahmed_id}/advance"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 5000, "notes": "سلفة طارئة لأحمد" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_all_9_integrity_zero(&pool, "after advance crossing zero on piece-rate tailor").await;

    // Reverse that advance -> must restore 2200 & 1150 with zero discrepancy!
    let adv_je_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM journal_entries WHERE event_type = 'TAILOR_ADVANCE' ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ledger/{adv_je_id}/reverse"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تصحيح خطأ إدخال السلفة" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_all_9_integrity_zero(&pool, "after reversing advance crossing zero").await;
}
