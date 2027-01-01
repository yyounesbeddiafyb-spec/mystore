-- ============================================================================
-- MYSTORE — PostgreSQL 16+ Accounting, Inventory & Operations Schema
-- Zero-Float Policy: DZD as BIGINT, Lengths as INTEGER/BIGINT (cm), Rates as bps
-- ============================================================================

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ----------------------------------------------------------------------------
-- 1. Utility Functions: RFC 9562 UUIDv7 & Deterministic Integer Math
-- ----------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION gen_uuid_v7()
RETURNS UUID
LANGUAGE plpgsql
VOLATILE
AS $$
DECLARE
    unix_ts_ms BYTEA;
    uuid_bytes BYTEA;
BEGIN
    unix_ts_ms := substring(int8send(floor(extract(epoch FROM clock_timestamp()) * 1000)::BIGINT) FROM 3 FOR 6);
    uuid_bytes := unix_ts_ms || gen_random_bytes(10);
    -- Set version 7 (0111)
    uuid_bytes := set_byte(uuid_bytes, 6, (get_byte(uuid_bytes, 6) & 15) | 112);
    -- Set variant RFC 4122 (10xx)
    uuid_bytes := set_byte(uuid_bytes, 8, (get_byte(uuid_bytes, 8) & 63) | 128);
    RETURN encode(uuid_bytes, 'hex')::UUID;
END;
$$;

-- Deterministic Round Half-Up: (length_cm * price_per_meter_dzd + 50) / 100
CREATE OR REPLACE FUNCTION calc_fabric_amount_dzd(
    p_length_cm BIGINT,
    p_price_per_meter_dzd BIGINT
) RETURNS BIGINT
LANGUAGE plpgsql
IMMUTABLE STRICT
AS $$
BEGIN
    IF p_length_cm < 0 OR p_price_per_meter_dzd < 0 THEN
        RAISE EXCEPTION 'Negative values not allowed: length_cm=%, price=%', p_length_cm, p_price_per_meter_dzd;
    END IF;
    RETURN TRUNC(((p_length_cm::NUMERIC * p_price_per_meter_dzd::NUMERIC) + 50) / 100)::BIGINT;
END;
$$;

-- Zero-Drift MWAC Deduction: Exact remaining book value on full depletion;
-- Uses NUMERIC numerator to guarantee zero BIGINT multiplication overflow.
CREATE OR REPLACE FUNCTION calc_mwac_deduction_dzd(
    p_qty_cm BIGINT,
    p_available_cm BIGINT,
    p_inventory_value_dzd BIGINT
) RETURNS BIGINT
LANGUAGE plpgsql
IMMUTABLE STRICT
AS $$
BEGIN
    IF p_qty_cm <= 0 OR p_available_cm <= 0 OR p_qty_cm > p_available_cm OR p_inventory_value_dzd < 0 THEN
        RAISE EXCEPTION 'Invalid MWAC deduction: qty_cm=%, available_cm=%, val=%',
            p_qty_cm, p_available_cm, p_inventory_value_dzd;
    END IF;
    IF p_qty_cm = p_available_cm THEN
        RETURN p_inventory_value_dzd;
    END IF;
    RETURN LEAST(
        p_inventory_value_dzd,
        TRUNC(
            ((p_qty_cm::NUMERIC * p_inventory_value_dzd::NUMERIC) + (p_available_cm / 2)::NUMERIC)
            / p_available_cm::NUMERIC
        )::BIGINT
    );
END;
$$;

-- Deterministic Basis Points Share (Round Half-Up)
CREATE OR REPLACE FUNCTION calc_bps_share_dzd(
    p_amount_dzd BIGINT,
    p_bps INTEGER
) RETURNS BIGINT
LANGUAGE plpgsql
IMMUTABLE STRICT
AS $$
BEGIN
    IF p_amount_dzd < 0 OR p_bps < 0 OR p_bps > 10000 THEN
        RAISE EXCEPTION 'Invalid bps calculation: amount=%, bps=%', p_amount_dzd, p_bps;
    END IF;
    RETURN TRUNC(((p_amount_dzd::NUMERIC * p_bps::NUMERIC) + 5000) / 10000)::BIGINT;
END;
$$;

-- ----------------------------------------------------------------------------
-- 2. ENUM Types
-- ----------------------------------------------------------------------------

CREATE TYPE user_role AS ENUM ('ADMIN', 'WORKER');
CREATE TYPE account_type AS ENUM ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'CONTRA_REVENUE', 'EXPENSE');
CREATE TYPE normal_balance_side AS ENUM ('DEBIT', 'CREDIT');

CREATE TYPE journal_event_type AS ENUM (
    'OPENING_BALANCE',
    'OWNER_INJECTION',
    'OWNER_DRAW',
    'FABRIC_RESTOCK',
    'INVENTORY_REVALUATION',
    'FABRIC_SALE',
    'ORDER_CREATED_DEPOSIT',
    'ORDER_ADDITIONAL_DEPOSIT',
    'ORDER_DELIVERED',
    'ORDER_CANCELLED',
    'READY_MADE_PRODUCED',
    'READY_MADE_SOLD',
    'READY_MADE_DAMAGED',
    'READY_MADE_RETURNED',
    'DEBT_REPAYMENT',
    'DEBT_WRITEOFF',
    'OPERATING_EXPENSE',
    'TAILOR_SALARY_ACCRUAL',
    'TAILOR_PAYOUT',
    'CASHBOX_SHORTAGE',
    'CASHBOX_OVERAGE',
    'REVERSAL'
);

CREATE TYPE order_type AS ENUM ('CUSTOM_ORDER', 'BRICOLE', 'TAILORING_ONLY');
CREATE TYPE order_status AS ENUM ('IN_PROGRESS', 'READY_FOR_PICKUP', 'DELIVERED', 'CANCELLED');
CREATE TYPE tailoring_share_mode AS ENUM ('FIXED_DZD', 'PERCENTAGE_BPS');
CREATE TYPE cancellation_fabric_action AS ENUM ('NONE', 'RETURN_TO_STOCK', 'SPOILED_CUT_LOSS', 'CONVERTED_TO_READY_MADE');
CREATE TYPE ready_made_status AS ENUM ('IN_STOCK', 'SOLD', 'DAMAGED');

CREATE TYPE fabric_movement_type AS ENUM (
    'OPENING',
    'RESTOCK',
    'FABRIC_SALE',
    'ORDER_ALLOCATION',
    'ORDER_CANCEL_RETURN',
    'READY_MADE_PRODUCTION',
    'ADJUSTMENT_IN',
    'ADJUSTMENT_OUT',
    'REVERSAL'
);

CREATE TYPE debt_source_type AS ENUM ('ORDER', 'READY_MADE_SALE', 'FABRIC_SALE', 'OPENING_BALANCE');
CREATE TYPE debt_status AS ENUM ('OPEN', 'PARTIALLY_PAID', 'PAID', 'WRITTEN_OFF', 'CANCELLED');

CREATE TYPE payment_kind AS ENUM (
    'DEPOSIT',
    'ADDITIONAL_DEPOSIT',
    'DELIVERY_SETTLEMENT',
    'DEPOSIT_REFUND',
    'DEBT_REPAYMENT',
    'FABRIC_SALE_PAYMENT',
    'READY_MADE_PAYMENT',
    'READY_MADE_REFUND'
);

