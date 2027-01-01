-- ============================================================================
-- Migration 0006: Per-Item Lifecycle (Ready / Alteration / Partial Delivery / Layaway Hold)
-- ============================================================================

-- 1. Orders: live unapplied deposit pool (2100), cumulative delivered/cancelled totals, hold_until_date
ALTER TABLE orders
    ADD COLUMN IF NOT EXISTS unapplied_deposit_dzd BIGINT NOT NULL DEFAULT 0 CHECK (unapplied_deposit_dzd >= 0),
    ADD COLUMN IF NOT EXISTS delivered_items_total_dzd BIGINT NOT NULL DEFAULT 0 CHECK (delivered_items_total_dzd >= 0),
    ADD COLUMN IF NOT EXISTS cancelled_items_total_dzd BIGINT NOT NULL DEFAULT 0 CHECK (cancelled_items_total_dzd >= 0),
    ADD COLUMN IF NOT EXISTS hold_until_date DATE;

-- Backfill existing orders cleanly
UPDATE orders
SET unapplied_deposit_dzd = CASE
        WHEN status IN ('IN_PROGRESS', 'READY_FOR_PICKUP') THEN deposit_paid_dzd
        ELSE 0
    END,
    delivered_items_total_dzd = CASE
        WHEN status = 'DELIVERED' THEN total_amount_dzd
        ELSE 0
    END,
    cancelled_items_total_dzd = CASE
        WHEN status = 'CANCELLED' THEN total_amount_dzd
        ELSE 0
    END;

-- Upgrade order-level settlement CHECK constraints to support partial delivery + optional cancel of remaining items
ALTER TABLE orders
    DROP CONSTRAINT IF EXISTS chk_order_delivered_settlement,
    DROP CONSTRAINT IF EXISTS chk_order_cancelled_settlement;

ALTER TABLE orders
    ADD CONSTRAINT chk_order_delivered_settlement CHECK (
        status <> 'DELIVERED'
        OR (
            unapplied_deposit_dzd = 0
            AND delivered_items_total_dzd > 0
            AND delivered_items_total_dzd + cancelled_items_total_dzd = total_amount_dzd
            AND deposit_paid_dzd + delivery_cash_paid_dzd + delivery_concession_dzd + debt_created_dzd
                = delivered_items_total_dzd + deposit_refunded_dzd + deposit_forfeited_dzd
            AND delivered_at IS NOT NULL
            AND delivered_by_user_id IS NOT NULL
            AND delivery_journal_entry_id IS NOT NULL
        )
    ),
    ADD CONSTRAINT chk_order_cancelled_settlement CHECK (
        status <> 'CANCELLED'
        OR (
            unapplied_deposit_dzd = 0
            AND delivered_items_total_dzd = 0
            AND deposit_refunded_dzd + deposit_forfeited_dzd = deposit_paid_dzd
            AND cancellation_tailor_payable_dzd <= tailor_share_total_dzd
            AND (tailor_work_completed = TRUE OR cancellation_tailor_payable_dzd = 0)
            AND cancelled_at IS NOT NULL
            AND cancelled_by_user_id IS NOT NULL
            AND cancellation_reason IS NOT NULL
            AND length(trim(cancellation_reason)) >= 3
            AND (
                cancellation_journal_entry_id IS NOT NULL
                OR (deposit_paid_dzd = 0 AND fabric_total_dzd = 0 AND cancellation_tailor_payable_dzd = 0)
            )
        )
    );

-- 2. Order Items: independent per-piece status, accrual stamp, ready/delivery links, alteration tracking
ALTER TABLE order_items
    ADD COLUMN IF NOT EXISTS item_status order_item_status NOT NULL DEFAULT 'IN_PROGRESS',
    ADD COLUMN IF NOT EXISTS tailoring_accrued_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS ready_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS ready_journal_entry_id UUID REFERENCES journal_entries(id),
    ADD COLUMN IF NOT EXISTS delivered_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS delivered_by_user_id UUID REFERENCES users(id),
    ADD COLUMN IF NOT EXISTS delivery_journal_entry_id UUID REFERENCES journal_entries(id),
    ADD COLUMN IF NOT EXISTS alteration_count INTEGER NOT NULL DEFAULT 0 CHECK (alteration_count >= 0),
    ADD COLUMN IF NOT EXISTS last_alteration_note TEXT,
    ADD COLUMN IF NOT EXISTS last_redelivered_at TIMESTAMPTZ;

