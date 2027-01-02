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
async fn ready_made_batches_and_atelier_category_isolation(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_p11",
        "مدير الفاخر",
        "StrongAdmin#2027".to_string(),
    )
    .await
    .unwrap();

    // Login as Admin & create Worker
    let (st, admin_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_p11", "password": "StrongAdmin#2027" })),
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
            "username": "worker_p11",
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
        Some(json!({ "username": "worker_p11", "password": "WorkerPass#2027" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = worker_login["access_token"].as_str().unwrap().to_string();

    // 1. Worker must get 403 on Admin Ready-Made Batches endpoints
    let (st, _) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/ready-made/batches",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/ready-made/batches",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "title": "دفعة محظورة", "fabrics": [] })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Setup Fabrics:
    // Roll 1: 50.00m @ 1,000 DZD/m (sale 1,600)
    // Roll 2: 20.00m @ 1,200 DZD/m (sale 1,900)
    let (st, roll1) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "كريب كوري أسود",
            "color": "أسود",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1600,
            "initial_available_cm": 5000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let roll1_id = Uuid::parse_str(roll1["id"].as_str().unwrap()).unwrap();

    let (st, roll2) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "حرير شامواه عنابي",
            "color": "عنابي",
            "purchase_price_per_meter_dzd": 1200,
            "sale_price_per_meter_dzd": 1900,
            "initial_available_cm": 2000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let roll2_id = Uuid::parse_str(roll2["id"].as_str().unwrap()).unwrap();

    // Create Piece-Rate Tailor
    let (st, tailor) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "full_name": "الخياطة أمينة",
            "compensation_type": "PIECE_RATE"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tailor_id = Uuid::parse_str(tailor["tailor_id"].as_str().unwrap()).unwrap();

    // 2. Open 2-roll batch (30m @ 1000 = 30,000 + 4m @ 1200 = 4,800 -> 1232 = 34,800)
    let (st, batch) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/ready-made/batches",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "title": "دفعة شتاء 2027",
            "fabrics": [
                { "fabric_id": roll1_id, "length_cm": 3000 },
                { "fabric_id": roll2_id, "length_cm": 400 }
            ],
            "notes": "رولو كريب + قطعة شامواه"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Open batch failed: {batch}");
    let batch_id = Uuid::parse_str(batch["id"].as_str().unwrap()).unwrap();
    let batch_number = batch["batch_number"].as_i64().unwrap();
    assert_eq!(batch["status"], "OPEN");
    assert_eq!(batch["abayas"].as_array().unwrap().len(), 0);
    assert_eq!(account_balance(&pool, 1232).await, 34_800);
    assert_eq!(account_balance(&pool, 1220).await, 0);
    assert_eq!(account_balance(&pool, 2200).await, 0);
    assert_all_10_integrity_zero(&pool, "after batch open").await;

    // 3. Add 2.00m more of Roll 1 to the open batch -> merges into 32.00m / 32,000 DZD
    let (st, batch) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/batches/{batch_id}/add-fabric"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "fabrics": [
                { "fabric_id": roll1_id, "length_cm": 200 }
            ],
            "notes": "زيادة مترين"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Add fabric failed: {batch}");
    let bf_rows = batch["fabrics"].as_array().unwrap();
    let bf_roll1 = bf_rows
        .iter()
        .find(|f| f["fabric_id"] == roll1_id.to_string())
        .unwrap();
    let bf_roll2 = bf_rows
        .iter()
        .find(|f| f["fabric_id"] == roll2_id.to_string())
        .unwrap();
    let bf1_id = Uuid::parse_str(bf_roll1["id"].as_str().unwrap()).unwrap();
    let bf2_id = Uuid::parse_str(bf_roll2["id"].as_str().unwrap()).unwrap();
    assert_eq!(bf_roll1["initial_cm"], 3200);
    assert_eq!(bf_roll1["remaining_cm"], 3200);
    assert_eq!(bf_roll1["remaining_cost_dzd"], 32_000);
    assert_eq!(account_balance(&pool, 1232).await, 36_800);
    assert_all_10_integrity_zero(&pool, "after add fabric").await;

    // 4. Incremental receive: 3 × كلوش (3.20m each, tailoring 2,000 each) while batch stays OPEN
    let (st, batch) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/batches/{batch_id}/receive"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": [{
                "batch_fabric_id": bf1_id,
                "title": "عباية كلوش سوداء",
                "model_style": "كلوش",
                "size_label": "M",
                "color": "أسود",
                "quantity": 3,
                "length_cm_per_piece": 320,
                "tailoring_cost_dzd": 2000,
                "suggested_sale_price_dzd": 8500
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Receive failed: {batch}");
    assert_eq!(batch["status"], "OPEN");
    assert_eq!(batch["abayas"].as_array().unwrap().len(), 3);
    // 3 * 3,200 fabric + 3 * 2,000 tailoring = 15,600 in 1220; 1232 dropped by 9,600 to 27,200
    assert_eq!(account_balance(&pool, 1220).await, 15_600);
    assert_eq!(account_balance(&pool, 1232).await, 27_200);
    assert_eq!(account_balance(&pool, 2200).await, 6_000);
    assert_all_10_integrity_zero(&pool, "after incremental receive").await;

    // Verify unallocated queue includes batch_number and batch_title + READY_MADE category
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
    assert!(q_arr.iter().all(|w| w["work_category"] == "READY_MADE"
        && w["batch_number"] == batch_number
        && w["batch_title"] == "دفعة شتاء 2027"));

    // Sell 1 received abaya immediately BEFORE batch closes (Worker sees model_style but zero cost fields)
    let (st, worker_rm) = send_json(
        &app,
        Method::GET,
        "/api/v1/ready-made",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let w_item = &worker_rm.as_array().unwrap()[0];
    assert_eq!(w_item["model_style"], "كلوش");
    assert!(w_item.get("unit_cost_dzd").is_none());
    assert!(w_item.get("fabric_cost_dzd").is_none());
    assert!(w_item.get("batch_id").is_none());

    let sold_abaya_id = Uuid::parse_str(w_item["id"].as_str().unwrap()).unwrap();
    let (st, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{sold_abaya_id}/sell"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "agreed_sale_price_dzd": 8500,
            "cash_paid_dzd": 8500,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_all_10_integrity_zero(&pool, "after selling mid-batch piece").await;

    // 5. Close batch: return 2.00m intact of Roll 1, produce 6 × فراشة (weight 350cm) from Roll 1
    //    and 1 × كلاسيك from Roll 2 (remaining 4m / 4,800 DZD absorbed completely!)
    //    Roll 1 remaining before close: 22.40m / 22,400 DZD. Return 2.00m (2,000 DZD) -> 20,400 DZD
    //    absorbed across 6 فراشة (3,400 DZD each, including 1.40m cutting waste absorbed!).
    let (st, closed) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/batches/{batch_id}/close"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "returns": [{ "batch_fabric_id": bf1_id, "return_cm": 200 }],
            "final_items": [
                {
                    "batch_fabric_id": bf1_id,
                    "title": "عباية فراشة سوداء",
                    "model_style": "فراشة",
                    "size_label": "L",
                    "quantity": 6,
                    "length_cm_per_piece": 350,
                    "tailoring_cost_dzd": 2200,
                    "suggested_sale_price_dzd": 9500
                },
                {
                    "batch_fabric_id": bf2_id,
                    "title": "عباية كلاسيك عنابية",
                    "model_style": "كلاسيك",
                    "size_label": "M",
                    "quantity": 1,
                    "tailoring_cost_dzd": 2500,
                    "suggested_sale_price_dzd": 10000
                }
            ],
            "notes": "إغلاق الدفعة مع إرجاع مترين سليمين"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Close batch failed: {closed}");
    assert_eq!(closed["status"], "CLOSED");
    assert_eq!(closed["total_produced_count"], 10); // 3 + 6 + 1
    assert_eq!(account_balance(&pool, 1232).await, 0);
    // Roll 1 started 50m, took 32m, returned 2m -> 20m remaining
    let roll1_cm: i64 = sqlx::query_scalar("SELECT available_cm FROM fabrics WHERE id = $1")
        .bind(roll1_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(roll1_cm, 2000);
    // Verify 6 فراشة abayas each got 3,400 fabric_cost + 2,200 tailoring = 5,600 unit_cost
    let farasha_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM ready_made_abayas WHERE batch_id = $1 AND model_style = 'فراشة' ORDER BY created_at, id",
    )
    .bind(batch_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(farasha_ids.len(), 6);
    let farasha_costs: Vec<i64> = sqlx::query_scalar(
        "SELECT unit_cost_dzd FROM ready_made_abayas WHERE batch_id = $1 AND model_style = 'فراشة'",
    )
    .bind(batch_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(farasha_costs.iter().sum::<i64>(), 6 * 5600);
    assert_all_10_integrity_zero(&pool, "after batch close").await;

    // 6. Edge Case: Batch with 10m -> receive 2 abayas (3m each) -> sell BOTH -> close with 1m return & 3m waste
    //    Residual waste = 3,000 DZD must post to 5020 READY_MADE_COGS, 1232 = 0!
    let (st, b2) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/ready-made/batches",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "title": "دفعة تصفية",
            "fabrics": [{ "fabric_id": roll1_id, "length_cm": 1000 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let b2_id = Uuid::parse_str(b2["id"].as_str().unwrap()).unwrap();
    let b2_bf_id = Uuid::parse_str(b2["fabrics"][0]["id"].as_str().unwrap()).unwrap();

    let (st, b2_recv) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/batches/{b2_id}/receive"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": [{
                "batch_fabric_id": b2_bf_id,
                "title": "قطعة تصفية",
                "model_style": "تصفية",
                "quantity": 2,
                "length_cm_per_piece": 300,
                "tailoring_cost_dzd": 1500
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    for rm in b2_recv["abayas"].as_array().unwrap() {
        let rm_id = rm["id"].as_str().unwrap();
        let (st, _) = send_json(
            &app,
            Method::POST,
            &format!("/api/v1/ready-made/{rm_id}/sell"),
            Some(&worker_tok),
            Some(Uuid::now_v7()),
            Some(json!({ "agreed_sale_price_dzd": 7000, "cash_paid_dzd": 7000 })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let cogs_before = account_balance(&pool, 5020).await;
    let (st, b2_closed) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/batches/{b2_id}/close"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "returns": [{ "batch_fabric_id": b2_bf_id, "return_cm": 100 }],
            "final_items": []
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Edge batch close failed: {b2_closed}");
    let cogs_after = account_balance(&pool, 5020).await;
    assert_eq!(cogs_after - cogs_before, 3_000, "3m residual waste must hit 5020 READY_MADE_COGS");
    assert_eq!(account_balance(&pool, 1232).await, 0);
    assert_all_10_integrity_zero(&pool, "after edge-case sold-out waste close").await;

    // 7. Mixed order (CUSTOM_SHOP_FABRIC + BRICOLE) marked ready -> verify TAILORING vs BRICOLE vs READY_MADE
    //    AND bulk-allocate the 6 فراشة abayas (pool 2,200 -> tailor 1,800, atelier retains 400 each = 2,400 total!)
    let (st, order) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/unified",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "نورة",
            "deposit_paid_dzd": 2000,
            "items": [
                {
                    "item_kind": "CUSTOM_SHOP_FABRIC",
                    "description": "عباية تفصيل",
                    "fabric_id": roll1_id,
                    "length_cm": 300,
                    "tailoring_price_dzd": 3000
                },
                {
                    "item_kind": "BRICOLE",
                    "description": "تصليح وتقصير",
                    "tailoring_price_dzd": 800
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Unified order failed: {order}");
    let ord_id = Uuid::parse_str(order["id"].as_str().unwrap()).unwrap();
    let custom_item_id = Uuid::parse_str(order["items"][0]["id"].as_str().unwrap()).unwrap();
    let bricole_item_id = Uuid::parse_str(order["items"][1]["id"].as_str().unwrap()).unwrap();

    for iid in [custom_item_id, bricole_item_id] {
        let (st, _) = send_json(
            &app,
            Method::POST,
            &format!("/api/v1/orders/{ord_id}/items/{iid}/ready"),
            Some(&worker_tok),
            Some(Uuid::now_v7()),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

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
    assert_eq!(q_arr.iter().filter(|w| w["work_category"] == "TAILORING").count(), 1);
    assert_eq!(q_arr.iter().filter(|w| w["work_category"] == "BRICOLE").count(), 1);
    assert_eq!(q_arr.iter().filter(|w| w["work_category"] == "READY_MADE").count(), 12); // 10 + 2

    // Allocate 1 CUSTOM_SHOP_FABRIC (3,000 pool -> 2,500 tailor, 500 retained)
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": custom_item_id,
            "lines": [{ "tailor_id": tailor_id, "payable_amount_dzd": 2500 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Allocate 1 BRICOLE (800 pool -> 600 tailor, 200 retained)
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": bricole_item_id,
            "lines": [{ "tailor_id": tailor_id, "payable_amount_dzd": 600 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Bulk-allocate the 6 فراشة abayas (each 2,200 pool -> 1,800 tailor, 400 retained = 2,400 total)
    let inv_before = account_balance(&pool, 1220).await;
    let bulk_items: Vec<Value> = farasha_ids
        .iter()
        .map(|id| json!({ "source_type": "READY_MADE", "source_id": id }))
        .collect();
    let (st, bulk_res) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate-bulk",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "items": bulk_items,
            "lines": [{ "tailor_id": tailor_id, "payable_amount_dzd": 1800 }],
            "notes": "توزيع جماعي لدفعة فراشة"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Bulk allocate failed: {bulk_res}");
    assert_eq!(bulk_res["allocated_count"], 6);
    assert_eq!(bulk_res["total_pool_dzd"], 13_200);
    assert_eq!(bulk_res["total_piece_rate_dzd"], 10_800);
    assert_eq!(bulk_res["total_atelier_retained_dzd"], 2_400);
    assert_eq!(account_balance(&pool, 1220).await, inv_before - 2_400);

    // Verify Atelier summary category breakdowns
    let (st, summary) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/atelier/summary",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(summary["tailoring_allocated_count"], 1);
    assert_eq!(summary["tailoring_allocated_pool_dzd"], 3_000);
    assert_eq!(summary["tailoring_atelier_retained_dzd"], 500);
    assert_eq!(summary["bricole_allocated_count"], 1);
    assert_eq!(summary["bricole_allocated_pool_dzd"], 800);
    assert_eq!(summary["bricole_atelier_retained_dzd"], 200);
    assert_eq!(summary["ready_made_allocated_count"], 6);
    assert_eq!(summary["ready_made_allocated_pool_dzd"], 13_200);
    assert_eq!(summary["ready_made_atelier_retained_dzd"], 2_400);
    assert_eq!(summary["total_atelier_retained_dzd"], 3_100);
    assert_eq!(summary["open_ready_made_batches_count"], 0);
    assert_eq!(summary["wip_ready_made_fabric_dzd"], 0);

    // Verify Tailor statement work_lines carry work_category
    let (st, stmt) = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/tailors/{tailor_id}/statement"),
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let wlines = stmt["work_lines"].as_array().unwrap();
    assert_eq!(wlines.len(), 8);
    assert_eq!(wlines.iter().filter(|w| w["work_category"] == "TAILORING").count(), 1);
    assert_eq!(wlines.iter().filter(|w| w["work_category"] == "BRICOLE").count(), 1);
    assert_eq!(wlines.iter().filter(|w| w["work_category"] == "READY_MADE").count(), 6);

    assert_all_10_integrity_zero(&pool, "final").await;
}
