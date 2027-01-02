use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use mystore_server::{
    api::router::build_router,
    auth::{
        bootstrap::{bootstrap_first_admin, reset_admin_password_cli},
        jwt::JwtService,
        password::PasswordService,
    },
    db::locking::fetch_accounting_integrity_checks,
    domain::roles::{JournalEventType, UserRole},
    ledger::{JournalEntryBuilder, coa},
    state::AppState,
};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const FORBIDDEN_WORKER_KEYS: &[&str] = &[
    "purchase_price",
    "shop_share",
    "tailor_share",
    "inventory_value",
    "unit_cost",
    "realized_profit",
    "fabric_cost",
    "tailoring_cost",
    "fabric_cogs",
    "cashbox_balance",
    "owner_capital",
    "net_profit",
];

fn assert_no_secret_keys_leaked(val: &Value, context: &str) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_lowercase();
                for forbidden in FORBIDDEN_WORKER_KEYS {
                    assert!(
                        !lower.contains(forbidden),
                        "ANTI-LEAK VIOLATION in [{context}]: Worker JSON leaked forbidden key '{k}'"
                    );
                }
                assert_no_secret_keys_leaked(v, context);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                assert_no_secret_keys_leaked(item, context);
            }
        }
        _ => {}
    }
}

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
) -> (StatusCode, axum::http::HeaderMap, Value) {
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
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }));
    (status, headers, parsed)
}

