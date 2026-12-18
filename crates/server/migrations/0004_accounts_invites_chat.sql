-- Accounts, sessions, invites, character sheets and chat (docs/TODO.md §7).

-- The admin (campaign_id NULL) is the GM of every game; players belong to one game.
CREATE TABLE users (
    id            TEXT PRIMARY KEY NOT NULL,          -- UUIDv7
    campaign_id   TEXT REFERENCES campaigns (id) ON DELETE CASCADE,
    role          TEXT NOT NULL CHECK (role IN ('admin', 'player')),
    username      TEXT NOT NULL,                      -- as typed
    username_key  TEXT NOT NULL,                      -- lowercase, for uniqueness
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,                      -- Argon2id PHC string
    created_at    TEXT NOT NULL,
    CHECK ((role = 'admin') = (campaign_id IS NULL))
) STRICT;

-- A username is unique within its game (and among admins).
CREATE UNIQUE INDEX users_username ON users (coalesce(campaign_id, ''), username_key);

CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,             -- SHA-256 of the bearer token, hex
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL
) STRICT;

CREATE INDEX sessions_user ON sessions (user_id);

CREATE TABLE invites (
    id             TEXT PRIMARY KEY NOT NULL,
    campaign_id    TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    token_hash     TEXT NOT NULL UNIQUE,              -- SHA-256 of the link token, hex
    uses_total     INTEGER NOT NULL CHECK (uses_total > 0),
    uses_remaining INTEGER NOT NULL CHECK (uses_remaining >= 0),
    created_at     TEXT NOT NULL,
    expires_at     TEXT NOT NULL                      -- fixed wall-clock time
) STRICT;

CREATE INDEX invites_campaign ON invites (campaign_id, created_at);

-- Character sheets. `definition` (the sheet itself) comes with sheets phase 2.
CREATE TABLE actors (
    id          TEXT PRIMARY KEY NOT NULL,
    campaign_id TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('pc', 'npc')),
    owner_id    TEXT REFERENCES users (id) ON DELETE SET NULL,
    name        TEXT NOT NULL,
    definition  TEXT,                                 -- JSON, NULL until sheets exist
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
) STRICT;

CREATE INDEX actors_campaign ON actors (campaign_id, created_at);

CREATE TABLE chat_entries (
    id          TEXT PRIMARY KEY NOT NULL,            -- UUIDv7
    campaign_id TEXT NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    author_id   TEXT REFERENCES users (id) ON DELETE SET NULL,
    author_name TEXT NOT NULL,
    author_role TEXT NOT NULL CHECK (author_role IN ('admin', 'player')),
    visibility  TEXT NOT NULL CHECK (visibility IN ('public', 'gm', 'self')),
    body        TEXT NOT NULL,                        -- JSON ChatBody
    created_at  TEXT NOT NULL
) STRICT;

CREATE INDEX chat_entries_campaign ON chat_entries (campaign_id, id);
