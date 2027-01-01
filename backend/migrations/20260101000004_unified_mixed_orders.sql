-- ============================================================================
-- Migration 0004: Unified Mixed Orders (CUSTOM_SHOP_FABRIC + CUSTOMER_OWN_FABRIC + BRICOLE)
-- ============================================================================
-- Note: Never reference newly added ENUM value 'MIXED' in DML inside this same
-- migration transaction (PostgreSQL 55P04 rule).

ALTER TYPE order_type ADD VALUE IF NOT EXISTS 'MIXED';

CREATE TYPE order_item_kind AS ENUM (
    'CUSTOM_SHOP_FABRIC',
    'CUSTOMER_OWN_FABRIC',
    'BRICOLE'
);

ALTER TABLE order_items
    ADD COLUMN IF NOT EXISTS item_kind order_item_kind NOT NULL DEFAULT 'CUSTOM_SHOP_FABRIC';

-- Backfill existing rows from their parent order's order_type
UPDATE order_items oi
SET item_kind = CASE o.order_type
    WHEN 'TAILORING_ONLY' THEN 'CUSTOMER_OWN_FABRIC'::order_item_kind
    WHEN 'BRICOLE'        THEN 'BRICOLE'::order_item_kind
    ELSE 'CUSTOM_SHOP_FABRIC'::order_item_kind
END
FROM orders o
WHERE o.id = oi.order_id;

ALTER TABLE order_items
    ADD CONSTRAINT chk_order_item_kind_fabric CHECK (
        (item_kind = 'CUSTOM_SHOP_FABRIC' AND fabric_id IS NOT NULL AND length_cm > 0)
        OR (item_kind = 'CUSTOMER_OWN_FABRIC' AND fabric_id IS NULL AND length_cm = 0 AND tailoring_price_dzd > 0)
        OR (item_kind = 'BRICOLE' AND (fabric_id IS NOT NULL OR tailoring_price_dzd > 0))
    );
