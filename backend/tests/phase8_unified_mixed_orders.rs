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
async fn unified_mixed_order_delivery_revenue_split_allocation_and_cancellation(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_mix",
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
        Some(json!({ "username": "admin_mix", "password": "AdminPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_tok = a_login["access_token"].as_str().unwrap().to_string();

    // Ensure Case 3 hidden cut = Fixed 1000 DZD
    let (st, _) = send_json(
        &app,
        Method::PUT,
        "/api/v1/admin/settings/tailoring-cut",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "mode": "FIXED_DZD", "fixed_dzd": 1000 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Create Worker
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "username": "worker_mix",
            "full_name": "العامل أمين",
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
        Some(json!({ "username": "worker_mix", "password": "WorkerPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = w_login["access_token"].as_str().unwrap().to_string();

    // Create Fabric (20m @ 1000 buy / 1600 sell) + Piece-Rate Tailor
    let (st, fab) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "كريب صالونا",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1600,
            "initial_available_cm": 2000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fabric_id = fab["id"].as_str().unwrap().to_string();

    let (st, tailor) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "full_name": "خياط سمير",
            "compensation_type": "PIECE_RATE"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tailor_id = tailor["tailor_id"].as_str().unwrap().to_string();

    // 1. Worker creates ONE Unified Mixed Order combining:
    //    - Item 1: CUSTOM_SHOP_FABRIC (3m = 4800 fabric + 3500 tailoring)
    //    - Item 2: CUSTOMER_OWN_FABRIC (4500 tailoring -> hidden 1000 shop cut / 3500 tailor share)
    //    - Item 3: BRICOLE (0.5m of SAME fabric = 800 fabric + 300 tailoring)
    //    Total fabric = 5600, Total tailoring = 8300, Grand total = 13900, Deposit = 3000
    let (st, w_ord) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/unified",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "الزبونة مريم",
            "customer_phone": "0550112233",
            "deposit_paid_dzd": 3000,
            "items": [
                {
                    "item_kind": "CUSTOM_SHOP_FABRIC",
                    "description": "عباية سهرة من كتان المحل",
                    "fabric_id": fabric_id,
                    "length_cm": 300,
                    "tailoring_price_dzd": 3500
                },
                {
                    "item_kind": "CUSTOMER_OWN_FABRIC",
                    "description": "عباية من كتان الزبونة",
                    "tailoring_price_dzd": 4500
                },
                {
                    "item_kind": "BRICOLE",
                    "description": "تعديل وزيادة أكمام",
                    "fabric_id": fabric_id,
                    "length_cm": 50,
                    "tailoring_price_dzd": 300
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "unified order failed: {w_ord}");
    assert_eq!(w_ord["order_type"], "MIXED");
    assert_eq!(w_ord["fabric_total_dzd"], 5600);
    assert_eq!(w_ord["tailoring_total_dzd"], 8300);
    assert_eq!(w_ord["total_amount_dzd"], 13900);
    assert_eq!(w_ord["remaining_before_delivery_dzd"], 10900);

    // Anti-Leak check on Worker JSON response
    let raw_worker = w_ord.to_string();
    assert!(!raw_worker.contains("shop_share"));
    assert!(!raw_worker.contains("tailor_share"));
    assert!(!raw_worker.contains("fabric_cost"));
    assert!(!raw_worker.contains("purchase_price"));

    let ord_id = w_ord["id"].as_str().unwrap().to_string();
    let item1_id = w_ord["items"][0]["id"].as_str().unwrap().to_string();
    let item2_id = w_ord["items"][1]["id"].as_str().unwrap().to_string();
    let item3_id = w_ord["items"][2]["id"].as_str().unwrap().to_string();
    assert_all_9_integrity_zero(&pool, "after mixed order creation").await;

    // 2. Mark READY_FOR_PICKUP -> 3 independent items appear in unallocated queue (3500, 3500, 300)
    let (st, _) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/orders/{ord_id}/status"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "status": "READY_FOR_PICKUP" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after mixed order READY").await;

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
    let q_arr = queue.as_array().unwrap();
    assert_eq!(q_arr.len(), 3);
    let mut amounts: Vec<i64> = q_arr
        .iter()
        .map(|i| i["pool_amount_dzd"].as_i64().unwrap())
        .collect();
    amounts.sort();
    assert_eq!(amounts, vec![300, 3500, 3500]);

    // Allocate all 3 items with Atelier Margin retained ("كاس لاتولي")
    for (item_id, pay_amt) in [
        (&item1_id, 1200),
        (&item2_id, 1200),
        (&item3_id, 100),
    ] {
        let (st, _) = send_json(
            &app,
            Method::POST,
            "/api/v1/admin/tailors/allocate",
            Some(&admin_tok),
            Some(Uuid::now_v7()),
            Some(json!({
                "source_type": "ORDER_ITEM",
                "source_id": item_id,
                "lines": [{ "tailor_id": tailor_id, "payable_amount_dzd": pay_amt }]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
    }
    assert_all_9_integrity_zero(&pool, "after mixed order allocations").await;

    // 3. Deliver with remaining 10,900 cash -> assert exact GL revenues: 4020=5600, 4025=3800, 4030=4500
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{ord_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 10900,
            "delivery_concession_dzd": 0,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after mixed order delivery").await;

    let rev_4020: i64 = sqlx::query_scalar(
        "SELECT COALESCE(balance_dzd, 0)::BIGINT FROM v_account_balances WHERE code = 4020",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let rev_4025: i64 = sqlx::query_scalar(
        "SELECT COALESCE(balance_dzd, 0)::BIGINT FROM v_account_balances WHERE code = 4025",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let rev_4030: i64 = sqlx::query_scalar(
        "SELECT COALESCE(balance_dzd, 0)::BIGINT FROM v_account_balances WHERE code = 4030",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rev_4020, 5600);
    assert_eq!(rev_4025, 3800);
    assert_eq!(rev_4030, 4500);

    // 4. Second Mixed Order -> cancel with mixed dispositions (CONVERTED_TO_READY_MADE + NONE + RETURN_TO_STOCK)
    let (st, ord2) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/unified",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "الزبونة هدى",
            "deposit_paid_dzd": 2000,
            "items": [
                {
                    "item_kind": "CUSTOM_SHOP_FABRIC",
                    "description": "عباية كتان محل",
                    "fabric_id": fabric_id,
                    "length_cm": 300,
                    "tailoring_price_dzd": 3000
                },
                {
                    "item_kind": "CUSTOMER_OWN_FABRIC",
                    "description": "خياطة قماش زبونة",
                    "tailoring_price_dzd": 4000
                },
                {
                    "item_kind": "BRICOLE",
                    "description": "ترقيع كتان محل",
                    "fabric_id": fabric_id,
                    "length_cm": 50,
                    "tailoring_price_dzd": 500
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ord2_id = ord2["id"].as_str().unwrap();
    let o2_i1 = ord2["items"][0]["id"].as_str().unwrap();
    let o2_i3 = ord2["items"][2]["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{ord2_id}/cancel"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "reason": "الزبونة طلبت إلغاء الطلب الشامل",
            "deposit_action": "FORFEIT_ALL",
            "tailoring_completed": false,
            "fabric_dispositions": [
                {
                    "order_item_id": o2_i1,
                    "action": "CONVERTED_TO_READY_MADE",
                    "ready_made_title": "عباية جاهزة محولة من طلب شامل"
                },
                {
                    "order_item_id": o2_i3,
                    "action": "RETURN_TO_STOCK"
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_9_integrity_zero(&pool, "after mixed order cancel").await;
}
