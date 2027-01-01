-- ============================================================================
-- Migration 0007: Allow READY_FOR_PICKUP -> IN_PROGRESS when an item enters
--                 IN_ALTERATION, and make delivery concession_reason optional
--                 (while preserving concession_by_user_id & concession_at audit).
-- ============================================================================

CREATE OR REPLACE FUNCTION trg_guard_order_transitions()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status IN ('DELIVERED', 'CANCELLED') THEN
        RAISE EXCEPTION 'TERMINAL_ORDER_STATE: Cannot modify order % after it reached terminal status %.',
            OLD.order_number, OLD.status;
    END IF;

    IF OLD.status = 'READY_FOR_PICKUP'
       AND NEW.status = 'IN_PROGRESS'
       AND NOT EXISTS (
           SELECT 1
           FROM order_items
           WHERE order_id = NEW.id
             AND item_status = 'IN_ALTERATION'
       ) THEN
        RAISE EXCEPTION 'INVALID_ORDER_TRANSITION: Cannot revert order % from READY_FOR_PICKUP to IN_PROGRESS.',
            OLD.order_number;
    END IF;

    NEW.updated_at := NOW();
    RETURN NEW;
END;
$$;

ALTER TABLE orders
    DROP CONSTRAINT IF EXISTS chk_order_concession_audit;

ALTER TABLE orders
    ADD CONSTRAINT chk_order_concession_audit CHECK (
        delivery_concession_dzd = 0
        OR (
            concession_by_user_id IS NOT NULL
            AND concession_at IS NOT NULL
        )
    );

ALTER TABLE order_delivery_events
    DROP CONSTRAINT IF EXISTS chk_order_delivery_event_concession_reason;
