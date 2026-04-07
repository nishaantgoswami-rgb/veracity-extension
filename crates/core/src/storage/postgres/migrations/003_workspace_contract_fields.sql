-- Migration: Add canonical workspace contract fields per ADR-0019 and ADR-0020
-- Add workspace_type, engine_status, and last_reviewed_at columns to workspaces table

-- Add workspace_type column (non-nullable, defaults to 'research')
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS workspace_type TEXT NOT NULL DEFAULT 'research';

-- Add engine_status column (nullable, per ADR-0020)
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS engine_status TEXT;

-- Add last_reviewed_at column (nullable, per ADR-0020)
ALTER TABLE workspaces ADD COLUMN IF NOT EXISTS last_reviewed_at TIMESTAMPTZ;

-- Backfill existing rows with defaults
UPDATE workspaces SET workspace_type = 'research' WHERE workspace_type IS NULL;
