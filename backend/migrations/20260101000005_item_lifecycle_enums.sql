-- ============================================================================
-- Migration 0005: Enum extensions for Per-Item Lifecycle, Alterations & Partial Delivery
-- Split into its own transaction before Migration 0006 to avoid PostgreSQL 55P04
-- ("unsafe use of new value of enum type" inside the same transaction).
-- ============================================================================

ALTER TYPE order_status ADD VALUE IF NOT EXISTS 'PARTIALLY_DELIVERED';

ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'ORDER_ITEM_READY';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'ORDER_PARTIAL_DELIVERED';

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'order_item_status') THEN
        CREATE TYPE order_item_status AS ENUM (
            'IN_PROGRESS',
            'READY',
            'IN_ALTERATION',
            'DELIVERED',
            'CANCELLED'
        );
    END IF;
END$$;