CREATE TYPE tailor_comp_type AS ENUM ('UNIFIED_POOL', 'PIECE_RATE', 'MONTHLY_SALARY');
CREATE TYPE tailor_ledger_type AS ENUM (
    'OPENING',
    'ORDER_ACCRUAL',
    'READY_MADE_ACCRUAL',
    'MONTHLY_SALARY_ACCRUAL',
    'PAYOUT',
    'REVERSAL'
);

CREATE TYPE expense_category AS ENUM (
    'SUPPLIES_THREAD_BUTTONS',
    'RENT',
    'UTILITIES_ELECTRICITY_WATER',
    'SALARIES_STAFF',
    'MAINTENANCE',
    'TRANSPORT',
    'MARKETING',
    'OTHER'
);

CREATE TYPE reconciliation_status AS ENUM ('BALANCED', 'SHORTAGE', 'OVERAGE');

-- ----------------------------------------------------------------------------
-- 3. Domain A: Identity, Settings, Idempotency & Audit Logs
-- ----------------------------------------------------------------------------

CREATE TABLE users (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    username                TEXT NOT NULL UNIQUE,
    full_name               TEXT NOT NULL,
    password_hash           TEXT NOT NULL,
    role                    user_role NOT NULL,
    is_active               BOOLEAN NOT NULL DEFAULT TRUE,
    token_version           INTEGER NOT NULL DEFAULT 1 CHECK (token_version >= 1),
    must_change_password    BOOLEAN NOT NULL DEFAULT FALSE,
    last_login_at           TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_users_username_len CHECK (length(trim(username)) >= 3)
);

