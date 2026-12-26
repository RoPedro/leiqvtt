-- The image library (docs/TODO.md §3.7.1). Images uploaded for a document stay out of it.
ALTER TABLE assets ADD COLUMN name TEXT NOT NULL DEFAULT '';
-- In pixels, as displayed; unknown for images uploaded before this migration.
ALTER TABLE assets ADD COLUMN width INTEGER;
ALTER TABLE assets ADD COLUMN height INTEGER;
ALTER TABLE assets ADD COLUMN in_library INTEGER NOT NULL DEFAULT 0 CHECK (in_library IN (0, 1));
