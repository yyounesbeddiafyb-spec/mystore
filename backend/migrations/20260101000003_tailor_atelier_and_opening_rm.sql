-- ============================================================================
-- Migration 0003: Multi-Tailor Atelier Allocation, Advances (1150),
--                 WIP Tailoring on READY (1235), Monthly Salaries, & Opening Ready-Made
-- ============================================================================

-- 1. Extend Ledger & Tailor Enums (safe inside tx as long as new literals are not inserted here)
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'ORDER_MARKED_READY';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'TAILOR_WORK_ALLOCATED';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'TAILOR_ADVANCE';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'OPENING_READY_MADE';

ALTER TYPE tailor_ledger_type ADD VALUE IF NOT EXISTS 'ALLOCATION_IN';
ALTER TYPE tailor_ledger_type ADD VALUE IF NOT EXISTS 'ALLOCATION_OUT';
ALTER TYPE tailor_ledger_type ADD VALUE IF NOT EXISTS 'ADVANCE';

-- 2. Add Chart of Accounts entries for Tailor Advances (1150) & WIP Tailoring (1235)
INSERT INTO accounts (code, name_ar, name_en, account_type, normal_side) VALUES
    (1150, 'سلف وتسبيقات الخياطين',            'Tailor Advances Receivable',         'ASSET', 'DEBIT'),
    (1235, 'تكلفة خياطة قيد التسليم (WIP)',    'Work-In-Progress Tailoring Asset',   'ASSET', 'DEBIT')
ON CONFLICT (code) DO NOTHING;

-- 3. Shop Settings: optional safety cap for Worker-issued Tailor Advances
ALTER TABLE shop_settings
    ADD COLUMN IF NOT EXISTS max_worker_tailor_advance_dzd BIGINT DEFAULT 10000
        CHECK (max_worker_tailor_advance_dzd IS NULL OR max_worker_tailor_advance_dzd > 0);

-- 4. Orders & Order Items: track WIP Tailoring accrual when order is marked READY_FOR_PICKUP
ALTER TABLE orders
    ADD COLUMN IF NOT EXISTS tailoring_accrued_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS ready_journal_entry_id UUID UNIQUE REFERENCES journal_entries(id);

ALTER TABLE order_items
    ADD COLUMN IF NOT EXISTS wip_tailoring_cost_dzd BIGINT NOT NULL DEFAULT 0
        CHECK (wip_tailoring_cost_dzd >= 0);

-- Backfill tailoring_accrued_at for already delivered/cancelled orders
UPDATE orders
SET tailoring_accrued_at = COALESCE(delivered_at, cancelled_at)
WHERE status = 'DELIVERED'
   OR (status = 'CANCELLED' AND tailor_work_completed = TRUE);

-- 5. Tailor Payouts: distinguish SETTLEMENT (Admin paying positive payable) vs ADVANCE (Admin or Worker)
ALTER TABLE tailor_payouts
    ADD COLUMN IF NOT EXISTS payout_kind TEXT NOT NULL DEFAULT 'SETTLEMENT'
        CHECK (payout_kind IN ('SETTLEMENT', 'ADVANCE'));

-- 6. Ready-Made Abayas: support Opening Stock (no fabric deduction, no tailor payable)
--    AND Atelier Retained adjustment when allocated while IN_STOCK (preserves original snapshot).
--    Drop dependent view temporarily so we can redefine unit_cost_dzd generated expression cleanly.
DROP VIEW IF EXISTS v_accounting_integrity_checks;

ALTER TABLE ready_made_abayas
    ADD COLUMN IF NOT EXISTS is_opening_stock BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS atelier_retained_dzd BIGINT NOT NULL DEFAULT 0
        CHECK (atelier_retained_dzd >= 0);

ALTER TABLE ready_made_abayas
    ALTER COLUMN fabric_id DROP NOT NULL,
    ALTER COLUMN fabric_length_cm DROP NOT NULL;

ALTER TABLE ready_made_abayas
    DROP CONSTRAINT IF EXISTS ready_made_abayas_fabric_length_cm_check;

