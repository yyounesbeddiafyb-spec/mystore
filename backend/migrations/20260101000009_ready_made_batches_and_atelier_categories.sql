-- ============================================================================
-- Migration 0009: 2-Stage Ready-Made Production Batches (1210 -> 1232 -> 1220)
--                 and 10-Check Continuous Cross-Ledger Integrity Audit View.
-- ============================================================================

-- 1. Chart of Accounts: dedicated WIP asset for Ready-Made fabric in Atelier
INSERT INTO accounts (code, name_ar, name_en, account_type, normal_side) VALUES
    (1232, 'قماش قيد الإنتاج للجاهز (WIP)', 'Work-In-Progress Ready-Made Fabric Asset', 'ASSET', 'DEBIT')
ON CONFLICT (code) DO NOTHING;

-- 2. Ready-Made Production Batch header
CREATE TABLE IF NOT EXISTS ready_made_batches (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    batch_number        BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    title               TEXT NOT NULL CHECK (length(trim(title)) >= 2),
    status              ready_made_batch_status NOT NULL DEFAULT 'OPEN',
    notes               TEXT,
    opened_by_user_id   UUID NOT NULL REFERENCES users(id),
    opened_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    closed_by_user_id   UUID REFERENCES users(id),
    closed_at           TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_rm_batch_open_closed CHECK (
        (status = 'OPEN' AND closed_at IS NULL AND closed_by_user_id IS NULL)
        OR (status = 'CLOSED' AND closed_at IS NOT NULL AND closed_by_user_id IS NOT NULL)
    )
);
CREATE INDEX IF NOT EXISTS idx_ready_made_batches_status ON ready_made_batches (status, opened_at DESC);

-- 3. Ready-Made Production Batch fabric inputs (1 row per distinct fabric per batch)
CREATE TABLE IF NOT EXISTS ready_made_batch_fabrics (
    id                          UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    batch_id                    UUID NOT NULL REFERENCES ready_made_batches(id),
    fabric_id                   UUID NOT NULL REFERENCES fabrics(id),
    fabric_name_snapshot        TEXT NOT NULL,
    initial_cm                  BIGINT NOT NULL CHECK (initial_cm > 0),
    remaining_cm                BIGINT NOT NULL CHECK (remaining_cm >= 0),
    returned_cm                 BIGINT NOT NULL DEFAULT 0 CHECK (returned_cm >= 0),
    initial_cost_dzd            BIGINT NOT NULL CHECK (initial_cost_dzd >= 0),
    remaining_cost_dzd          BIGINT NOT NULL CHECK (remaining_cost_dzd >= 0),
    returned_cost_dzd           BIGINT NOT NULL DEFAULT 0 CHECK (returned_cost_dzd >= 0),
    purchase_price_snapshot_dzd BIGINT NOT NULL CHECK (purchase_price_snapshot_dzd >= 0),
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (batch_id, fabric_id),
    CONSTRAINT chk_rm_batch_fab_bounds CHECK (
        remaining_cm + returned_cm <= initial_cm
        AND remaining_cost_dzd + returned_cost_dzd <= initial_cost_dzd
        AND (remaining_cm > 0 OR remaining_cost_dzd = 0)
    )
);
CREATE INDEX IF NOT EXISTS idx_rm_batch_fabrics_batch ON ready_made_batch_fabrics (batch_id);
CREATE INDEX IF NOT EXISTS idx_rm_batch_fabrics_fabric ON ready_made_batch_fabrics (fabric_id);

-- 4. Drop dependent views before altering ready_made_abayas.unit_cost_dzd
DROP VIEW IF EXISTS v_accounting_integrity_checks;
DROP VIEW IF EXISTS v_financial_dashboard_summary;

-- 5. Extend ready_made_abayas with batch link, model_style, and waste cost absorption adjustment
ALTER TABLE ready_made_abayas
    ADD COLUMN IF NOT EXISTS batch_id UUID REFERENCES ready_made_batches(id),
    ADD COLUMN IF NOT EXISTS batch_fabric_id UUID REFERENCES ready_made_batch_fabrics(id),
    ADD COLUMN IF NOT EXISTS model_style TEXT,
    ADD COLUMN IF NOT EXISTS fabric_cost_adjustment_dzd BIGINT NOT NULL DEFAULT 0
        CHECK (fabric_cost_adjustment_dzd >= 0);

ALTER TABLE ready_made_abayas
    DROP COLUMN unit_cost_dzd;

ALTER TABLE ready_made_abayas
    ADD COLUMN unit_cost_dzd BIGINT
        GENERATED ALWAYS AS (fabric_cost_dzd + fabric_cost_adjustment_dzd + tailoring_cost_dzd - atelier_retained_dzd) STORED;

CREATE INDEX IF NOT EXISTS idx_ready_made_abayas_batch ON ready_made_abayas (batch_id);

