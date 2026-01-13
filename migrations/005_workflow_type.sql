-- Add workflow_type column to boards
-- Controls card movement rules: 'sequential' (adjacent only) or 'free' (any)
ALTER TABLE boards ADD COLUMN workflow_type TEXT NOT NULL DEFAULT 'sequential';