ALTER TABLE ready_made_abayas
    ADD CONSTRAINT chk_ready_made_opening_or_produced CHECK (
        (is_opening_stock = TRUE AND (fabric_length_cm IS NULL OR fabric_length_cm > 0))
        OR (is_opening_stock = FALSE AND fabric_id IS NOT NULL AND fabric_length_cm IS NOT NULL AND fabric_length_cm > 0)
    ),
    ADD CONSTRAINT chk_ready_made_atelier_retained_bounds CHECK (
        atelier_retained_dzd <= tailoring_cost_dzd
    );

ALTER TABLE ready_made_abayas
    DROP COLUMN unit_cost_dzd;

ALTER TABLE ready_made_abayas
    ADD COLUMN unit_cost_dzd BIGINT
        GENERATED ALWAYS AS (fabric_cost_dzd + tailoring_cost_dzd - atelier_retained_dzd) STORED;

-- 7. Atelier Work Allocations (1 immutable header per allocated order item or ready-made abaya)
CREATE TABLE tailor_work_allocations (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    source_type             TEXT NOT NULL CHECK (source_type IN ('ORDER_ITEM', 'READY_MADE')),
    order_item_id           UUID UNIQUE REFERENCES order_items(id),
    ready_made_abaya_id     UUID UNIQUE REFERENCES ready_made_abayas(id),
    pool_amount_dzd         BIGINT NOT NULL CHECK (pool_amount_dzd > 0),
    piece_rate_total_dzd    BIGINT NOT NULL CHECK (piece_rate_total_dzd >= 0),
    atelier_retained_dzd    BIGINT NOT NULL CHECK (atelier_retained_dzd >= 0),
    credit_offset_account   SMALLINT REFERENCES accounts(code),
    notes                   TEXT,
    journal_entry_id        UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    allocated_by_user_id    UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_alloc_sum CHECK (piece_rate_total_dzd + atelier_retained_dzd = pool_amount_dzd),
    CONSTRAINT chk_alloc_source CHECK (
        (source_type = 'ORDER_ITEM' AND order_item_id IS NOT NULL AND ready_made_abaya_id IS NULL)
        OR (source_type = 'READY_MADE' AND ready_made_abaya_id IS NOT NULL AND order_item_id IS NULL)
    ),
    CONSTRAINT chk_alloc_offset_acct CHECK (
        (atelier_retained_dzd = 0 AND credit_offset_account IS NULL)
        OR (atelier_retained_dzd > 0 AND credit_offset_account IS NOT NULL)
    )
);
CREATE INDEX idx_tailor_allocations_created ON tailor_work_allocations (created_at DESC);

CREATE TABLE tailor_work_allocation_lines (
    id                          UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    allocation_id               UUID NOT NULL REFERENCES tailor_work_allocations(id),
    tailor_id                   UUID NOT NULL REFERENCES tailors(id),
    compensation_type_snapshot  tailor_comp_type NOT NULL
        CHECK (compensation_type_snapshot IN ('PIECE_RATE', 'MONTHLY_SALARY')),
    payable_amount_dzd          BIGINT NOT NULL CHECK (payable_amount_dzd >= 0),
    productivity_value_dzd      BIGINT NOT NULL DEFAULT 0 CHECK (productivity_value_dzd >= 0),
    role_note                   TEXT,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (allocation_id, tailor_id),
    CONSTRAINT chk_alloc_line_comp_payable CHECK (
        (compensation_type_snapshot = 'PIECE_RATE' AND payable_amount_dzd > 0)
        OR (compensation_type_snapshot = 'MONTHLY_SALARY' AND payable_amount_dzd = 0)
    )
);
CREATE INDEX idx_tailor_alloc_lines_tailor ON tailor_work_allocation_lines (tailor_id, created_at DESC);

