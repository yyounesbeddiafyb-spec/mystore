-- ============================================================================
-- Migration 0008: Enum extensions for Ready-Made Production Batches
-- Split into its own transaction before Migration 0009 to avoid PG 55P04.
-- ============================================================================

ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'READY_MADE_BATCH_OPENED';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'READY_MADE_BATCH_FABRIC_ADDED';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'READY_MADE_BATCH_RECEIVED';
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'READY_MADE_BATCH_CLOSED';

ALTER TYPE fabric_movement_type ADD VALUE IF NOT EXISTS 'READY_MADE_BATCH_RETURN';

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'ready_made_batch_status') THEN
        CREATE TYPE ready_made_batch_status AS ENUM ('OPEN', 'CLOSED');
    END IF;
END$$;
