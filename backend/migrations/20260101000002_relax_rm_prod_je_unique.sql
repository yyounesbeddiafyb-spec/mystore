-- Allow multiple ready_made_abayas created from a single multi-item ORDER_CANCELLED journal entry
ALTER TABLE ready_made_abayas
    DROP CONSTRAINT IF EXISTS ready_made_abayas_production_journal_entry_id_key;

CREATE INDEX IF NOT EXISTS idx_ready_made_prod_je
    ON ready_made_abayas (production_journal_entry_id);