-- Backfill existing order items from parent orders
UPDATE order_items oi
SET item_status = CASE o.status
        WHEN 'IN_PROGRESS' THEN 'IN_PROGRESS'::order_item_status
        WHEN 'READY_FOR_PICKUP' THEN 'READY'::order_item_status
        WHEN 'DELIVERED' THEN 'DELIVERED'::order_item_status
        WHEN 'CANCELLED' THEN 'CANCELLED'::order_item_status
        ELSE 'IN_PROGRESS'::order_item_status
    END,
    tailoring_accrued_at = CASE
        WHEN o.status IN ('READY_FOR_PICKUP', 'DELIVERED') THEN COALESCE(o.tailoring_accrued_at, o.delivered_at, o.updated_at)
        WHEN o.status = 'CANCELLED' AND o.tailor_work_completed THEN COALESCE(o.tailoring_accrued_at, o.cancelled_at)
        ELSE NULL
    END,
    ready_at = CASE
        WHEN o.status = 'READY_FOR_PICKUP' THEN COALESCE(o.tailoring_accrued_at, o.updated_at)
        ELSE NULL
    END,
    ready_journal_entry_id = CASE
        WHEN o.status = 'READY_FOR_PICKUP' THEN o.ready_journal_entry_id
        ELSE NULL
    END,
    delivered_at = CASE
        WHEN o.status = 'DELIVERED' THEN o.delivered_at
        ELSE NULL
    END,
    delivered_by_user_id = CASE
        WHEN o.status = 'DELIVERED' THEN o.delivered_by_user_id
        ELSE NULL
    END,
    delivery_journal_entry_id = CASE
        WHEN o.status = 'DELIVERED' THEN o.delivery_journal_entry_id
        ELSE NULL
    END
FROM orders o
WHERE o.id = oi.order_id;

CREATE INDEX IF NOT EXISTS idx_order_items_status ON order_items (item_status);
CREATE INDEX IF NOT EXISTS idx_order_items_order_status ON order_items (order_id, item_status);

-- 3. Append-Only Order Delivery Events (records every partial or full delivery settlement & worker concessions)
CREATE TABLE IF NOT EXISTS order_delivery_events (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    order_id                UUID NOT NULL REFERENCES orders(id),
    items_total_dzd         BIGINT NOT NULL CHECK (items_total_dzd > 0),
    -- Net change to order.unapplied_deposit_dzd (negative = deposit consumed; positive = surplus kept as deposit)
    deposit_delta_dzd       BIGINT NOT NULL,
    cash_paid_dzd           BIGINT NOT NULL DEFAULT 0 CHECK (cash_paid_dzd >= 0),
    concession_dzd          BIGINT NOT NULL DEFAULT 0 CHECK (concession_dzd >= 0),
    concession_reason       TEXT,
    debt_created_dzd        BIGINT NOT NULL DEFAULT 0 CHECK (debt_created_dzd >= 0),
    notes                   TEXT,
    journal_entry_id        UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    delivered_by_user_id    UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_order_delivery_event_math CHECK (
        cash_paid_dzd + concession_dzd + debt_created_dzd - deposit_delta_dzd = items_total_dzd
    ),
    CONSTRAINT chk_order_delivery_event_concession_reason CHECK (
        concession_dzd = 0
        OR (concession_reason IS NOT NULL AND length(trim(concession_reason)) >= 3)
    )
);
CREATE INDEX IF NOT EXISTS idx_order_delivery_events_order ON order_delivery_events (order_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_order_delivery_events_concession
    ON order_delivery_events (delivered_by_user_id, created_at DESC)
    WHERE concession_dzd > 0;

CREATE TRIGGER no_mutate_order_delivery_events
    BEFORE UPDATE OR DELETE ON order_delivery_events
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

-- Backfill existing already-delivered orders into order_delivery_events so reports stay 100% consistent
INSERT INTO order_delivery_events (
    order_id, items_total_dzd, deposit_delta_dzd, cash_paid_dzd, concession_dzd,
    concession_reason, debt_created_dzd, notes, journal_entry_id, delivered_by_user_id, created_at
)
SELECT
    o.id,
    o.total_amount_dzd,
    -o.deposit_paid_dzd,
    o.delivery_cash_paid_dzd,
    o.delivery_concession_dzd,
    o.concession_reason,
    o.debt_created_dzd,
    o.notes,
    o.delivery_journal_entry_id,
    COALESCE(o.concession_by_user_id, o.delivered_by_user_id),
    o.delivered_at
FROM orders o
WHERE o.status = 'DELIVERED'
  AND o.delivery_journal_entry_id IS NOT NULL
  AND NOT EXISTS (
      SELECT 1 FROM order_delivery_events e WHERE e.journal_entry_id = o.delivery_journal_entry_id
  );

-- 4. Append-Only Alteration Audit Log (tracks every free rework cycle before or after delivery)
CREATE TABLE IF NOT EXISTS order_item_alteration_logs (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    order_id                UUID NOT NULL REFERENCES orders(id),
    order_item_id           UUID NOT NULL REFERENCES order_items(id),
    event_kind              TEXT NOT NULL CHECK (
        event_kind IN ('SENT_TO_ALTERATION', 'ALTERATION_FINISHED', 'REDELIVERED_AFTER_ALTERATION')
    ),
    was_delivered_before    BOOLEAN NOT NULL DEFAULT FALSE,
    reason_note             TEXT,
    actor_user_id           UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_order_item_alterations_item
    ON order_item_alteration_logs (order_item_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_order_item_alterations_order
    ON order_item_alteration_logs (order_id, created_at DESC);

CREATE TRIGGER no_mutate_order_item_alteration_logs
    BEFORE UPDATE OR DELETE ON order_item_alteration_logs
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

-- 5. Upgrade 9-Check Accounting Integrity View for Partial Delivery & Per-Item Lifecycle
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
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1235))::BIGINT;
