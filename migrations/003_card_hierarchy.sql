-- Add card type and parent-child relationships for hierarchy support

-- Add card_type column with default 'task' for backwards compatibility
ALTER TABLE cards ADD COLUMN card_type TEXT NOT NULL DEFAULT 'task';

-- Add parent_id for parent-child relationships
ALTER TABLE cards ADD COLUMN parent_id TEXT REFERENCES cards(id) ON DELETE SET NULL;

-- Index for efficient child lookups
CREATE INDEX IF NOT EXISTS idx_cards_parent ON cards(parent_id);

-- Index for filtering by card type
CREATE INDEX IF NOT EXISTS idx_cards_type ON cards(card_type);
