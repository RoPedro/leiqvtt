-- Compendium: searchable fields for the kinds added after monsters and spells
-- (docs/TODO.md §1). Everything else about an entry stays in compendium_entry.data.

CREATE TABLE compendium_item (
    entry_id        INTEGER PRIMARY KEY REFERENCES compendium_entry (id) ON DELETE CASCADE,
    item_type       TEXT,              -- 5etools type code: M, R, LA, HA, P, WD…
    rarity          TEXT,              -- none, common … artifact, varies, unknown
    value_cp        INTEGER,           -- price in copper pieces, when known
    weight          REAL,              -- pounds
    attunement      INTEGER NOT NULL,  -- 0/1
    weapon          INTEGER NOT NULL,
    armor           INTEGER NOT NULL,
    base_item       TEXT,              -- key of the mundane item a generated magic item is built on
    generic_variant TEXT               -- key of the generic variant it came from (+1 weapon|dmg)
) STRICT;
CREATE INDEX compendium_item_by_type ON compendium_item (item_type, rarity);

-- Subclasses, class features and subclass features: which class, subclass and level.
CREATE TABLE compendium_class_ref (
    entry_id            INTEGER PRIMARY KEY REFERENCES compendium_entry (id) ON DELETE CASCADE,
    class_name          TEXT NOT NULL,
    class_source        TEXT NOT NULL,
    subclass_short_name TEXT,
    subclass_source     TEXT,
    level               INTEGER
) STRICT;
CREATE INDEX compendium_class_ref_by_class ON compendium_class_ref (class_name COLLATE NOCASE, level);
