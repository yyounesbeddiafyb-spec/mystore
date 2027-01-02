-- Phase 13: Fabric Gamme (multi-color family) & Approximate Pre-Cut Opening Stock
ALTER TABLE fabrics ADD COLUMN IF NOT EXISTS fabric_group TEXT;
ALTER TABLE fabrics ADD COLUMN IF NOT EXISTS is_estimated_stock BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_fabrics_group
    ON fabrics (fabric_group, name)
    WHERE fabric_group IS NOT NULL;

-- Allow multi-color Gamme restocks to share one balanced Cashbox Journal Entry
ALTER TABLE fabric_restocks DROP CONSTRAINT IF EXISTS fabric_restocks_journal_entry_id_key;
CREATE INDEX IF NOT EXISTS idx_fabric_restocks_je ON fabric_restocks (journal_entry_id);
