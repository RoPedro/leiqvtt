-- Compendium (docs/TODO.md §1): entries imported from 5etools JSON (and later other
-- formats), already converted. The uploaded files are not kept: `data` is what clients
-- render and `original` keeps the file's version of entries that used `_copy`, so the
-- server can re-process everything without a new upload.

-- One book, adventure or homebrew collection. Re-importing a source replaces its entries.
CREATE TABLE compendium_source (
    id          TEXT PRIMARY KEY COLLATE NOCASE, -- source code used by entries: 'MM', 'XPHB', …
    name        TEXT NOT NULL,
    group_name  TEXT,                     -- 'core', 'supplement', 'setting', 'adventure', …
    published   TEXT,                     -- YYYY-MM-DD when known
    format      TEXT NOT NULL,            -- importer that produced it: '5etools'
    imported_at TEXT NOT NULL             -- RFC 3339 UTC
) STRICT;

CREATE TABLE compendium_entry (
    id        INTEGER PRIMARY KEY,
    kind      TEXT NOT NULL,              -- 'monster', 'spell', 'condition', 'disease', 'status'
    source_id TEXT NOT NULL COLLATE NOCASE REFERENCES compendium_source (id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    key       TEXT NOT NULL,              -- lower(name) || '|' || lower(source): stable identity
    page      INTEGER,
    data      BLOB NOT NULL,              -- JSONB: the entry after _copy resolution
    original  BLOB,                       -- JSONB: the entry as in the file, if it differs
    UNIQUE (kind, key)
) STRICT;

CREATE INDEX compendium_entry_by_source ON compendium_entry (source_id, kind);
CREATE INDEX compendium_entry_by_name ON compendium_entry (kind, name COLLATE NOCASE);

CREATE TABLE compendium_monster (
    entry_id           INTEGER PRIMARY KEY REFERENCES compendium_entry (id) ON DELETE CASCADE,
    cr                 REAL,              -- 0.25 for CR 1/4; NULL when unknown
    cr_text            TEXT,
    size               TEXT,              -- T, S, M, L, H, G
    creature_type      TEXT,
    ac                 INTEGER,
    hp_average         INTEGER,
    hp_formula         TEXT,
    speed_walk         INTEGER,           -- feet
    passive_perception INTEGER,
    darkvision         INTEGER,           -- feet; for token vision (docs/TODO.md §3.2)
    blindsight         INTEGER,
    tremorsense        INTEGER,
    truesight          INTEGER,
    is_npc             INTEGER NOT NULL   -- 0/1
) STRICT;

CREATE INDEX compendium_monster_by_cr ON compendium_monster (cr);

CREATE TABLE compendium_spell (
    entry_id      INTEGER PRIMARY KEY REFERENCES compendium_entry (id) ON DELETE CASCADE,
    level         INTEGER NOT NULL,       -- 0 = cantrip
    school        TEXT,
    ritual        INTEGER NOT NULL,
    concentration INTEGER NOT NULL
) STRICT;

CREATE INDEX compendium_spell_by_level ON compendium_spell (level, school);

-- Classes whose spell list includes the spell (by name, not by entry: class entries come
-- in a later phase).
CREATE TABLE compendium_spell_class (
    entry_id     INTEGER NOT NULL REFERENCES compendium_entry (id) ON DELETE CASCADE,
    class_name   TEXT NOT NULL,
    class_source TEXT NOT NULL,
    PRIMARY KEY (entry_id, class_name, class_source)
) STRICT;

CREATE INDEX compendium_spell_class_by_class ON compendium_spell_class (class_name);

-- Full-text search over names and text (tags stripped). Contentless: the text is stored
-- only in the index; rows are removed with the entry.
CREATE VIRTUAL TABLE compendium_entry_fts USING fts5 (
    name,
    body,
    content = '',
    contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER compendium_entry_fts_delete AFTER DELETE ON compendium_entry BEGIN
    DELETE FROM compendium_entry_fts WHERE rowid = old.id;
END;
