-- GM setting (Settings → Players): players may delete the sheet documents they hold.
-- Off by default, like every "players can…" setting (docs/TODO.md §8).
ALTER TABLE campaigns ADD COLUMN players_can_delete_sheets INTEGER NOT NULL DEFAULT 0
    CHECK (players_can_delete_sheets IN (0, 1));
