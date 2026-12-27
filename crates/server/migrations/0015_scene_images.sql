-- Images on scenes, and how the grid looks (docs/TODO.md §3.1 and §3.3).

ALTER TABLE scenes ADD COLUMN grid_color TEXT NOT NULL DEFAULT '#ffffff';
ALTER TABLE scenes ADD COLUMN grid_opacity INTEGER NOT NULL DEFAULT 10
    CHECK (grid_opacity BETWEEN 0 AND 100);

CREATE TABLE scene_images (
    id          TEXT PRIMARY KEY NOT NULL,            -- UUIDv7
    scene_id    TEXT NOT NULL REFERENCES scenes (id) ON DELETE CASCADE,
    -- Deleting an image that a scene shows is refused; this is for deleted scenes, which
    -- are kept until the server restarts.
    asset_id    TEXT NOT NULL REFERENCES assets (id) ON DELETE CASCADE,
    -- The document it was dropped from, for turning it into that document's token.
    document_id TEXT REFERENCES documents (id) ON DELETE SET NULL,
    layer       TEXT NOT NULL CHECK (layer IN ('map', 'tokens')),
    z           INTEGER NOT NULL,                     -- lowest first, within the layer
    x           REAL NOT NULL,                        -- in grid cells
    y           REAL NOT NULL,
    width       REAL NOT NULL,
    height      REAL NOT NULL,
    locked      INTEGER NOT NULL DEFAULT 0 CHECK (locked IN (0, 1))
) STRICT;

CREATE INDEX scene_images_scene ON scene_images (scene_id);
CREATE INDEX scene_images_asset ON scene_images (asset_id);
CREATE INDEX scene_images_document ON scene_images (document_id);