-- 8. Monthly Tailor Salary Accruals (Append-Only + Duplicate-Month Protection)
CREATE TABLE tailor_monthly_salaries (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    tailor_id               UUID NOT NULL REFERENCES tailors(id),
    salary_month            TEXT NOT NULL CHECK (salary_month ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'),
    gross_salary_dzd        BIGINT NOT NULL CHECK (gross_salary_dzd > 0),
    advances_offset_dzd     BIGINT NOT NULL DEFAULT 0 CHECK (advances_offset_dzd >= 0),
    net_payable_added_dzd   BIGINT NOT NULL CHECK (net_payable_added_dzd >= 0),
    notes                   TEXT,
    journal_entry_id        UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (tailor_id, salary_month),
    CONSTRAINT chk_salary_split CHECK (advances_offset_dzd + net_payable_added_dzd = gross_salary_dzd)
);
CREATE INDEX idx_tailor_salaries_tailor ON tailor_monthly_salaries (tailor_id, salary_month DESC);

-- Append-Only Immutability Triggers on new financial tables
CREATE TRIGGER no_mutate_tailor_work_allocations
    BEFORE UPDATE OR DELETE ON tailor_work_allocations
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_tailor_work_allocation_lines
    BEFORE UPDATE OR DELETE ON tailor_work_allocation_lines
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_tailor_monthly_salaries
    BEFORE UPDATE OR DELETE ON tailor_monthly_salaries
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

-- 9. Update Financial Dashboard View (include 1150 Tailor Advances & 1235 WIP Tailoring in Assets!)
DROP VIEW IF EXISTS v_financial_dashboard_summary;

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
    wip_tailoring_value_dzd,
    (fabric_inventory_value_dzd + ready_made_inventory_value_dzd + wip_fabric_value_dzd + wip_tailoring_value_dzd)::BIGINT AS total_inventory_value_dzd,
    deferred_deposits_liability_dzd,
    tailor_payable_liability_dzd,
    owner_capital_dzd,
    owner_draws_dzd,
    (gross_revenue_dzd - contra_revenue_dzd)::BIGINT AS net_revenue_dzd,
    (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd)::BIGINT AS true_net_profit_dzd,
    (
        (cashbox_balance_dzd + customer_debts_receivable_dzd + tailor_advances_receivable_dzd
         + fabric_inventory_value_dzd + ready_made_inventory_value_dzd
         + wip_fabric_value_dzd + wip_tailoring_value_dzd)
        - (deferred_deposits_liability_dzd + tailor_payable_liability_dzd)
        - (owner_capital_dzd - owner_draws_dzd + (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd))
    )::BIGINT AS balance_sheet_discrepancy_dzd
FROM agg;

-- 10. Upgrade Per-Tailor Balances View (supports both Payable 2200 and Advances 1150)
DROP VIEW IF EXISTS v_tailor_balances;

CREATE OR REPLACE VIEW v_tailor_balances AS
SELECT
    t.id AS tailor_id,
    t.full_name,
    t.phone,
    t.compensation_type,
    t.monthly_salary_dzd,
    t.is_default_pool,
    t.is_active,
    COALESCE(SUM(tle.amount_dzd) FILTER (WHERE tle.amount_dzd > 0), 0)::BIGINT AS total_accrued_dzd,
    COALESCE(ABS(SUM(tle.amount_dzd) FILTER (WHERE tle.amount_dzd < 0)), 0)::BIGINT AS total_paid_or_reversed_dzd,
    COALESCE(SUM(tle.amount_dzd), 0)::BIGINT AS net_balance_dzd,
    GREATEST(COALESCE(SUM(tle.amount_dzd), 0), 0)::BIGINT AS current_payable_dzd,
    GREATEST(-COALESCE(SUM(tle.amount_dzd), 0), 0)::BIGINT AS current_advance_dzd
FROM tailors t
LEFT JOIN tailor_ledger_entries tle ON tle.tailor_id = t.id
GROUP BY t.id, t.full_name, t.phone, t.compensation_type, t.monthly_salary_dzd, t.is_default_pool, t.is_active;

-- 11. Recreate 9-Check Continuous Cross-Ledger Integrity Audit View (ALL 9 MUST return 0)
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
       (COALESCE((SELECT SUM(deposit_paid_dzd) FROM orders WHERE status IN ('IN_PROGRESS', 'READY_FOR_PICKUP')), 0)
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
           JOIN orders o ON o.id = oi.order_id
           WHERE o.status IN ('IN_PROGRESS', 'READY_FOR_PICKUP')
       ), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1230))::BIGINT
UNION ALL
SELECT '9_wip_tailoring_subledger_vs_gl_1235'::TEXT,
       (COALESCE((
           SELECT SUM(oi.wip_tailoring_cost_dzd)
           FROM order_items oi
           JOIN orders o ON o.id = oi.order_id
           WHERE o.status = 'READY_FOR_PICKUP'
       ), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1235))::BIGINT;
