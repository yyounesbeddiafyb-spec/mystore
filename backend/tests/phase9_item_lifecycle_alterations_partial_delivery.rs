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

async fn account_balance(pool: &PgPool, code: i16) -> i64 {
    sqlx::query_scalar("SELECT balance_dzd FROM v_account_balances WHERE code = $1")
        .bind(code)
        .fetch_one(pool)
        .await
        .expect("Failed to fetch account balance")
}

#[sqlx::test(migrations = "./migrations")]
async fn per_item_ready_alterations_partial_delivery_layaway_and_remaining_cancel(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_p10",
        "مدير الفاخر",
        "StrongAdmin#2027".to_string(),
    )
    .await
    .unwrap();

    // 1. Login as Admin + create Worker + create Piece-Rate Tailor + create Fabric + Opening Cash
    let (st, admin_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_p10", "password": "StrongAdmin#2027" })),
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
            "username": "worker_p10",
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
        Some(json!({ "username": "worker_p10", "password": "WorkerPass#2027" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = worker_login["access_token"].as_str().unwrap().to_string();

    // Opening cash 50,000 DZD
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/opening-balance",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "opening_cash_dzd": 50000, "note": "رصيد افتتاحي" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Create Fabric: purchase 1000/m, sale 1500/m, 20.00m
    let (st, fabric) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "كريب فاخر أسود",
            "color": "أسود",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1500,
            "initial_available_cm": 2000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fabric_id = Uuid::parse_str(fabric["id"].as_str().unwrap()).unwrap();

    // Create Piece-Rate Tailor A
    let (st, tailor_a) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "full_name": "الخياط عمر",
            "compensation_type": "PIECE_RATE"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tailor_a_id = Uuid::parse_str(tailor_a["tailor_id"].as_str().unwrap()).unwrap();

    // 2. Worker creates a Unified Mixed Order with 3 pieces (total 12,500 DZD, deposit 4,000 DZD):
    //    Item 1 (CUSTOM_SHOP_FABRIC): 2.00m (sale 3,000, cost 2,000) + tailoring 3,000 = 6,000 DZD
    //    Item 2 (CUSTOMER_OWN_FABRIC): tailoring 4,500 DZD (hidden shop cut 1,000, tailor share 3,500)
    //    Item 3 (BRICOLE): 1.00m (sale 1,500, cost 1,000) + tailoring 500 = 2,000 DZD  -> total = 12,500 DZD
    let (st, created) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/unified",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "سارة بن يوسف",
            "customer_phone": "0550123456",
            "deposit_paid_dzd": 4000,
            "items": [
                {
                    "item_kind": "CUSTOM_SHOP_FABRIC",
                    "description": "عباية سوداء كلاسيك",
                    "fabric_id": fabric_id,
                    "length_cm": 200,
                    "tailoring_price_dzd": 3000
                },
                {
                    "item_kind": "CUSTOMER_OWN_FABRIC",
                    "description": "خياطة قماش الزبونة",
                    "tailoring_price_dzd": 4500
                },
                {
                    "item_kind": "BRICOLE",
                    "description": "تعديل وإضافة حزام",
                    "fabric_id": fabric_id,
                    "length_cm": 100,
                    "tailoring_price_dzd": 500
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Unified create failed: {created}");
    let order_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();
    let item1_id = Uuid::parse_str(created["items"][0]["id"].as_str().unwrap()).unwrap();
    let item2_id = Uuid::parse_str(created["items"][1]["id"].as_str().unwrap()).unwrap();
    let item3_id = Uuid::parse_str(created["items"][2]["id"].as_str().unwrap()).unwrap();

    assert_eq!(created["total_amount_dzd"], 12500);
    assert_eq!(created["unapplied_deposit_dzd"], 4000);
    assert_eq!(created["remaining_before_delivery_dzd"], 8500);
    assert_eq!(created["status"], "IN_PROGRESS");

    // Anti-Leak verification on Worker response
    let raw_worker_json = created.to_string();
    for forbidden in ["shop_share", "tailor_share", "fabric_cost", "purchase_price"] {
        assert!(!raw_worker_json.contains(forbidden), "Worker response leaked {forbidden}");
    }
    assert_all_9_integrity_zero(&pool, "After order creation").await;

    // 3. SCENARIO A — Per-Item Ready (Payday): ONLY Item 1 finishes sewing!
    let (st, after_i1_ready) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/ready"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Item 1 ready failed: {after_i1_ready}");
    assert_eq!(after_i1_ready["status"], "IN_PROGRESS");
    assert_eq!(after_i1_ready["ready_items_count"], 1);
    assert_eq!(after_i1_ready["items"][0]["item_status"], "READY");
    assert_eq!(after_i1_ready["items"][1]["item_status"], "IN_PROGRESS");
    assert_eq!(after_i1_ready["items"][2]["item_status"], "IN_PROGRESS");

    // Verify ONLY Item 1 (3,000 DZD) appeared in Admin Unallocated Workshop Queue!
    let (st, unalloc) = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/tailors/unallocated-work",
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let arr = unalloc.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["source_id"], item1_id.to_string());
    assert_eq!(arr[0]["pool_amount_dzd"], 3000);
    assert_eq!(account_balance(&pool, 1235).await, 3000);

    // Admin allocates Item 1 right away (Tailor A gets 2,000, Atelier keeps 1,000 -> WIP 1235 drops to 2,000!)
    let (st, alloc_res) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/tailors/allocate",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "source_type": "ORDER_ITEM",
            "source_id": item1_id,
            "lines": [{ "tailor_id": tailor_a_id, "payable_amount_dzd": 2000 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Allocate Item 1 failed: {alloc_res}");
    assert_eq!(account_balance(&pool, 1235).await, 2000);
    assert_all_9_integrity_zero(&pool, "After Item 1 ready & workshop allocation").await;

    // 4. SCENARIO B1 — Pre-Delivery Alteration Loop on Item 1 (Zero Financial Mutation!)
    let (st, after_alt1) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/alteration"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تقصير 3 سم عند التجربة" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Send to alteration failed: {after_alt1}");
    assert_eq!(after_alt1["items"][0]["item_status"], "IN_ALTERATION");
    assert_eq!(after_alt1["items"][0]["alteration_count"], 1);
    assert_eq!(after_alt1["in_alteration_items_count"], 1);

    // Guard: cannot deliver an item currently IN_ALTERATION!
    let (st, blocked_del) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deliver-items"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "item_ids": [item1_id],
            "delivery_cash_paid_dzd": 2000,
            "delivery_concession_dzd": 0,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "Expected 422 delivering altered item: {blocked_del}");

    // Finish alteration -> READY again with ZERO duplicate WIP/tailor accrual!
    let (st, after_alt1_done) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/ready"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(after_alt1_done["items"][0]["item_status"], "READY");
    assert_eq!(account_balance(&pool, 1235).await, 2000); // Still 2,000, NEVER double-booked!
    assert_all_9_integrity_zero(&pool, "After pre-delivery alteration cycle").await;

    // 5. SCENARIO C — Partial Delivery of Item 1 (6,000 DZD) while Items 2 & 3 stay held!
    //    Old unapplied deposit = 4,000; Customer pays 3,000 cash today -> 7,000 available - 6,000 = 1,000 stays in 2100!
    let (st, after_p1_del) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deliver-items"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "item_ids": [item1_id],
            "delivery_cash_paid_dzd": 3000,
            "delivery_concession_dzd": 0,
            "debt_created_dzd": 0,
            "hold_until_date": "2027-02-15",
            "notes": "أخذت العباية الأولى والباقي محجوز"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Partial delivery Item 1 failed: {after_p1_del}");
    assert_eq!(after_p1_del["status"], "PARTIALLY_DELIVERED");
    assert_eq!(after_p1_del["delivered_items_count"], 1);
    assert_eq!(after_p1_del["delivered_items_total_dzd"], 6000);
    assert_eq!(after_p1_del["remaining_items_total_dzd"], 6500);
    assert_eq!(after_p1_del["unapplied_deposit_dzd"], 1000);
    assert_eq!(after_p1_del["remaining_before_delivery_dzd"], 5500);
    assert_eq!(after_p1_del["hold_until_date"], "2027-02-15");
    assert_eq!(account_balance(&pool, 2100).await, 1000);
    assert_eq!(account_balance(&pool, 4020).await, 3000);
    assert_eq!(account_balance(&pool, 4025).await, 3000);
    assert_eq!(account_balance(&pool, 4030).await, 0);
    assert_eq!(account_balance(&pool, 1230).await, 1000); // Only Item 3's 1.00m fabric (1,000 cost) stays in WIP!
    assert_eq!(account_balance(&pool, 1235).await, 0);    // Item 1's 2,000 WIP tailoring moved to 5015!
    assert_all_9_integrity_zero(&pool, "After partial delivery of Item 1").await;

    // 6. SCENARIO B2 — Post-Delivery Alteration Loop on Already-Delivered Item 1!
    let cash_before = account_balance(&pool, 1010).await;
    let rev_before = account_balance(&pool, 4020).await + account_balance(&pool, 4025).await;

    let (st, post_alt) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/alteration"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تضييق الأكمام بعد الاستلام" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Post-delivery alteration failed: {post_alt}");
    assert_eq!(post_alt["items"][0]["item_status"], "IN_ALTERATION");
    assert_eq!(post_alt["items"][0]["is_delivered"], true);
    assert_eq!(post_alt["items"][0]["alteration_count"], 2);
    assert_all_9_integrity_zero(&pool, "During post-delivery alteration").await;

    let (st, post_alt_ready) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/ready"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(post_alt_ready["items"][0]["item_status"], "READY");
    assert_eq!(post_alt_ready["items"][0]["is_delivered"], true);

    let (st, post_redel) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item1_id}/redeliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Redeliver failed: {post_redel}");
    assert_eq!(post_redel["items"][0]["item_status"], "DELIVERED");
    assert!(post_redel["items"][0]["last_redelivered_at"].is_string());
    assert_eq!(account_balance(&pool, 1010).await, cash_before);
    assert_eq!(account_balance(&pool, 4020).await + account_balance(&pool, 4025).await, rev_before);
    assert_all_9_integrity_zero(&pool, "After post-delivery redelivery").await;

    // 7. Additional Deposit (+2,000 DZD) while PARTIALLY_DELIVERED (unapplied rises 1,000 -> 3,000)
    let (st, after_topup) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deposits"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 2000, "notes": "دفعة إضافية للقطع المحجوزة" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Additional deposit failed: {after_topup}");
    assert_eq!(after_topup["unapplied_deposit_dzd"], 3000);
    assert_eq!(account_balance(&pool, 2100).await, 3000);
    assert_all_9_integrity_zero(&pool, "After additional deposit on partial order").await;

    // 8. Partial Delivery #2 with Credit & Concession on Item 2 (4,500 DZD):
    //    3,000 unapplied deposit + 0 cash + 500 concession + 1,000 credit = 4,500 DZD!
    let (st, after_p2_del) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deliver-items"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "item_ids": [item2_id],
            "delivery_cash_paid_dzd": 0,
            "delivery_concession_dzd": 500,
            "concession_reason": "تخفيض زبونة وفية",
            "debt_created_dzd": 1000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Partial delivery Item 2 with credit failed: {after_p2_del}");
    assert_eq!(after_p2_del["status"], "PARTIALLY_DELIVERED");
    assert_eq!(after_p2_del["unapplied_deposit_dzd"], 0);
    assert_eq!(after_p2_del["delivered_items_total_dzd"], 10500);
    assert_eq!(after_p2_del["remaining_items_total_dzd"], 2000);
    assert_eq!(account_balance(&pool, 2100).await, 0);
    assert_eq!(account_balance(&pool, 1100).await, 1000);
    assert_eq!(account_balance(&pool, 4030).await, 4500);
    assert_all_9_integrity_zero(&pool, "After partial delivery #2 with concession and credit").await;

    // 9. Cancel ONLY the remaining held Item 3 (return 1.00m fabric to stock, tailoring not completed)
    let (st, after_cancel_rem) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/cancel"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "reason": "الزبونة تراجعت عن القطعة الأخيرة فقط",
            "deposit_action": "FORFEIT_ALL",
            "tailoring_completed": false,
            "fabric_dispositions": [
                { "order_item_id": item3_id, "action": "RETURN_TO_STOCK" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Cancel remaining item failed: {after_cancel_rem}");
    assert_eq!(after_cancel_rem["status"], "DELIVERED"); // 2 items delivered, 1 cancelled -> cleanly closed!
    assert_eq!(after_cancel_rem["items"][0]["item_status"], "DELIVERED");
    assert_eq!(after_cancel_rem["items"][1]["item_status"], "DELIVERED");
    assert_eq!(after_cancel_rem["items"][2]["item_status"], "CANCELLED");
    assert_eq!(account_balance(&pool, 1230).await, 0);
    assert_eq!(account_balance(&pool, 1235).await, 0);
    assert_eq!(account_balance(&pool, 2100).await, 0);
    assert_all_9_integrity_zero(&pool, "After cancelling remaining held item on partial order").await;
}

#[sqlx::test(migrations = "./migrations")]
async fn single_item_ready_alteration_post_delivery_alteration_and_optional_concession_reason(
    pool: PgPool,
) {
    let (app, state) = build_test_app(pool.clone()).await;

    bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_fix10",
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
        Some(json!({ "username": "admin_fix10", "password": "StrongAdmin#2027" })),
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
            "username": "worker_fix10",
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
        Some(json!({ "username": "worker_fix10", "password": "WorkerPass#2027" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let worker_tok = worker_login["access_token"].as_str().unwrap().to_string();

    let (st, fabric) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "كريب كوري",
            "color": "أسود",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1500,
            "initial_available_cm": 1000,
            "pay_from_cashbox": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fabric_id = Uuid::parse_str(fabric["id"].as_str().unwrap()).unwrap();

    // 1. Single-piece custom order (2m * 1500 = 3000 fabric + 4000 tailoring = 7000 total, deposit 3500)
    let (st, created) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/custom",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "younes",
            "customer_phone": "0540107528",
            "deposit_paid_dzd": 3500,
            "items": [
                {
                    "description": "عباية تفصيل",
                    "fabric_id": fabric_id,
                    "length_cm": 200,
                    "tailoring_price_dzd": 4000
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "Custom order failed: {created}");
    let order_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();
    let item_id = Uuid::parse_str(created["items"][0]["id"].as_str().unwrap()).unwrap();

    // Mark READY_FOR_PICKUP
    let (st, ready_ord) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/orders/{order_id}/status"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "status": "READY_FOR_PICKUP" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Mark READY failed: {ready_ord}");
    assert_eq!(ready_ord["status"], "READY_FOR_PICKUP");
    assert_eq!(account_balance(&pool, 1235).await, 4000);

    // Direct SQL revert without any IN_ALTERATION item MUST still be rejected by trigger!
    let illegal_revert = sqlx::query("UPDATE orders SET status = 'IN_PROGRESS' WHERE id = $1")
        .bind(order_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        illegal_revert.to_string().contains("INVALID_ORDER_TRANSITION"),
        "Expected INVALID_ORDER_TRANSITION without alteration item, got: {illegal_revert}"
    );

    // 2. Alteration on READY_FOR_PICKUP 1-piece order MUST succeed & revert order to IN_PROGRESS!
    let (st, alt_ord) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item_id}/alteration"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تقصير الطول" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Alteration from READY_FOR_PICKUP failed: {alt_ord}");
    assert_eq!(alt_ord["status"], "IN_PROGRESS");
    assert_eq!(alt_ord["items"][0]["item_status"], "IN_ALTERATION");
    assert_eq!(alt_ord["items"][0]["alteration_count"], 1);
    assert_eq!(account_balance(&pool, 1235).await, 4000);
    assert_all_9_integrity_zero(&pool, "After 1-piece alteration from READY_FOR_PICKUP").await;

    // Finish alteration -> READY_FOR_PICKUP again with ZERO duplicate WIP accrual
    let (st, back_ready) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item_id}/ready"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Finish alteration failed: {back_ready}");
    assert_eq!(back_ready["status"], "READY_FOR_PICKUP");
    assert_eq!(back_ready["items"][0]["item_status"], "READY");
    assert_eq!(account_balance(&pool, 1235).await, 4000);

    // 3. Deliver with concession 500 DZD and NO concession_reason (omitted/null)!
    let (st, delivered) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 3000,
            "delivery_concession_dzd": 500,
            "debt_created_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Delivery without concession_reason failed: {delivered}");
    assert_eq!(delivered["status"], "DELIVERED");
    assert_eq!(delivered["delivery_concession_dzd"], 500);
    assert_eq!(account_balance(&pool, 4090).await, 500);
    assert_eq!(account_balance(&pool, 1010).await, 6500);

    // Audit fields concession_by_user_id & concession_at MUST still be populated while reason is NULL
    let (by_user, at_ts, reason): (Option<Uuid>, Option<chrono::DateTime<chrono::Utc>>, Option<String>) =
        sqlx::query_as("SELECT concession_by_user_id, concession_at, concession_reason FROM orders WHERE id = $1")
            .bind(order_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(by_user.is_some());
    assert!(at_ts.is_some());
    assert!(reason.is_none());

    let ev_reason: Option<String> = sqlx::query_scalar(
        "SELECT concession_reason FROM order_delivery_events WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(ev_reason.is_none());
    assert_all_9_integrity_zero(&pool, "After delivery with optional blank concession reason").await;

    // 4. Post-delivery alteration loop on fully DELIVERED 1-piece order MUST succeed without hitting TERMINAL_ORDER_STATE!
    let cash_before = account_balance(&pool, 1010).await;
    let rev_before = account_balance(&pool, 4020).await + account_balance(&pool, 4025).await;

    let (st, post_alt) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item_id}/alteration"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تضييق الأكمام" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Post-delivery alteration on DELIVERED order failed: {post_alt}");
    assert_eq!(post_alt["status"], "DELIVERED");
    assert_eq!(post_alt["items"][0]["item_status"], "IN_ALTERATION");
    assert_eq!(post_alt["items"][0]["is_delivered"], true);

    let (st, post_ready) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item_id}/ready"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Post-delivery ready on DELIVERED order failed: {post_ready}");
    assert_eq!(post_ready["status"], "DELIVERED");
    assert_eq!(post_ready["items"][0]["item_status"], "READY");
    assert_eq!(post_ready["items"][0]["is_delivered"], true);

    let (st, post_redel) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{order_id}/items/{item_id}/redeliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Redeliver on DELIVERED order failed: {post_redel}");
    assert_eq!(post_redel["status"], "DELIVERED");
    assert_eq!(post_redel["items"][0]["item_status"], "DELIVERED");
    assert!(post_redel["items"][0]["last_redelivered_at"].is_string());

    // Direct SQL mutation on DELIVERED order MUST still fail with TERMINAL_ORDER_STATE
    let terminal_err = sqlx::query("UPDATE orders SET notes = 'tampered' WHERE id = $1")
        .bind(order_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        terminal_err.to_string().contains("TERMINAL_ORDER_STATE"),
        "Expected TERMINAL_ORDER_STATE on DELIVERED order, got: {terminal_err}"
    );

    assert_eq!(account_balance(&pool, 1010).await, cash_before);
    assert_eq!(account_balance(&pool, 4020).await + account_balance(&pool, 4025).await, rev_before);
    assert_all_9_integrity_zero(&pool, "After post-delivery alteration cycle on DELIVERED order").await;
}