#[sqlx::test(migrations = "./migrations")]
async fn bootstrap_auth_refresh_reuse_detection_and_zero_window_revocation(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    // 1. First Admin Bootstrap succeeds once, second attempt MUST fail with 409
    let admin_id = bootstrap_first_admin(
        &pool,
        &state.password,
        "boss_admin",
        "المدير الأول",
        "StrongPass123!".to_string(),
    )
    .await
    .unwrap();
    assert!(
        bootstrap_first_admin(
            &pool,
            &state.password,
            "second_admin",
            "محاولة ثانية",
            "StrongPass123!".to_string(),
        )
        .await
        .is_err()
    );

    // 2. Login
    let (st, _, login_body) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "boss_admin", "password": "StrongPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let access_1 = login_body["access_token"].as_str().unwrap().to_string();
    let refresh_1 = login_body["refresh_token"].as_str().unwrap().to_string();

    // /me works
    let (st, _, me_body) =
        send_json(&app, Method::GET, "/api/v1/auth/me", Some(&access_1), None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me_body["id"].as_str().unwrap(), admin_id.to_string());

    // 3. Refresh token rotation
    let (st, _, ref_body) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        None,
        Some(json!({ "refresh_token": refresh_1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let access_2 = ref_body["access_token"].as_str().unwrap().to_string();
    let refresh_2 = ref_body["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(refresh_1, refresh_2);

    // 4. REUSE DETECTION: replaying old `refresh_1` revokes ENTIRE family AND increments token_version!
    let (st, _, reuse_err) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        None,
        Some(json!({ "refresh_token": refresh_1 })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(reuse_err["code"], "SESSION_REVOKED");

    // Both `refresh_2` AND `access_2` MUST now be dead immediately (Zero-Window)!
    let (st, _, err_body) =
        send_json(&app, Method::GET, "/api/v1/auth/me", Some(&access_2), None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["code"], "SESSION_REVOKED");

    let (st, _, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        None,
        Some(json!({ "refresh_token": refresh_2 })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // 5. Login again, then CLI reset_admin_password_cli MUST kill the new access token immediately (ATK-11)
    let (st, _, login2) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "boss_admin", "password": "StrongPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let access_3 = login2["access_token"].as_str().unwrap().to_string();

    reset_admin_password_cli(
        &pool,
        &state.password,
        "boss_admin",
        "NewAdminPass456!".to_string(),
    )
    .await
    .unwrap();

    let (st, _, err_body) =
        send_json(&app, Method::GET, "/api/v1/auth/me", Some(&access_3), None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["code"], "SESSION_REVOKED");
}

#[sqlx::test(migrations = "./migrations")]
async fn full_five_cases_http_lifecycle_idempotency_and_anti_leak_guard(pool: PgPool) {
    let (app, state) = build_test_app(pool.clone()).await;

    // Bootstrap Admin & seed Worker + Opening Cash (100,000 DZD)
    let admin_id = bootstrap_first_admin(
        &pool,
        &state.password,
        "admin_main",
        "المدير",
        "AdminPass123!".to_string(),
    )
    .await
    .unwrap();

    let worker_hash = state
        .password
        .hash_password("WorkerPass123!".to_string())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO users (username, full_name, password_hash, role) VALUES ('worker_1', 'العامل 1', $1, $2)",
    )
    .bind(&worker_hash)
    .bind(UserRole::Worker)
    .execute(&pool)
    .await
    .unwrap();

    let mut tx = pool.begin().await.unwrap();
    JournalEntryBuilder::new(
        JournalEventType::OpeningBalance,
        "رأس مال افتتاحي",
        "OPENING",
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

    // Login both Admin and Worker
    let (_, _, a_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "admin_main", "password": "AdminPass123!" })),
    )
    .await;
    let admin_tok = a_login["access_token"].as_str().unwrap().to_string();

    let (_, _, w_login) = send_json(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "username": "worker_1", "password": "WorkerPass123!" })),
    )
    .await;
    let worker_tok = w_login["access_token"].as_str().unwrap().to_string();

    // 1. Admin creates fabric (2000 cm @ 1000 buy, 1600 sell, paid from cashbox)
    let (st, _, fabric_admin) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "sku": "CR-01",
            "name": "كريب كوري",
            "color": "أسود",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1600,
            "initial_available_cm": 2000,
            "pay_from_cashbox": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let fabric_id = Uuid::parse_str(fabric_admin["id"].as_str().unwrap()).unwrap();
    assert_eq!(fabric_admin["inventory_value_dzd"], 20_000);

    // Worker forbidden from creating fabric
    let (st, _, _) = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/fabrics",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "name": "ممنوع",
            "purchase_price_per_meter_dzd": 1000,
            "sale_price_per_meter_dzd": 1500
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Silent purchase price edit with stock > 0 MUST fail with 422
    let (st, _, err_edit) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/admin/fabrics/{fabric_id}"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "purchase_price_per_meter_dzd": 1200 })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err_edit["code"], "FABRIC_PURCHASE_PRICE_LOCKED");

    // Admin restocks 1000 cm @ 1300/m (13,000 total) -> 3000 cm / 33,000 DZD (MWAC 1100/m)
    let (st, _, restocked) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/fabrics/{fabric_id}/restock"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "added_cm": 1000, "total_cost_dzd": 13000 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(restocked["available_cm"], 3000);
    assert_eq!(restocked["inventory_value_dzd"], 33_000);
    assert_eq!(restocked["purchase_price_per_meter_dzd"], 1100);

    // Worker lists fabrics -> ANTI-LEAK check!
    let (st, _, w_fabrics) = send_json(
        &app,
        Method::GET,
        "/api/v1/fabrics",
        Some(&worker_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_no_secret_keys_leaked(&w_fabrics, "GET /api/v1/fabrics (worker)");

    // 2. CASE 5 — Direct Fabric Sale + Idempotency Replay & Conflict Guard
    let sale_idem = Uuid::now_v7();
    let sale_payload = json!({
        "customer_name": "سارة",
        "items": [{ "fabric_id": fabric_id, "length_cm": 325 }],
        "discount_dzd": 200,
        "discount_reason": "تخفيض زبونة دائمة",
        "cash_paid_dzd": 5000,
        "debt_created_dzd": 0
    });
    let (st, hdrs1, w_sale_1) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/fabric-sale",
        Some(&worker_tok),
        Some(sale_idem),
        Some(sale_payload.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert!(hdrs1.get("idempotent-replayed").is_none());
    assert_eq!(w_sale_1["gross_sale_total_dzd"], 5200);
    assert_eq!(w_sale_1["net_sale_total_dzd"], 5000);
    assert_no_secret_keys_leaked(&w_sale_1, "POST /api/v1/orders/fabric-sale (worker)");

    // Replay same key with reordered JSON keys -> MUST replay without deducting stock twice!
    let reordered_payload = json!({
        "debt_created_dzd": 0,
        "cash_paid_dzd": 5000,
        "discount_reason": "تخفيض زبونة دائمة",
        "discount_dzd": 200,
        "items": [{ "length_cm": 325, "fabric_id": fabric_id }],
        "customer_name": "سارة"
    });
    let (st, hdrs2, w_sale_2) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/fabric-sale",
        Some(&worker_tok),
        Some(sale_idem),
        Some(reordered_payload),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(hdrs2.get("idempotent-replayed").unwrap(), "true");
    assert_eq!(w_sale_1["id"], w_sale_2["id"]);

    // Reuse same key with DIFFERENT payload -> 409 IDEMPOTENCY_KEY_CONFLICT!
    let (st, _, conflict_err) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/fabric-sale",
        Some(&worker_tok),
        Some(sale_idem),
        Some(json!({
            "items": [{ "fabric_id": fabric_id, "length_cm": 200 }],
            "cash_paid_dzd": 3200
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(conflict_err["code"], "IDEMPOTENCY_KEY_CONFLICT");

    // 3. CASE 1 — Multi-Abaya Custom Order -> Additional Deposit -> Ready -> Deliver (Cash + Concession + Credit)
    let (st, _, w_ord1) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/custom",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "نورة بن يوسف",
            "customer_phone": "0661223344",
            "items": [
                { "fabric_id": fabric_id, "length_cm": 300, "tailoring_price_dzd": 2000, "description": "عباية سهرة" },
                { "fabric_id": fabric_id, "length_cm": 350, "tailoring_price_dzd": 2500, "description": "عباية كلاسيكية" }
            ],
            "deposit_paid_dzd": 4000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_no_secret_keys_leaked(&w_ord1, "POST /api/v1/orders/custom (worker)");
    let ord1_id = Uuid::parse_str(w_ord1["id"].as_str().unwrap()).unwrap();
    assert_eq!(w_ord1["fabric_total_dzd"], 10_400);
    assert_eq!(w_ord1["tailoring_total_dzd"], 4_500);
    assert_eq!(w_ord1["total_amount_dzd"], 14_900);

    // Additional deposit +1000 => deposit = 5000, remaining = 9900
    let (st, _, w_ord1_dep) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{ord1_id}/deposits"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "amount_dzd": 1000, "notes": "دفعة ثانية" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(w_ord1_dep["deposit_paid_dzd"], 5000);
    assert_no_secret_keys_leaked(&w_ord1_dep, "POST /deposits (worker)");

    // Mark READY_FOR_PICKUP
    let (st, _, _) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/orders/{ord1_id}/status"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "status": "READY_FOR_PICKUP" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Deliver: 7000 cash + 900 concession + 2000 debt = 9900 remaining
    let (st, _, w_ord1_del) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{ord1_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 7000,
            "delivery_concession_dzd": 900,
            "concession_reason": "تخفيض للزبونة",
            "debt_created_dzd": 2000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(w_ord1_del["status"], "DELIVERED");
    assert_no_secret_keys_leaked(&w_ord1_del, "POST /deliver (worker)");

    // 4. CASE 3 — Tailoring Only (4500 DZD) — hidden 1000 shop cut + 3500 tailor share
    let (st, _, w_c3) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/tailoring-only",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "فاطمة",
            "total_amount_dzd": 4500,
            "deposit_paid_dzd": 0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_no_secret_keys_leaked(&w_c3, "POST /tailoring-only (worker)");
    let c3_id = Uuid::parse_str(w_c3["id"].as_str().unwrap()).unwrap();

    // Admin inspects the same Case 3 order and DOES see the hidden split!
    let (st, _, a_c3) = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/orders/{c3_id}"),
        Some(&admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(a_c3["shop_share_total_dzd"], 1000);
    assert_eq!(a_c3["tailor_share_total_dzd"], 3500);

    // Deliver Case 3 with 1500 concession (exceeds 1000 shop share -> -500 shop loss, tailor still gets 3500)
    let (st, _, w_c3_del) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{c3_id}/deliver"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "delivery_cash_paid_dzd": 3000,
            "delivery_concession_dzd": 1500,
            "concession_reason": "إرضاء زبونة"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_no_secret_keys_leaked(&w_c3_del, "deliver Case 3 (worker)");

    // 5. CASE 2 — Bricole immediate delivery with optional fabric
    let (st, _, w_bric) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/bricole",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "خديجة",
            "description": "تعديل أكمام",
            "tailoring_price_dzd": 700,
            "fabric_items": [{ "fabric_id": fabric_id, "length_cm": 50 }],
            "delivered_immediately": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(w_bric["status"], "DELIVERED");
    assert_no_secret_keys_leaked(&w_bric, "POST /bricole (worker)");

    // 6. Multi-item Order Cancellation: item 1 RETURN_TO_STOCK, item 2 CONVERTED_TO_READY_MADE + partial refund
    let (st, _, w_oc) = send_json(
        &app,
        Method::POST,
        "/api/v1/orders/custom",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "customer_name": "إيمان",
            "items": [
                { "fabric_id": fabric_id, "length_cm": 200, "tailoring_price_dzd": 1500, "description": "عباية أ" },
                { "fabric_id": fabric_id, "length_cm": 300, "tailoring_price_dzd": 2000, "description": "عباية ب" }
            ],
            "deposit_paid_dzd": 2000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let oc_id = Uuid::parse_str(w_oc["id"].as_str().unwrap()).unwrap();
    let oc_item1 = Uuid::parse_str(w_oc["items"][0]["id"].as_str().unwrap()).unwrap();
    let oc_item2 = Uuid::parse_str(w_oc["items"][1]["id"].as_str().unwrap()).unwrap();

    let (st, _, w_cancelled) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/orders/{oc_id}/cancel"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "reason": "إلغاء قبل قص الأولى وبعد خياطة الثانية",
            "deposit_action": "PARTIAL_REFUND",
            "refund_dzd": 500,
            "tailoring_completed": false,
            "fabric_dispositions": [
                { "order_item_id": oc_item1, "action": "RETURN_TO_STOCK" },
                { "order_item_id": oc_item2, "action": "CONVERTED_TO_READY_MADE", "ready_made_title": "عباية جاهزة محولة", "suggested_sale_price_dzd": 7500 }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(w_cancelled["status"], "CANCELLED");
    assert_no_secret_keys_leaked(&w_cancelled, "POST /cancel (worker)");

    // 7. CASE 4 — Produce Ready-Made -> Sell on Credit -> Return Undamaged -> Admin Write-Off
    let (st, _, w_rm) = send_json(
        &app,
        Method::POST,
        "/api/v1/ready-made/produce",
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "fabric_id": fabric_id,
            "length_cm": 300,
            "tailoring_cost_dzd": 2200,
            "title": "عباية جاهزة كريب",
            "size_label": "L",
            "suggested_sale_price_dzd": 7000
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_no_secret_keys_leaked(&w_rm, "POST /ready-made/produce (worker)");
    let rm_id = Uuid::parse_str(w_rm["id"].as_str().unwrap()).unwrap();

    let (st, _, w_rm_sell) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{rm_id}/sell"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "agreed_sale_price_dzd": 6800,
            "cash_paid_dzd": 4000,
            "debt_created_dzd": 2800,
            "customer_name": "مريم"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_no_secret_keys_leaked(&w_rm_sell, "POST /ready-made/sell (worker)");

    // Return undamaged -> refunds 4000 cash + cancels 2800 debt + restores IN_STOCK
    let (st, _, w_rm_ret) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/ready-made/{rm_id}/return"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({
            "return_condition": "IN_STOCK",
            "reason": "المقاس لم يناسب الزبونة"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(w_rm_ret["status"], "IN_STOCK");
    assert_no_secret_keys_leaked(&w_rm_ret, "POST /ready-made/return (worker)");

    // Worker forbidden from write-off; Admin succeeds!
    let (st, _, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/{rm_id}/write-off"),
        Some(&worker_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "محاولة عامل" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _, a_rm_wo) = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/ready-made/{rm_id}/write-off"),
        Some(&admin_tok),
        Some(Uuid::now_v7()),
        Some(json!({ "reason": "تلف بسبب الحبر" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(a_rm_wo["status"], "DAMAGED");

    // FINAL PROOF: ALL 7 CROSS-LEDGER INTEGRITY CHECKS == 0!
    assert_all_7_integrity_zero(&pool, "End of Full Phase 2 HTTP Lifecycle").await;
}
