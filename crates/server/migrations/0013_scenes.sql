-- Scenes, and who is looking at which (docs/TODO.md §3.4).

CREATE TABLE scenes (
    id          TEXT PRIMARY KEY NOT NULL,            -- UUIDv7
    campaign_id TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    public      INTEGER NOT NULL DEFAULT 0 CHECK (public IN (0, 1)),
    position    INTEGER NOT NULL,                     -- order in the scene list
    seq         INTEGER NOT NULL DEFAULT 0,           -- grows with every change to the scene
    deleted_at  TEXT,                                 -- kept for undo until the server restarts
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
) STRICT;

CREATE INDEX scenes_campaign ON scenes (campaign_id, position);

-- Where the party is; everyone without a place of their own sees this scene.
ALTER TABLE campaigns ADD COLUMN party_scene_id TEXT REFERENCES scenes (id) ON DELETE SET NULL;

-- Whoever isn't simply with the party.
CREATE TABLE scene_places (
    campaign_id      TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    user_id          TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Where the GM put this player, away from the party.
    placed_scene_id  TEXT REFERENCES scenes (id) ON DELETE SET NULL,
    -- The scene they opened themselves: a public one, or any scene for the GM.
    viewing_scene_id TEXT REFERENCES scenes (id) ON DELETE SET NULL,
    PRIMARY KEY (campaign_id, user_id)
) STRICT;
