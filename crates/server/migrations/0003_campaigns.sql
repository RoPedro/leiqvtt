-- Campaigns ("games" in the GUI). Owner and members arrive with accounts (M1).
CREATE TABLE campaigns (
    id            TEXT PRIMARY KEY NOT NULL,          -- UUIDv7
    name          TEXT NOT NULL,
    description   TEXT NOT NULL DEFAULT '',
    rules_edition TEXT NOT NULL CHECK (rules_edition IN ('2014', '2024')),
    distance_unit TEXT NOT NULL CHECK (distance_unit IN ('feet', 'meters')),
    created_at    TEXT NOT NULL,                      -- RFC 3339 UTC, milliseconds
    updated_at    TEXT NOT NULL
) STRICT;

CREATE INDEX campaigns_created ON campaigns (created_at DESC, id DESC);
