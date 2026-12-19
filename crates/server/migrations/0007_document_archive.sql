-- Archived documents are listed apart in the Documents tab (docs/TODO.md §8).
ALTER TABLE documents ADD COLUMN archived INTEGER NOT NULL DEFAULT 0
    CHECK (archived IN (0, 1));
