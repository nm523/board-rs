-- Backfill short_ids for existing cards that don't have one
-- Assigns sequential IDs per board based on creation order

WITH ranked_cards AS (
  SELECT
    cards.id,
    ROW_NUMBER() OVER (
      PARTITION BY columns.board_id
      ORDER BY cards.created_at
    ) as new_short_id
  FROM cards
  JOIN columns ON cards.column_id = columns.id
  WHERE cards.short_id IS NULL OR cards.short_id = 0
)
UPDATE cards
SET short_id = (
  SELECT new_short_id FROM ranked_cards WHERE ranked_cards.id = cards.id
)
WHERE id IN (SELECT id FROM ranked_cards);
