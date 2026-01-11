-- Git commit references for cards
CREATE TABLE IF NOT EXISTS git_references (
    id TEXT PRIMARY KEY NOT NULL,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    commit_hash TEXT NOT NULL,
    short_hash TEXT NOT NULL,
    branch_name TEXT,
    commit_message TEXT,
    author TEXT,
    commit_date TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_git_ref_card ON git_references(card_id);
CREATE INDEX IF NOT EXISTS idx_git_ref_hash ON git_references(commit_hash);
CREATE INDEX IF NOT EXISTS idx_git_ref_branch ON git_references(branch_name);
