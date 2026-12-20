-- Character sheets (docs/TODO.md §6): a counter that changes with every sheet edit, so
-- two people editing one sheet at the same time can't undo each other's change.
ALTER TABLE actors ADD COLUMN sheet_version INTEGER NOT NULL DEFAULT 0;
