-- Phase 13: Separate enum migration for PostgreSQL safety (SQLSTATE 55P04)
ALTER TYPE journal_event_type ADD VALUE IF NOT EXISTS 'FABRIC_STOCK_ADJUSTMENT';
