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

async fn assert_all_10_integrity_zero(pool: &PgPool, label: &str) {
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

async fn account_balance(pool: &PgPool, code: i16) -> i64 {
    sqlx::query_scalar("SELECT balance_dzd FROM v_account_balances WHERE code = $1")
        .bind(code)
        .fetch_one(pool)
        .await
        .expect("Failed to fetch account balance")
}

#[sqlx::test(migrations = "./migrations")]
async fn fabric_gamme_and_estimated_stock_adjustments(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_p13",
        "مدير الفاخر",
        "StrongAdmin#2027".to_string(),
    )
    .await
    .unwrap();

    let (st, admin_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_p13", "password": "StrongAdmin#2027" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_tok = admin_login["access_token"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "username": "worker_p13",
            "full_name": "عامل المحل",
            "password": "WorkerPass#2027",
            "role": "WORKER"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, worker_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "worker_p13", "password": "WorkerPass#2027" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = worker_login["access_token"].as_str().unwrap().to_string();

    // 1. Worker gets 403 on all new Admin fabric endpoints
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics/gamme",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "gamme_name": "كريب كوري",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1600,
            "colors": [{ "color": "أسود", "initial_available_cm": 1000 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics/gamme/restock",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": [{ "fabric_id": Uuid::now_v7(), "added_cm": 1000 }],
            "total_cost_dzd": 10000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 2. Reject pay_from_cashbox + is_estimated_stock with 422
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics/gamme",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "gamme_name": "مرفوض",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1500,
            "pay_from_cashbox": true,
            "is_estimated_stock": true,
            "colors": [{ "color": "أسود", "initial_available_cm": 1000 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Create 3-color Gamme opening stock with is_estimated_stock = true
    //    Black: 15m (15,000), Beige: 10m (10,000), Burgundy: 1m (1,000) => Total = 26,000
    let (st, gamme) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics/gamme",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "gamme_name": "كريب ملكي",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1700,
            "pay_from_cashbox": false,
            "is_estimated_stock": true,
            "colors": [
                { "color": "أسود", "initial_available_cm": 1500 },
                { "color": "بيج", "initial_available_cm": 1000 },
                { "color": "عنابي", "initial_available_cm": 100 }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Gamme create failed: {gamme}");
    let g_arr = gamme.as_array().unwrap();
    assert_eq!(g_arr.len(), 3);
    assert!(g_arr.iter().all(|f| f["fabric_group"] == "كريب ملكي" && f["is_estimated_stock"] == true));
    let black_id = Uuid::parse_str(g_arr[0]["id"].as_str().unwrap()).unwrap();
    let beige_id = Uuid::parse_str(g_arr[1]["id"].as_str().unwrap()).unwrap();
    let burgundy_id = Uuid::parse_str(g_arr[2]["id"].as_str().unwrap()).unwrap();
    assert_eq!(account_balance(&pool, 1210).await, 26_000);
    assert_eq!(account_balance(&pool, 3000).await, 26_000);
    assert_all_10_integrity_zero(&pool, "after gamme create").await;

    // Worker list must NOT leak purchase_price_per_meter_dzd or is_estimated_stock, and Worker gets 403 on adjust-stock
    let (st, w_list) = send_json(
        &app,
        Method::GET,
        "/api/v1/fabrics",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let wf = &w_list.as_array().unwrap()[0];
    assert_eq!(wf["fabric_group"], "كريب ملكي");
    assert!(wf.get("purchase_price_per_meter_dzd").is_none());
    assert!(wf.get("is_estimated_stock").is_none());
    assert!(wf.get("inventory_value_dzd").is_none());

    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/fabrics/{black_id}/adjust-stock"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "actual_available_cm": 0, "mark_as_exact": true })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 4. Estimated roll downward zero-out: sell 13m of Black, leaving 2m phantom -> adjust to 0m!
    //    Must debit 3000 OWNER_CAPITAL (2,000), keep 5030 = 0, and clear is_estimated_stock!
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/fabric-sale",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": [{ "fabric_id": black_id, "length_cm": 1300 }],
            "cash_paid_dzd": 22100
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, adj_down) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/fabrics/{black_id}/adjust-stock"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "actual_available_cm": 0,
            "mark_as_exact": true,
            "reason": "خلص الرولو التقديري"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Estimated downward adjust failed: {adj_down}");
    assert_eq!(adj_down["available_cm"], 0);
    assert_eq!(adj_down["inventory_value_dzd"], 0);
    assert_eq!(adj_down["is_estimated_stock"], false);
    assert_eq!(account_balance(&pool, 5030).await, 0, "Estimated adjustment must NOT hit 5030 loss!");
    assert_eq!(account_balance(&pool, 3000).await, 24_000, "2,000 DZD phantom deducted from 3000 OWNER_CAPITAL");
    assert_all_10_integrity_zero(&pool, "after estimated zero-out").await;

    // 5. Estimated roll upward surplus: Burgundy shows 1m (100cm), actually 4.5m (450cm) left -> +350cm = +3,500 DZD
    //    Must credit 3000 OWNER_CAPITAL (24,000 -> 27,500), keep 5060 = 0, and clear is_estimated_stock!
    let (st, adj_up) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/fabrics/{burgundy_id}/adjust-stock"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "actual_available_cm": 450,
            "mark_as_exact": true,
            "reason": "قيس الرولو الحقيقي"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Estimated upward adjust failed: {adj_up}");
    assert_eq!(adj_up["available_cm"], 450);
    assert_eq!(adj_up["inventory_value_dzd"], 4_500);
    assert_eq!(adj_up["is_estimated_stock"], false);
    assert_eq!(account_balance(&pool, 3000).await, 27_500);
    assert_eq!(account_balance(&pool, 5060).await, 0);
    assert_all_10_integrity_zero(&pool, "after estimated surplus").await;

    // 6. Exact roll shortage: create exact 10m @ 1,000 roll, adjust to 9m -> 1,000 DZD hits 5030 SPOILED_CUT_FABRIC_LOSS!
    let (st, exact_fab) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "ساتان دقيق",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1800,
            "initial_available_cm": 1000,
            "pay_from_cashbox": false,
            "is_estimated_stock": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let exact_id = Uuid::parse_str(exact_fab["id"].as_str().unwrap()).unwrap();

    let (st, adj_exact) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/fabrics/{exact_id}/adjust-stock"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "actual_available_cm": 900, "reason": "نقص متر حقيقي" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Exact shortage failed: {adj_exact}");
    assert_eq!(account_balance(&pool, 5030).await, 1_000, "Exact shortage must hit 5030 loss!");
    assert_all_10_integrity_zero(&pool, "after exact shortage").await;

    // 7. Multi-color Gamme cash restock with non-divisible invoice total (100,001 DZD? Use 15,001 DZD so cashbox 22,100 covers it!)
    //    Black 30m, Beige 20m, Burgundy 10m => 60m total, cost 15,001 DZD -> exact Hamilton split with 0 drift!
    let cash_before = account_balance(&pool, 1010).await;
    let inv_before = account_balance(&pool, 1210).await;
    let (st, restocked) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics/gamme/restock",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": [
                { "fabric_id": black_id, "added_cm": 3000 },
                { "fabric_id": beige_id, "added_cm": 2000 },
                { "fabric_id": burgundy_id, "added_cm": 1000 }
            ],
            "total_cost_dzd": 15001,
            "supplier_name": "مورد وهران",
            "notes": "فاتورة تموين غاما"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Gamme restock failed: {restocked}");
    assert_eq!(restocked.as_array().unwrap().len(), 3);
    assert_eq!(account_balance(&pool, 1010).await, cash_before - 15_001);
    assert_eq!(account_balance(&pool, 1210).await, inv_before + 15_001);
    assert_all_10_integrity_zero(&pool, "after gamme cash restock").await;
}
