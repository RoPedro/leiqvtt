-- Shared class features (docs/TODO.md §1): one entry for a feature many classes gain at
-- their own levels ("Ability Score Improvement"). It answers to the per-class, per-level
-- keys of the features it replaced, and belongs to several (class, level) pairs, so
-- compendium_class_ref can no longer have one row per entry.

CREATE TABLE compendium_entry_alias (
    kind     TEXT    NOT NULL,
    key      TEXT    NOT NULL,
    entry_id INTEGER NOT NULL REFERENCES compendium_entry (id) ON DELETE CASCADE,
    PRIMARY KEY (kind, key)
) STRICT;

CREATE INDEX compendium_entry_alias_entry ON compendium_entry_alias (entry_id);

CREATE TABLE compendium_class_ref_many (
    entry_id            INTEGER NOT NULL REFERENCES compendium_entry (id) ON DELETE CASCADE,
    class_name          TEXT NOT NULL,
    class_source        TEXT NOT NULL,
    subclass_short_name TEXT,
    subclass_source     TEXT,
    level               INTEGER
) STRICT;

INSERT INTO compendium_class_ref_many
    SELECT entry_id, class_name, class_source, subclass_short_name, subclass_source, level
    FROM compendium_class_ref;

DROP TABLE compendium_class_ref;
ALTER TABLE compendium_class_ref_many RENAME TO compendium_class_ref;

CREATE INDEX compendium_class_ref_by_class ON compendium_class_ref (class_name COLLATE NOCASE, level);
CREATE INDEX compendium_class_ref_entry ON compendium_class_ref (entry_id);
