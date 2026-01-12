-- Add human-readable short IDs for cards
-- Format: #N where N is a per-board sequential number

-- Add short_id column (nullable initially for migration)
ALTER TABLE cards ADD COLUMN short_id INTEGER;

-- Index for efficient lookups by short_id within a board
CREATE INDEX IF NOT EXISTS idx_cards_short_id ON cards(column_id, short_id);