-- 6. Recreate Financial Dashboard View (includes 1232 WIP_READY_MADE_FABRIC in Assets!)
CREATE OR REPLACE VIEW v_financial_dashboard_summary AS
WITH b AS (
    SELECT code, account_type, balance_dzd FROM v_account_balances
),
agg AS (
    SELECT
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1010), 0)::BIGINT AS cashbox_balance_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1100), 0)::BIGINT AS customer_debts_receivable_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1150), 0)::BIGINT AS tailor_advances_receivable_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1210), 0)::BIGINT AS fabric_inventory_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1220), 0)::BIGINT AS ready_made_inventory_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1230), 0)::BIGINT AS wip_fabric_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1232), 0)::BIGINT AS wip_ready_made_fabric_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1235), 0)::BIGINT AS wip_tailoring_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 2100), 0)::BIGINT AS deferred_deposits_liability_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 2200), 0)::BIGINT AS tailor_payable_liability_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 3000), 0)::BIGINT AS owner_capital_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 3100), 0)::BIGINT AS owner_draws_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE account_type = 'REVENUE'), 0)::BIGINT AS gross_revenue_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE account_type = 'CONTRA_REVENUE'), 0)::BIGINT AS contra_revenue_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE account_type = 'EXPENSE'), 0)::BIGINT AS total_expenses_and_cogs_dzd
    FROM b
)
SELECT
    cashbox_balance_dzd,
    customer_debts_receivable_dzd,
    tailor_advances_receivable_dzd,
    fabric_inventory_value_dzd,
    ready_made_inventory_value_dzd,
    wip_fabric_value_dzd,
    wip_ready_made_fabric_value_dzd,
    wip_tailoring_value_dzd,
    (fabric_inventory_value_dzd + ready_made_inventory_value_dzd
     + wip_fabric_value_dzd + wip_ready_made_fabric_value_dzd + wip_tailoring_value_dzd)::BIGINT AS total_inventory_value_dzd,
    deferred_deposits_liability_dzd,
    tailor_payable_liability_dzd,
    owner_capital_dzd,
    owner_draws_dzd,
    (gross_revenue_dzd - contra_revenue_dzd)::BIGINT AS net_revenue_dzd,
    (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd)::BIGINT AS true_net_profit_dzd,
    (
        (cashbox_balance_dzd + customer_debts_receivable_dzd + tailor_advances_receivable_dzd
         + fabric_inventory_value_dzd + ready_made_inventory_value_dzd
         + wip_fabric_value_dzd + wip_ready_made_fabric_value_dzd + wip_tailoring_value_dzd)
        - (deferred_deposits_liability_dzd + tailor_payable_liability_dzd)
        - (owner_capital_dzd - owner_draws_dzd + (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd))
    )::BIGINT AS balance_sheet_discrepancy_dzd
FROM agg;

-- 7. Recreate 10-Check Continuous Cross-Ledger Integrity Audit View (ALL 10 MUST return 0)
CREATE OR REPLACE VIEW v_accounting_integrity_checks AS
SELECT '1_balance_sheet_discrepancy'::TEXT AS check_name,
       balance_sheet_discrepancy_dzd::BIGINT AS discrepancy_dzd
FROM v_financial_dashboard_summary
UNION ALL
SELECT '2_fabric_inventory_subledger_vs_gl_1210'::TEXT,
       (COALESCE((SELECT SUM(inventory_value_dzd) FROM fabrics), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1210))::BIGINT
UNION ALL
SELECT '3_ready_made_subledger_vs_gl_1220'::TEXT,
       (COALESCE((SELECT SUM(unit_cost_dzd) FROM ready_made_abayas WHERE status = 'IN_STOCK'), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1220))::BIGINT
UNION ALL
SELECT '4_customer_debts_subledger_vs_gl_1100'::TEXT,
       (COALESCE((SELECT SUM(remaining_amount_dzd) FROM customer_debts WHERE status IN ('OPEN', 'PARTIALLY_PAID')), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1100))::BIGINT
UNION ALL
SELECT '5_deferred_deposits_subledger_vs_gl_2100'::TEXT,
       (COALESCE((
           SELECT SUM(unapplied_deposit_dzd)
           FROM orders
           WHERE status IN ('IN_PROGRESS', 'READY_FOR_PICKUP', 'PARTIALLY_DELIVERED')
       ), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 2100))::BIGINT
UNION ALL
SELECT '6_tailor_payable_subledger_vs_gl_2200'::TEXT,
       (COALESCE((SELECT SUM(current_payable_dzd) FROM v_tailor_balances), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 2200))::BIGINT
UNION ALL
SELECT '7_tailor_advances_subledger_vs_gl_1150'::TEXT,
       (COALESCE((SELECT SUM(current_advance_dzd) FROM v_tailor_balances), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1150))::BIGINT
UNION ALL
SELECT '8_wip_fabric_subledger_vs_gl_1230'::TEXT,
       (COALESCE((
           SELECT SUM(oi.fabric_cost_total_dzd)
           FROM order_items oi
           WHERE oi.delivered_at IS NULL
             AND oi.item_status IN ('IN_PROGRESS', 'READY', 'IN_ALTERATION')
       ), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1230))::BIGINT
UNION ALL
SELECT '9_wip_tailoring_subledger_vs_gl_1235'::TEXT,
       (COALESCE((SELECT SUM(wip_tailoring_cost_dzd) FROM order_items), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1235))::BIGINT
UNION ALL
SELECT '10_wip_ready_made_fabric_subledger_vs_gl_1232'::TEXT,
       (COALESCE((SELECT SUM(remaining_cost_dzd) FROM ready_made_batch_fabrics), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1232))::BIGINT;