CREATE TABLE refresh_tokens (
    id              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    family_id       UUID NOT NULL,
    token_hash      CHAR(64) NOT NULL UNIQUE,
    replaced_by_id  UUID REFERENCES refresh_tokens(id),
    revoked_at      TIMESTAMPTZ,
    expires_at      TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_refresh_tokens_user_family ON refresh_tokens (user_id, family_id);
CREATE INDEX idx_refresh_tokens_expires ON refresh_tokens (expires_at);

CREATE TABLE system_bootstrap_state (
    id                  SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    completed_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    initial_admin_id    UUID NOT NULL REFERENCES users(id)
);

CREATE TABLE shop_settings (
    id                              SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    shop_name                       TEXT NOT NULL DEFAULT 'محل الأقمشة وخياطة العبايات',
    currency_code                   CHAR(3) NOT NULL DEFAULT 'DZD' CHECK (currency_code = 'DZD'),
    tailoring_only_share_mode       tailoring_share_mode NOT NULL DEFAULT 'FIXED_DZD',
    tailoring_only_share_fixed_dzd  BIGINT NOT NULL DEFAULT 1000 CHECK (tailoring_only_share_fixed_dzd >= 0),
    tailoring_only_share_bps        INTEGER NOT NULL DEFAULT 2000 CHECK (tailoring_only_share_bps BETWEEN 0 AND 10000),
    -- Optional worker operational caps (strictly tied to public total_amount_dzd, NEVER shop_share_dzd)
    max_worker_concession_bps       INTEGER CHECK (max_worker_concession_bps IS NULL OR max_worker_concession_bps BETWEEN 0 AND 10000),
    max_worker_expense_dzd          BIGINT CHECK (max_worker_expense_dzd IS NULL OR max_worker_expense_dzd > 0),
    allow_credit_on_fabric_sale     BOOLEAN NOT NULL DEFAULT TRUE,
    allow_credit_on_ready_made      BOOLEAN NOT NULL DEFAULT TRUE,
    allow_negative_cashbox          BOOLEAN NOT NULL DEFAULT FALSE,
    updated_by_user_id              UUID REFERENCES users(id),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE idempotency_keys (
    actor_user_id       UUID NOT NULL REFERENCES users(id),
    idempotency_key     UUID NOT NULL,
    endpoint            TEXT NOT NULL,
    request_hash        CHAR(64) NOT NULL,
    response_status     SMALLINT,
    response_body       JSONB,
    resource_id         UUID,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at          TIMESTAMPTZ NOT NULL DEFAULT (NOW() + INTERVAL '30 days'),
    PRIMARY KEY (actor_user_id, idempotency_key)
);
CREATE INDEX idx_idempotency_expires_at ON idempotency_keys (expires_at);

CREATE TABLE audit_logs (
    id              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    actor_user_id   UUID REFERENCES users(id),
    action          TEXT NOT NULL,
    entity_type     TEXT NOT NULL,
    entity_id       UUID,
    reason          TEXT,
    before_state    JSONB,
    after_state     JSONB,
    ip_address      INET,
    user_agent      TEXT,
    request_id      TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_audit_logs_entity ON audit_logs (entity_type, entity_id, created_at DESC);
CREATE INDEX idx_audit_logs_actor ON audit_logs (actor_user_id, created_at DESC);

-- ----------------------------------------------------------------------------
-- 4. Domain B: Core Double-Entry Accounting Ledger (Immutable Append-Only)
-- ----------------------------------------------------------------------------

CREATE TABLE accounts (
    code            SMALLINT PRIMARY KEY,
    name_ar         TEXT NOT NULL,
    name_en         TEXT NOT NULL,
    account_type    account_type NOT NULL,
    normal_side     normal_balance_side NOT NULL,
    is_system       BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE journal_entries (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    entry_number            BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    event_type              journal_event_type NOT NULL,
    entry_date              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    description             TEXT NOT NULL,
    reference_type          TEXT NOT NULL,
    reference_id            UUID,
    reversal_of_entry_id    UUID REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    -- Intentionally NO FK to idempotency_keys so 30-day retention cleanup never fails against immutable journal_entries
    idempotency_key         UUID,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_journal_reversal_flag CHECK (
        (event_type = 'REVERSAL' AND reversal_of_entry_id IS NOT NULL)
        OR (event_type <> 'REVERSAL' AND reversal_of_entry_id IS NULL)
    )
);
CREATE UNIQUE INDEX uq_journal_single_reversal
    ON journal_entries (reversal_of_entry_id)
    WHERE reversal_of_entry_id IS NOT NULL;
CREATE INDEX idx_journal_entries_date ON journal_entries (entry_date DESC);
CREATE INDEX idx_journal_entries_ref ON journal_entries (reference_type, reference_id);
CREATE INDEX idx_journal_entries_idempotency
    ON journal_entries (created_by_user_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE TABLE journal_lines (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    journal_entry_id    UUID NOT NULL REFERENCES journal_entries(id),
    account_code        SMALLINT NOT NULL REFERENCES accounts(code),
    debit_dzd           BIGINT NOT NULL DEFAULT 0 CHECK (debit_dzd >= 0),
    credit_dzd          BIGINT NOT NULL DEFAULT 0 CHECK (credit_dzd >= 0),
    memo                TEXT,
    CONSTRAINT chk_journal_line_one_sided CHECK (
        (debit_dzd > 0 AND credit_dzd = 0) OR (credit_dzd > 0 AND debit_dzd = 0)
    )
);
CREATE INDEX idx_journal_lines_entry ON journal_lines (journal_entry_id);
CREATE INDEX idx_journal_lines_account ON journal_lines (account_code, journal_entry_id);
-- Fast covering index for Cashbox (1010) non-negativity guard & daily ledger scans
CREATE INDEX idx_journal_lines_cashbox
    ON journal_lines (journal_entry_id)
    INCLUDE (debit_dzd, credit_dzd)
    WHERE account_code = 1010;

-- ----------------------------------------------------------------------------
-- 5. Domain C: Tailors (Phase 1 Unified Pool -> Phase 2 Multi-Tailor Ready)
-- ----------------------------------------------------------------------------

CREATE TABLE tailors (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    full_name           TEXT NOT NULL,
    phone               TEXT,
    compensation_type   tailor_comp_type NOT NULL DEFAULT 'PIECE_RATE',
    monthly_salary_dzd  BIGINT CHECK (monthly_salary_dzd IS NULL OR monthly_salary_dzd > 0),
    is_default_pool     BOOLEAN NOT NULL DEFAULT FALSE,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_tailor_salary_type CHECK (
        (compensation_type = 'MONTHLY_SALARY' AND monthly_salary_dzd IS NOT NULL)
        OR (compensation_type <> 'MONTHLY_SALARY' AND monthly_salary_dzd IS NULL)
    )
);
CREATE UNIQUE INDEX uq_tailors_single_default_pool
    ON tailors (is_default_pool)
    WHERE is_default_pool = TRUE;

CREATE TABLE tailor_payouts (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    tailor_id           UUID NOT NULL REFERENCES tailors(id),
    amount_dzd          BIGINT NOT NULL CHECK (amount_dzd > 0),
    notes               TEXT,
    journal_entry_id    UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    paid_by_user_id     UUID NOT NULL REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_tailor_payouts_tailor ON tailor_payouts (tailor_id, created_at DESC);

-- ----------------------------------------------------------------------------
-- 6. Domain D: Fabrics, Price History, Restocks, Movements & Direct Sales
-- ----------------------------------------------------------------------------

CREATE TABLE fabrics (
    id                              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    sku                             TEXT UNIQUE,
    name                            TEXT NOT NULL,
    color                           TEXT,
    supplier_note                   TEXT,
    purchase_price_per_meter_dzd    BIGINT NOT NULL CHECK (purchase_price_per_meter_dzd >= 0),
    sale_price_per_meter_dzd        BIGINT NOT NULL CHECK (sale_price_per_meter_dzd >= 0),
    available_cm                    BIGINT NOT NULL DEFAULT 0 CHECK (available_cm >= 0),
    inventory_value_dzd             BIGINT NOT NULL DEFAULT 0 CHECK (inventory_value_dzd >= 0),
    low_stock_threshold_cm          BIGINT NOT NULL DEFAULT 500 CHECK (low_stock_threshold_cm >= 0),
    is_active                       BOOLEAN NOT NULL DEFAULT TRUE,
    version                         INTEGER NOT NULL DEFAULT 1,
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_fabric_zero_cm_zero_val CHECK (
        (available_cm = 0 AND inventory_value_dzd = 0)
        OR (available_cm > 0 AND inventory_value_dzd >= 0)
    )
);
CREATE INDEX idx_fabrics_active_name ON fabrics (is_active, name);

CREATE TABLE fabric_price_history (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    fabric_id               UUID NOT NULL REFERENCES fabrics(id),
    change_source           TEXT NOT NULL CHECK (change_source IN ('INITIAL', 'RESTOCK_MWAC', 'MANUAL_SALE_PRICE_EDIT', 'REVALUATION')),
    old_purchase_price_dzd  BIGINT,
    new_purchase_price_dzd  BIGINT NOT NULL,
    old_sale_price_dzd      BIGINT,
    new_sale_price_dzd      BIGINT NOT NULL,
    reason                  TEXT,
    changed_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_fabric_price_history_fabric ON fabric_price_history (fabric_id, created_at DESC);

CREATE TABLE fabric_restocks (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    fabric_id               UUID NOT NULL REFERENCES fabrics(id),
    added_cm                BIGINT NOT NULL CHECK (added_cm > 0),
    unit_purchase_price_dzd BIGINT NOT NULL CHECK (unit_purchase_price_dzd > 0),
    total_cost_dzd          BIGINT NOT NULL CHECK (total_cost_dzd > 0),
    supplier_name           TEXT,
    notes                   TEXT,
    journal_entry_id        UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_fabric_restocks_fabric ON fabric_restocks (fabric_id, created_at DESC);

CREATE TABLE fabric_movements (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    fabric_id               UUID NOT NULL REFERENCES fabrics(id),
    movement_type           fabric_movement_type NOT NULL,
    delta_cm                BIGINT NOT NULL CHECK (delta_cm <> 0),
    balance_after_cm        BIGINT NOT NULL CHECK (balance_after_cm >= 0),
    cost_delta_dzd          BIGINT NOT NULL,
    value_after_dzd         BIGINT NOT NULL CHECK (value_after_dzd >= 0),
    unit_cost_snapshot_dzd  BIGINT NOT NULL CHECK (unit_cost_snapshot_dzd >= 0),
    reference_type          TEXT NOT NULL,
    reference_id            UUID,
    reversal_of_movement_id UUID REFERENCES fabric_movements(id),
    journal_entry_id        UUID NOT NULL REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_fabric_movements_fabric ON fabric_movements (fabric_id, created_at DESC);
CREATE INDEX idx_fabric_movements_ref ON fabric_movements (reference_type, reference_id);

-- ----------------------------------------------------------------------------
-- 7. Domain E: Customers, Orders (Cases 1, 2, 3) & Direct Fabric Sales (Case 5)
-- ----------------------------------------------------------------------------

CREATE TABLE customers (
    id          UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    full_name   TEXT NOT NULL,
    phone       TEXT,
    notes       TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_customer_name_not_blank CHECK (length(trim(full_name)) >= 2)
);
CREATE INDEX idx_customers_phone ON customers (phone) WHERE phone IS NOT NULL;
CREATE INDEX idx_customers_name ON customers (full_name);

CREATE TABLE fabric_sales (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    sale_number             BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    customer_id             UUID REFERENCES customers(id),
    fabric_cost_total_dzd   BIGINT NOT NULL CHECK (fabric_cost_total_dzd >= 0),
    gross_sale_total_dzd    BIGINT NOT NULL CHECK (gross_sale_total_dzd > 0),
    discount_dzd            BIGINT NOT NULL DEFAULT 0 CHECK (discount_dzd >= 0),
    discount_reason         TEXT,
    discount_by_user_id     UUID REFERENCES users(id),
    net_sale_total_dzd      BIGINT NOT NULL CHECK (net_sale_total_dzd >= 0),
    cash_paid_dzd           BIGINT NOT NULL CHECK (cash_paid_dzd >= 0),
    debt_created_dzd        BIGINT NOT NULL DEFAULT 0 CHECK (debt_created_dzd >= 0),
    journal_entry_id        UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_fabric_sale_math CHECK (
        net_sale_total_dzd = gross_sale_total_dzd - discount_dzd
        AND cash_paid_dzd + debt_created_dzd = net_sale_total_dzd
    ),
    CONSTRAINT chk_fabric_sale_discount_audit CHECK (
        discount_dzd = 0
        OR (discount_by_user_id IS NOT NULL AND discount_reason IS NOT NULL AND length(trim(discount_reason)) >= 3)
    ),
    CONSTRAINT chk_fabric_sale_debt_customer CHECK (
        debt_created_dzd = 0 OR customer_id IS NOT NULL
    )
);
CREATE INDEX idx_fabric_sales_created ON fabric_sales (created_at DESC);

CREATE TABLE fabric_sale_items (
    id                              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    fabric_sale_id                  UUID NOT NULL REFERENCES fabric_sales(id),
    item_index                      SMALLINT NOT NULL CHECK (item_index > 0),
    fabric_id                       UUID NOT NULL REFERENCES fabrics(id),
    fabric_name_snapshot            TEXT NOT NULL,
    length_cm                       INTEGER NOT NULL CHECK (length_cm > 0),
    purchase_price_snapshot_dzd     BIGINT NOT NULL CHECK (purchase_price_snapshot_dzd >= 0),
    sale_price_snapshot_dzd         BIGINT NOT NULL CHECK (sale_price_snapshot_dzd >= 0),
    fabric_cost_total_dzd           BIGINT NOT NULL CHECK (fabric_cost_total_dzd >= 0),
    line_sale_total_dzd             BIGINT NOT NULL CHECK (line_sale_total_dzd > 0),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (fabric_sale_id, item_index)
);
CREATE INDEX idx_fabric_sale_items_sale ON fabric_sale_items (fabric_sale_id);
CREATE INDEX idx_fabric_sale_items_fabric ON fabric_sale_items (fabric_id);

CREATE TABLE orders (
    id                              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    order_number                    BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    order_type                      order_type NOT NULL,
    status                          order_status NOT NULL DEFAULT 'IN_PROGRESS',
    customer_id                     UUID NOT NULL REFERENCES customers(id),
    customer_name_snapshot          TEXT NOT NULL,
    customer_phone_snapshot         TEXT,
    -- Financial Separation (Fabric vs Tailoring)
    fabric_total_dzd                BIGINT NOT NULL DEFAULT 0 CHECK (fabric_total_dzd >= 0),
    tailoring_total_dzd             BIGINT NOT NULL DEFAULT 0 CHECK (tailoring_total_dzd >= 0),
    total_amount_dzd                BIGINT NOT NULL CHECK (total_amount_dzd > 0),
    -- Hidden Shop Share vs Tailor Share (Never exposed to WORKER role)
    shop_share_total_dzd            BIGINT NOT NULL DEFAULT 0 CHECK (shop_share_total_dzd >= 0),
    tailor_share_total_dzd          BIGINT NOT NULL DEFAULT 0 CHECK (tailor_share_total_dzd >= 0),
    -- Settlement & Deposits
    deposit_paid_dzd                BIGINT NOT NULL DEFAULT 0 CHECK (deposit_paid_dzd >= 0),
    delivery_cash_paid_dzd          BIGINT NOT NULL DEFAULT 0 CHECK (delivery_cash_paid_dzd >= 0),
    delivery_concession_dzd         BIGINT NOT NULL DEFAULT 0 CHECK (delivery_concession_dzd >= 0),
    debt_created_dzd                BIGINT NOT NULL DEFAULT 0 CHECK (debt_created_dzd >= 0),
    -- Concession Audit
    concession_by_user_id           UUID REFERENCES users(id),
    concession_at                   TIMESTAMPTZ,
    concession_reason               TEXT,
    -- Lifecycle Timestamps & Journal Links
    due_date                        DATE,
    notes                           TEXT,
    delivered_at                    TIMESTAMPTZ,
    delivered_by_user_id            UUID REFERENCES users(id),
    delivery_journal_entry_id       UUID UNIQUE REFERENCES journal_entries(id),
    -- Cancellation Fields
    cancelled_at                    TIMESTAMPTZ,
    cancelled_by_user_id            UUID REFERENCES users(id),
    cancellation_reason             TEXT,
    deposit_refunded_dzd            BIGINT NOT NULL DEFAULT 0 CHECK (deposit_refunded_dzd >= 0),
    deposit_forfeited_dzd           BIGINT NOT NULL DEFAULT 0 CHECK (deposit_forfeited_dzd >= 0),
    tailor_work_completed           BOOLEAN NOT NULL DEFAULT FALSE,
    cancellation_tailor_payable_dzd BIGINT NOT NULL DEFAULT 0 CHECK (cancellation_tailor_payable_dzd >= 0),
    cancellation_journal_entry_id   UUID UNIQUE REFERENCES journal_entries(id),
    -- Metadata
    created_by_user_id              UUID NOT NULL REFERENCES users(id),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_order_totals CHECK (
        total_amount_dzd = fabric_total_dzd + tailoring_total_dzd
        AND shop_share_total_dzd + tailor_share_total_dzd = tailoring_total_dzd
        AND deposit_paid_dzd <= total_amount_dzd
    ),
    CONSTRAINT chk_order_tailoring_only_no_fabric CHECK (
        order_type <> 'TAILORING_ONLY' OR fabric_total_dzd = 0
    ),
    CONSTRAINT chk_order_concession_audit CHECK (
        delivery_concession_dzd = 0
        OR (
            concession_by_user_id IS NOT NULL
            AND concession_at IS NOT NULL
            AND concession_reason IS NOT NULL
            AND length(trim(concession_reason)) >= 3
        )
    ),
    CONSTRAINT chk_order_delivered_settlement CHECK (
        status <> 'DELIVERED'
        OR (
            deposit_paid_dzd + delivery_cash_paid_dzd + delivery_concession_dzd + debt_created_dzd = total_amount_dzd
            AND delivered_at IS NOT NULL
            AND delivered_by_user_id IS NOT NULL
            AND delivery_journal_entry_id IS NOT NULL
        )
    ),
    CONSTRAINT chk_order_cancelled_settlement CHECK (
        status <> 'CANCELLED'
        OR (
            deposit_refunded_dzd + deposit_forfeited_dzd = deposit_paid_dzd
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
    )
);
CREATE INDEX idx_orders_status_due ON orders (status, due_date);
CREATE INDEX idx_orders_customer ON orders (customer_id, created_at DESC);
CREATE INDEX idx_orders_created ON orders (created_at DESC);

CREATE TABLE order_items (
    id                                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    order_id                            UUID NOT NULL REFERENCES orders(id),
    item_index                          SMALLINT NOT NULL CHECK (item_index > 0),
    description                         TEXT NOT NULL,
    measurements                        JSONB NOT NULL DEFAULT '{}'::JSONB,
    -- Fabric Snapshot (Optional for BRICOLE, NULL for TAILORING_ONLY)
    fabric_id                           UUID REFERENCES fabrics(id),
    fabric_name_snapshot                TEXT,
    length_cm                           INTEGER NOT NULL DEFAULT 0 CHECK (length_cm >= 0),
    fabric_purchase_price_snapshot_dzd  BIGINT NOT NULL DEFAULT 0 CHECK (fabric_purchase_price_snapshot_dzd >= 0),
    fabric_sale_price_snapshot_dzd      BIGINT NOT NULL DEFAULT 0 CHECK (fabric_sale_price_snapshot_dzd >= 0),
    fabric_cost_total_dzd               BIGINT NOT NULL DEFAULT 0 CHECK (fabric_cost_total_dzd >= 0),
    fabric_sale_total_dzd               BIGINT NOT NULL DEFAULT 0 CHECK (fabric_sale_total_dzd >= 0),
    -- Tailoring & Hidden Shop Share Snapshot
    tailor_id                           UUID NOT NULL REFERENCES tailors(id),
    tailoring_price_dzd                 BIGINT NOT NULL DEFAULT 0 CHECK (tailoring_price_dzd >= 0),
    shop_share_mode_snapshot            tailoring_share_mode,
    shop_share_param_snapshot           INTEGER,
    shop_share_dzd                      BIGINT NOT NULL DEFAULT 0 CHECK (shop_share_dzd >= 0),
    tailor_share_dzd                    BIGINT NOT NULL DEFAULT 0 CHECK (tailor_share_dzd >= 0),
    -- Cancellation Fabric & Tailor Outcome
    cancellation_fabric_action          cancellation_fabric_action NOT NULL DEFAULT 'NONE',
    tailor_work_completed               BOOLEAN NOT NULL DEFAULT FALSE,
    cancellation_tailor_payable_dzd     BIGINT NOT NULL DEFAULT 0 CHECK (cancellation_tailor_payable_dzd >= 0),
    created_at                          TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (order_id, item_index),
    CONSTRAINT chk_order_item_fabric_consistency CHECK (
        (fabric_id IS NULL AND length_cm = 0 AND fabric_cost_total_dzd = 0 AND fabric_sale_total_dzd = 0)
        OR (fabric_id IS NOT NULL AND length_cm > 0 AND fabric_name_snapshot IS NOT NULL)
    ),
    CONSTRAINT chk_order_item_tailor_split CHECK (
        shop_share_dzd + tailor_share_dzd = tailoring_price_dzd
        AND cancellation_tailor_payable_dzd <= tailor_share_dzd
        AND (tailor_work_completed = TRUE OR cancellation_tailor_payable_dzd = 0)
    )
);
CREATE INDEX idx_order_items_order ON order_items (order_id);
CREATE INDEX idx_order_items_tailor ON order_items (tailor_id);

-- ----------------------------------------------------------------------------
-- 8. Domain F: Ready-Made Abayas (Case 4 — Stock Transformation & Sales)
-- ----------------------------------------------------------------------------

CREATE TABLE ready_made_abayas (
    id                                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    sku                                 TEXT UNIQUE,
    title                               TEXT NOT NULL,
    size_label                          TEXT,
    color                               TEXT,
    status                              ready_made_status NOT NULL DEFAULT 'IN_STOCK',
    -- Production Cost Snapshot
    fabric_id                           UUID NOT NULL REFERENCES fabrics(id),
    fabric_name_snapshot                TEXT NOT NULL,
    fabric_length_cm                    INTEGER NOT NULL CHECK (fabric_length_cm > 0),
    fabric_purchase_price_snapshot_dzd  BIGINT NOT NULL CHECK (fabric_purchase_price_snapshot_dzd >= 0),
    fabric_cost_dzd                     BIGINT NOT NULL CHECK (fabric_cost_dzd >= 0),
    tailor_id                           UUID NOT NULL REFERENCES tailors(id),
    tailoring_cost_dzd                  BIGINT NOT NULL CHECK (tailoring_cost_dzd >= 0),
    unit_cost_dzd                       BIGINT GENERATED ALWAYS AS (fabric_cost_dzd + tailoring_cost_dzd) STORED,
    suggested_sale_price_dzd            BIGINT CHECK (suggested_sale_price_dzd IS NULL OR suggested_sale_price_dzd > 0),
    -- Optional link if converted from a cancelled custom order item
    source_order_item_id                UUID UNIQUE REFERENCES order_items(id),
    production_journal_entry_id         UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    -- Damage / Spoilage Audit
    damaged_at                          TIMESTAMPTZ,
    damaged_by_user_id                  UUID REFERENCES users(id),
    damaged_reason                      TEXT,
    damage_journal_entry_id             UUID UNIQUE REFERENCES journal_entries(id),
    created_by_user_id                  UUID NOT NULL REFERENCES users(id),
    created_at                          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_ready_made_damage_audit CHECK (
        status <> 'DAMAGED'
        OR (
            damaged_at IS NOT NULL
            AND damaged_by_user_id IS NOT NULL
            AND damaged_reason IS NOT NULL
            AND length(trim(damaged_reason)) >= 3
            AND damage_journal_entry_id IS NOT NULL
        )
    )
);
CREATE INDEX idx_ready_made_status ON ready_made_abayas (status, created_at DESC);

CREATE TABLE ready_made_sales (
    id                              UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    sale_number                     BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE,
    ready_made_abaya_id             UUID NOT NULL REFERENCES ready_made_abayas(id),
    customer_id                     UUID REFERENCES customers(id),
    unit_cost_snapshot_dzd          BIGINT NOT NULL CHECK (unit_cost_snapshot_dzd >= 0),
    suggested_price_snapshot_dzd    BIGINT,
    agreed_sale_price_dzd           BIGINT NOT NULL CHECK (agreed_sale_price_dzd > 0),
    cash_paid_dzd                   BIGINT NOT NULL CHECK (cash_paid_dzd >= 0),
    debt_created_dzd                BIGINT NOT NULL DEFAULT 0 CHECK (debt_created_dzd >= 0),
    realized_profit_dzd             BIGINT GENERATED ALWAYS AS (agreed_sale_price_dzd - unit_cost_snapshot_dzd) STORED,
    sale_journal_entry_id           UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    -- Return Tracking
    is_returned                     BOOLEAN NOT NULL DEFAULT FALSE,
    returned_at                     TIMESTAMPTZ,
    returned_by_user_id             UUID REFERENCES users(id),
    return_reason                   TEXT,
    return_refund_dzd               BIGINT NOT NULL DEFAULT 0 CHECK (return_refund_dzd >= 0),
    return_item_damaged             BOOLEAN NOT NULL DEFAULT FALSE,
    return_journal_entry_id         UUID UNIQUE REFERENCES journal_entries(id),
    created_by_user_id              UUID NOT NULL REFERENCES users(id),
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_rm_sale_payment CHECK (cash_paid_dzd + debt_created_dzd = agreed_sale_price_dzd),
    CONSTRAINT chk_rm_sale_debt_customer CHECK (debt_created_dzd = 0 OR customer_id IS NOT NULL),
    CONSTRAINT chk_rm_sale_return_audit CHECK (
        is_returned = FALSE
        OR (
            returned_at IS NOT NULL
            AND returned_by_user_id IS NOT NULL
            AND return_reason IS NOT NULL
            AND length(trim(return_reason)) >= 3
            AND return_journal_entry_id IS NOT NULL
        )
    )
);
CREATE UNIQUE INDEX uq_ready_made_active_sale
    ON ready_made_sales (ready_made_abaya_id)
    WHERE is_returned = FALSE;

-- ----------------------------------------------------------------------------
-- 9. Domain G: Customer Debts, Payment Records & Tailor Ledger
-- ----------------------------------------------------------------------------

CREATE TABLE customer_debts (
    id                          UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    customer_id                 UUID NOT NULL REFERENCES customers(id),
    source_type                 debt_source_type NOT NULL,
    source_id                   UUID NOT NULL,
    original_amount_dzd         BIGINT NOT NULL CHECK (original_amount_dzd > 0),
    paid_amount_dzd             BIGINT NOT NULL DEFAULT 0 CHECK (paid_amount_dzd >= 0),
    written_off_amount_dzd      BIGINT NOT NULL DEFAULT 0 CHECK (written_off_amount_dzd >= 0),
    cancelled_amount_dzd        BIGINT NOT NULL DEFAULT 0 CHECK (cancelled_amount_dzd >= 0),
    remaining_amount_dzd        BIGINT GENERATED ALWAYS AS (
        original_amount_dzd - paid_amount_dzd - written_off_amount_dzd - cancelled_amount_dzd
    ) STORED,
    status                      debt_status NOT NULL DEFAULT 'OPEN',
    due_date                    DATE,
    writeoff_by_user_id         UUID REFERENCES users(id),
    writeoff_at                 TIMESTAMPTZ,
    writeoff_reason             TEXT,
    writeoff_journal_entry_id   UUID UNIQUE REFERENCES journal_entries(id),
    created_by_user_id          UUID NOT NULL REFERENCES users(id),
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (source_type, source_id),
    CONSTRAINT chk_debt_bounds CHECK (
        paid_amount_dzd + written_off_amount_dzd + cancelled_amount_dzd <= original_amount_dzd
    ),
    CONSTRAINT chk_debt_status_consistency CHECK (
        (status = 'OPEN' AND paid_amount_dzd = 0 AND written_off_amount_dzd = 0 AND cancelled_amount_dzd = 0)
        OR (status = 'PARTIALLY_PAID' AND paid_amount_dzd > 0
            AND paid_amount_dzd + written_off_amount_dzd + cancelled_amount_dzd < original_amount_dzd)
        OR (status = 'PAID' AND paid_amount_dzd = original_amount_dzd
            AND written_off_amount_dzd = 0 AND cancelled_amount_dzd = 0)
        OR (status = 'WRITTEN_OFF' AND written_off_amount_dzd > 0
            AND paid_amount_dzd + written_off_amount_dzd + cancelled_amount_dzd = original_amount_dzd
            AND writeoff_by_user_id IS NOT NULL AND writeoff_reason IS NOT NULL AND length(trim(writeoff_reason)) >= 3)
        OR (status = 'CANCELLED' AND cancelled_amount_dzd > 0
            AND paid_amount_dzd + written_off_amount_dzd + cancelled_amount_dzd = original_amount_dzd)
    )
);
CREATE INDEX idx_customer_debts_open ON customer_debts (customer_id, status) WHERE status IN ('OPEN', 'PARTIALLY_PAID');

CREATE TABLE payment_records (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    payment_kind        payment_kind NOT NULL,
    direction           TEXT NOT NULL CHECK (direction IN ('IN', 'OUT')),
    amount_dzd          BIGINT NOT NULL CHECK (amount_dzd > 0),
    order_id            UUID REFERENCES orders(id),
    debt_id             UUID REFERENCES customer_debts(id),
    fabric_sale_id      UUID REFERENCES fabric_sales(id),
    ready_made_sale_id  UUID REFERENCES ready_made_sales(id),
    journal_entry_id    UUID NOT NULL REFERENCES journal_entries(id),
    notes               TEXT,
    created_by_user_id  UUID NOT NULL REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_payment_records_created ON payment_records (created_at DESC);
CREATE INDEX idx_payment_records_order ON payment_records (order_id) WHERE order_id IS NOT NULL;
CREATE INDEX idx_payment_records_debt ON payment_records (debt_id) WHERE debt_id IS NOT NULL;

CREATE TABLE tailor_ledger_entries (
    id                      UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    tailor_id               UUID NOT NULL REFERENCES tailors(id),
    entry_type              tailor_ledger_type NOT NULL,
    -- Positive = increases liability owed to tailor; Negative = payout/reversal
    amount_dzd              BIGINT NOT NULL CHECK (amount_dzd <> 0),
    order_item_id           UUID REFERENCES order_items(id),
    ready_made_abaya_id     UUID REFERENCES ready_made_abayas(id),
    tailor_payout_id        UUID REFERENCES tailor_payouts(id),
    reversal_of_entry_id    UUID REFERENCES tailor_ledger_entries(id),
    journal_entry_id        UUID NOT NULL REFERENCES journal_entries(id),
    created_by_user_id      UUID NOT NULL REFERENCES users(id),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_tailor_ledger_tailor ON tailor_ledger_entries (tailor_id, created_at DESC);

-- ----------------------------------------------------------------------------
-- 10. Domain H: Operating Expenses, Owner Draws/Injections & Cashbox Reconciliation
-- ----------------------------------------------------------------------------

CREATE TABLE expenses (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    category            expense_category NOT NULL,
    amount_dzd          BIGINT NOT NULL CHECK (amount_dzd > 0),
    description         TEXT NOT NULL CHECK (length(trim(description)) >= 3),
    expense_date        DATE NOT NULL DEFAULT (NOW() AT TIME ZONE 'Africa/Algiers')::DATE,
    journal_entry_id    UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    created_by_user_id  UUID NOT NULL REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_expenses_date_cat ON expenses (expense_date DESC, category);

CREATE TABLE owner_equity_transactions (
    id                  UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    transaction_type    TEXT NOT NULL CHECK (transaction_type IN ('OWNER_DRAW', 'OWNER_INJECTION')),
    owner_user_id       UUID NOT NULL REFERENCES users(id),
    amount_dzd          BIGINT NOT NULL CHECK (amount_dzd > 0),
    reason              TEXT NOT NULL CHECK (length(trim(reason)) >= 3),
    journal_entry_id    UUID NOT NULL UNIQUE REFERENCES journal_entries(id),
    created_by_user_id  UUID NOT NULL REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_owner_equity_owner ON owner_equity_transactions (owner_user_id, created_at DESC);

CREATE TABLE cashbox_reconciliations (
    id                          UUID PRIMARY KEY DEFAULT gen_uuid_v7(),
    reconciliation_date         DATE NOT NULL DEFAULT (NOW() AT TIME ZONE 'Africa/Algiers')::DATE,
    expected_book_dzd           BIGINT NOT NULL,
    actual_counted_dzd          BIGINT NOT NULL CHECK (actual_counted_dzd >= 0),
    variance_dzd                BIGINT GENERATED ALWAYS AS (actual_counted_dzd - expected_book_dzd) STORED,
    status                      reconciliation_status NOT NULL,
    notes                       TEXT,
    adjustment_journal_entry_id UUID UNIQUE REFERENCES journal_entries(id),
    counted_by_user_id          UUID NOT NULL REFERENCES users(id),
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_reconciliation_variance CHECK (
        (actual_counted_dzd = expected_book_dzd AND status = 'BALANCED' AND adjustment_journal_entry_id IS NULL)
        OR (actual_counted_dzd < expected_book_dzd AND status = 'SHORTAGE' AND adjustment_journal_entry_id IS NOT NULL
            AND notes IS NOT NULL AND length(trim(notes)) >= 3)
        OR (actual_counted_dzd > expected_book_dzd AND status = 'OVERAGE' AND adjustment_journal_entry_id IS NOT NULL
            AND notes IS NOT NULL AND length(trim(notes)) >= 3)
    )
);
CREATE INDEX idx_cashbox_reconciliations_date ON cashbox_reconciliations (reconciliation_date DESC);

-- ----------------------------------------------------------------------------
-- 11. Database Triggers: Immutability, Double-Entry Balance & State Guards
-- ----------------------------------------------------------------------------

-- (A) Strictly Enforce Append-Only Immutability (No UPDATE or DELETE)
CREATE OR REPLACE FUNCTION trg_prevent_ledger_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'IMMUTABLE_LEDGER_VIOLATION: Table "%" is append-only; % operations are strictly forbidden. Post a REVERSAL entry instead.',
        TG_TABLE_NAME, TG_OP;
END;
$$;

CREATE TRIGGER no_mutate_journal_entries
    BEFORE UPDATE OR DELETE ON journal_entries
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_journal_lines
    BEFORE UPDATE OR DELETE ON journal_lines
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_fabric_movements
    BEFORE UPDATE OR DELETE ON fabric_movements
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_fabric_price_history
    BEFORE UPDATE OR DELETE ON fabric_price_history
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_tailor_ledger_entries
    BEFORE UPDATE OR DELETE ON tailor_ledger_entries
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_payment_records
    BEFORE UPDATE OR DELETE ON payment_records
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

CREATE TRIGGER no_mutate_audit_logs
    BEFORE UPDATE OR DELETE ON audit_logs
    FOR EACH ROW EXECUTE FUNCTION trg_prevent_ledger_mutation();

-- (B) Deferred Double-Entry Balance Verification at COMMIT
CREATE OR REPLACE FUNCTION trg_assert_journal_entry_balanced()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    v_entry_id   UUID;
    v_line_count INTEGER;
    v_sum_debit  BIGINT;
    v_sum_credit BIGINT;
BEGIN
    IF TG_TABLE_NAME = 'journal_entries' THEN
        v_entry_id := NEW.id;
    ELSE
        v_entry_id := NEW.journal_entry_id;
    END IF;

    SELECT COUNT(*), COALESCE(SUM(debit_dzd), 0), COALESCE(SUM(credit_dzd), 0)
    INTO v_line_count, v_sum_debit, v_sum_credit
    FROM journal_lines
    WHERE journal_entry_id = v_entry_id;

    IF v_line_count < 2 THEN
        RAISE EXCEPTION 'UNBALANCED_JOURNAL_ENTRY: Entry % must have at least 2 lines (found %).', v_entry_id, v_line_count;
    END IF;

    IF v_sum_debit <= 0 OR v_sum_debit <> v_sum_credit THEN
        RAISE EXCEPTION 'UNBALANCED_JOURNAL_ENTRY: Entry % debits (%) != credits (%).', v_entry_id, v_sum_debit, v_sum_credit;
    END IF;

    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER assert_entry_balanced_on_header
    AFTER INSERT ON journal_entries
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION trg_assert_journal_entry_balanced();

CREATE CONSTRAINT TRIGGER assert_entry_balanced_on_line
    AFTER INSERT ON journal_lines
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION trg_assert_journal_entry_balanced();

-- (C) Prevent Negative Physical Cashbox (Account 1010) without FK Lock-Upgrade Deadlocks
CREATE OR REPLACE FUNCTION trg_assert_cashbox_non_negative()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    v_allow_negative BOOLEAN;
    v_balance_dzd    BIGINT;
BEGIN
    IF NEW.account_code <> 1010 OR NEW.credit_dzd = 0 THEN
        RETURN NULL;
    END IF;

    SELECT allow_negative_cashbox INTO v_allow_negative FROM shop_settings WHERE id = 1;
    IF COALESCE(v_allow_negative, FALSE) = TRUE THEN
        RETURN NULL;
    END IF;

    -- Deadlock-free transaction-scoped serialization for Cashbox (1010) outflows & reconciliations
    PERFORM pg_advisory_xact_lock(1010);

    SELECT COALESCE(SUM(debit_dzd) - SUM(credit_dzd), 0)
    INTO v_balance_dzd
    FROM journal_lines
    WHERE account_code = 1010;

    IF v_balance_dzd < 0 THEN
        RAISE EXCEPTION 'NEGATIVE_CASHBOX_VIOLATION: Operation would drive Cashbox (1010) to % DZD.', v_balance_dzd;
    END IF;

    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER assert_cashbox_non_negative
    AFTER INSERT ON journal_lines
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION trg_assert_cashbox_non_negative();

-- (D) Prevent Negative Fabric Stock & Enforce State Machine Transitions
CREATE OR REPLACE FUNCTION trg_guard_fabric_stock()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.available_cm < 0 OR NEW.inventory_value_dzd < 0 THEN
        RAISE EXCEPTION 'NEGATIVE_INVENTORY_VIOLATION: Fabric "%" cannot have negative stock (% cm, % DZD).',
            NEW.name, NEW.available_cm, NEW.inventory_value_dzd;
    END IF;
    NEW.updated_at := NOW();
    NEW.version := OLD.version + 1;
    RETURN NEW;
END;
$$;

CREATE TRIGGER guard_fabric_stock_before_update
    BEFORE UPDATE ON fabrics
    FOR EACH ROW EXECUTE FUNCTION trg_guard_fabric_stock();

CREATE OR REPLACE FUNCTION trg_guard_order_transitions()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status IN ('DELIVERED', 'CANCELLED') THEN
        RAISE EXCEPTION 'TERMINAL_ORDER_STATE: Cannot modify order % after it reached terminal status %.',
            OLD.order_number, OLD.status;
    END IF;

    IF OLD.status = 'READY_FOR_PICKUP' AND NEW.status = 'IN_PROGRESS' THEN
        RAISE EXCEPTION 'INVALID_ORDER_TRANSITION: Cannot revert order % from READY_FOR_PICKUP to IN_PROGRESS.',
            OLD.order_number;
    END IF;

    NEW.updated_at := NOW();
    RETURN NEW;
END;
$$;

CREATE TRIGGER guard_order_transitions_before_update
    BEFORE UPDATE ON orders
    FOR EACH ROW EXECUTE FUNCTION trg_guard_order_transitions();

CREATE OR REPLACE FUNCTION trg_guard_ready_made_transitions()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status = 'DAMAGED' THEN
        RAISE EXCEPTION 'TERMINAL_READY_MADE_STATE: Damaged abaya % cannot change status.', OLD.id;
    END IF;
    NEW.updated_at := NOW();
    RETURN NEW;
END;
$$;

CREATE TRIGGER guard_ready_made_transitions_before_update
    BEFORE UPDATE ON ready_made_abayas
    FOR EACH ROW EXECUTE FUNCTION trg_guard_ready_made_transitions();

-- ----------------------------------------------------------------------------
-- 12. Initial Seed Data: Chart of Accounts, Default Settings & Phase 1 Tailor Pool
-- ----------------------------------------------------------------------------

INSERT INTO accounts (code, name_ar, name_en, account_type, normal_side) VALUES
    (1010, 'الصندوق الوحيد (لاكاس)',         'Cashbox',                            'ASSET',          'DEBIT'),
    (1100, 'ذمم الزبائن (الكريدي)',           'Accounts Receivable',                'ASSET',          'DEBIT'),
    (1210, 'مخزون القماش المتاح',             'Fabric Inventory Asset',             'ASSET',          'DEBIT'),
    (1220, 'مخزون العبايات الجاهزة',          'Ready-Made Abaya Inventory Asset',   'ASSET',          'DEBIT'),
    (1230, 'قماش قيد التفصيل (WIP)',          'Work-In-Progress Fabric Asset',      'ASSET',          'DEBIT'),
    (2100, 'عربونات الزبائن (إيراد مؤجل)',    'Deferred Customer Deposits',         'LIABILITY',      'CREDIT'),
    (2200, 'مستحقات الخياطين',                'Tailor Payable',                     'LIABILITY',      'CREDIT'),
    (3000, 'رأس المال والتمويل الافتتاحي',     'Owner Capital',                      'EQUITY',         'CREDIT'),
    (3100, 'سحوبات شخصية للمدراء',            'Owner Draws',                        'EQUITY',         'DEBIT'),
    (4010, 'إيراد بيع القماش المباشر',        'Direct Fabric Sales Revenue',        'REVENUE',        'CREDIT'),
    (4020, 'إيراد قماش التفصيل والبريكول',     'Custom & Bricole Fabric Revenue',    'REVENUE',        'CREDIT'),
    (4025, 'إيراد خياطة التفصيل والبريكول',    'Custom & Bricole Tailoring Revenue', 'REVENUE',        'CREDIT'),
    (4030, 'إيراد الخياطة فقط',               'Tailoring-Only Revenue',             'REVENUE',        'CREDIT'),
    (4040, 'إيراد بيع العبايات الجاهزة',      'Ready-Made Abaya Sales Revenue',     'REVENUE',        'CREDIT'),
    (4050, 'إيراد عربونات مصادرة',            'Forfeited Deposit Revenue',          'REVENUE',        'CREDIT'),
    (4060, 'فائض جرد الصندوق',                'Cashbox Overage Income',             'REVENUE',        'CREDIT'),
    (4090, 'تخفيضات وتنازلات المبيعات',       'Sales Concessions & Discounts',      'CONTRA_REVENUE', 'DEBIT'),
    (4095, 'مرتجعات العبايات الجاهزة',        'Ready-Made Sales Returns',           'CONTRA_REVENUE', 'DEBIT'),
    (5010, 'تكلفة القماش المباع',             'Fabric COGS',                        'EXPENSE',        'DEBIT'),
    (5015, 'تكلفة الخياطة المستحقة',          'Tailoring COGS',                     'EXPENSE',        'DEBIT'),
    (5020, 'تكلفة العبايات الجاهزة المباعة',   'Ready-Made Abaya COGS',              'EXPENSE',        'DEBIT'),
    (5030, 'خسارة قماش مقصوص/تالف',           'Spoiled/Cut Fabric Loss',            'EXPENSE',        'DEBIT'),
    (5040, 'خسارة تلف عبايات جاهزة',          'Damaged Ready-Made Abaya Loss',      'EXPENSE',        'DEBIT'),
    (5050, 'ديون معدومة / مسامحة دين',        'Bad Debt Write-Off Expense',         'EXPENSE',        'DEBIT'),
    (5060, 'فروقات إعادة تقييم المخزون',      'Inventory Revaluation Adjustment',   'EXPENSE',        'DEBIT'),
    (5100, 'المصاريف التشغيلية',              'Operating Expenses',                 'EXPENSE',        'DEBIT'),
    (5110, 'رواتب الخياطين الشهرية',          'Monthly Tailor Salaries Expense',    'EXPENSE',        'DEBIT'),
    (5200, 'عجز جرد الصندوق',                 'Cashbox Shortage Expense',           'EXPENSE',        'DEBIT');

INSERT INTO shop_settings (id) VALUES (1);

INSERT INTO tailors (full_name, compensation_type, is_default_pool)
VALUES ('حساب الخياطين الموحد', 'UNIFIED_POOL', TRUE);

-- ----------------------------------------------------------------------------
-- 13. Reporting & Self-Auditing SQL Views
-- ----------------------------------------------------------------------------

-- 1. Real-Time Account Balances (Trial Balance)
CREATE OR REPLACE VIEW v_account_balances AS
SELECT
    a.code,
    a.name_ar,
    a.name_en,
    a.account_type,
    a.normal_side,
    COALESCE(SUM(jl.debit_dzd), 0)::BIGINT  AS total_debit_dzd,
    COALESCE(SUM(jl.credit_dzd), 0)::BIGINT AS total_credit_dzd,
    CASE
        WHEN a.normal_side = 'DEBIT'
            THEN (COALESCE(SUM(jl.debit_dzd), 0) - COALESCE(SUM(jl.credit_dzd), 0))::BIGINT
        ELSE (COALESCE(SUM(jl.credit_dzd), 0) - COALESCE(SUM(jl.debit_dzd), 0))::BIGINT
    END AS balance_dzd
FROM accounts a
LEFT JOIN journal_lines jl ON jl.account_code = a.code
GROUP BY a.code, a.name_ar, a.name_en, a.account_type, a.normal_side
ORDER BY a.code;

-- 2. Executive Financial Dashboard (Admin Only) + Continuous Balance Sheet Check
CREATE OR REPLACE VIEW v_financial_dashboard_summary AS
WITH b AS (
    SELECT code, account_type, balance_dzd FROM v_account_balances
),
agg AS (
    SELECT
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1010), 0)::BIGINT AS cashbox_balance_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1100), 0)::BIGINT AS customer_debts_receivable_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1210), 0)::BIGINT AS fabric_inventory_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1220), 0)::BIGINT AS ready_made_inventory_value_dzd,
        COALESCE(SUM(balance_dzd) FILTER (WHERE code = 1230), 0)::BIGINT AS wip_fabric_value_dzd,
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
    fabric_inventory_value_dzd,
    ready_made_inventory_value_dzd,
    wip_fabric_value_dzd,
    (fabric_inventory_value_dzd + ready_made_inventory_value_dzd + wip_fabric_value_dzd)::BIGINT AS total_inventory_value_dzd,
    deferred_deposits_liability_dzd,
    tailor_payable_liability_dzd,
    owner_capital_dzd,
    owner_draws_dzd,
    (gross_revenue_dzd - contra_revenue_dzd)::BIGINT AS net_revenue_dzd,
    (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd)::BIGINT AS true_net_profit_dzd,
    (
        (cashbox_balance_dzd + customer_debts_receivable_dzd + fabric_inventory_value_dzd
         + ready_made_inventory_value_dzd + wip_fabric_value_dzd)
        - (deferred_deposits_liability_dzd + tailor_payable_liability_dzd)
        - (owner_capital_dzd - owner_draws_dzd + (gross_revenue_dzd - contra_revenue_dzd - total_expenses_and_cogs_dzd))
    )::BIGINT AS balance_sheet_discrepancy_dzd
FROM agg;

-- 3. Per-Tailor Balances (Phase 1 & Phase 2 Compatible)
CREATE OR REPLACE VIEW v_tailor_balances AS
SELECT
    t.id AS tailor_id,
    t.full_name,
    t.compensation_type,
    t.is_default_pool,
    COALESCE(SUM(tle.amount_dzd) FILTER (WHERE tle.amount_dzd > 0), 0)::BIGINT AS total_accrued_dzd,
    COALESCE(ABS(SUM(tle.amount_dzd) FILTER (WHERE tle.amount_dzd < 0)), 0)::BIGINT AS total_paid_or_reversed_dzd,
    COALESCE(SUM(tle.amount_dzd), 0)::BIGINT AS current_payable_dzd
FROM tailors t
LEFT JOIN tailor_ledger_entries tle ON tle.tailor_id = t.id
GROUP BY t.id, t.full_name, t.compensation_type, t.is_default_pool;

-- 4. Worker-Safe Order View (Strictly hides Shop Share & Fabric Purchase Cost)
CREATE OR REPLACE VIEW v_worker_orders_safe AS
SELECT
    id,
    order_number,
    order_type,
    status,
    customer_id,
    customer_name_snapshot,
    customer_phone_snapshot,
    fabric_total_dzd,
    tailoring_total_dzd,
    total_amount_dzd,
    deposit_paid_dzd,
    (total_amount_dzd - deposit_paid_dzd)::BIGINT AS remaining_before_delivery_dzd,
    delivery_cash_paid_dzd,
    delivery_concession_dzd,
    debt_created_dzd,
    due_date,
    notes,
    delivered_at,
    cancelled_at,
    created_at
FROM orders;

-- 5. Automated Cross-Ledger Integrity Audit View (ALL 7 checks MUST return 0)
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
SELECT '6_tailor_subledger_vs_gl_2200'::TEXT,
       (COALESCE((SELECT SUM(current_payable_dzd) FROM v_tailor_balances), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 2200))::BIGINT
UNION ALL
SELECT '7_wip_fabric_subledger_vs_gl_1230'::TEXT,
       (COALESCE((
           SELECT SUM(oi.fabric_cost_total_dzd)
           FROM order_items oi
           JOIN orders o ON o.id = oi.order_id
           WHERE o.status IN ('IN_PROGRESS', 'READY_FOR_PICKUP')
       ), 0)
        - (SELECT balance_dzd FROM v_account_balances WHERE code = 1230))::BIGINT;
