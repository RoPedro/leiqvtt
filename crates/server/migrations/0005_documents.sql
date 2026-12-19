-- Documents, uploaded images and per-game player settings (docs/TODO.md §8).

-- GM settings ("Players" section). Anything that grants players something defaults to no.
ALTER TABLE campaigns ADD COLUMN players_can_create_documents INTEGER NOT NULL DEFAULT 0
    CHECK (players_can_create_documents IN (0, 1));
ALTER TABLE campaigns ADD COLUMN temporary_reveal_seconds INTEGER NOT NULL DEFAULT 30
    CHECK (temporary_reveal_seconds IN (10, 30, 60, 90, 120));

-- Uploaded images. The bytes live in <data_dir>/assets/<id>.
CREATE TABLE assets (
    id           TEXT PRIMARY KEY NOT NULL,           -- UUIDv7
    campaign_id  TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    owner_id     TEXT REFERENCES users (id) ON DELETE SET NULL,
    content_type TEXT NOT NULL CHECK (content_type IN ('image/png', 'image/jpeg', 'image/webp')),
    size_bytes   INTEGER NOT NULL,
    sha256       TEXT NOT NULL,                       -- hex
    created_at   TEXT NOT NULL
) STRICT;

CREATE INDEX assets_campaign ON assets (campaign_id);

CREATE TABLE documents (
    id              TEXT PRIMARY KEY NOT NULL,        -- UUIDv7
    campaign_id     TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    owner_id        TEXT REFERENCES users (id) ON DELETE SET NULL,
    actor_id        TEXT UNIQUE REFERENCES actors (id) ON DELETE SET NULL,
    title           TEXT NOT NULL,
    description     TEXT NOT NULL,                    -- Markdown
    gm_notes        TEXT NOT NULL,                    -- Markdown, GM only
    image_asset_id  TEXT REFERENCES assets (id) ON DELETE SET NULL,
    revealed_to_all INTEGER NOT NULL DEFAULT 0 CHECK (revealed_to_all IN (0, 1)),
    version         INTEGER NOT NULL DEFAULT 1,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE INDEX documents_campaign ON documents (campaign_id, title);

-- Reveals to chosen players (the API has them from phase 1; the UI from phase 3).
CREATE TABLE document_reveals (
    document_id TEXT NOT NULL REFERENCES documents (id) ON DELETE CASCADE,
    user_id     TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (document_id, user_id)
) STRICT;

-- Every existing sheet gets its document (the actor's UUIDv7 is reused as the id).
INSERT INTO documents (id, campaign_id, owner_id, actor_id, title, description, gm_notes,
                       created_at, updated_at)
SELECT id, campaign_id, owner_id, id, name, '', '', created_at, updated_at FROM actors;
