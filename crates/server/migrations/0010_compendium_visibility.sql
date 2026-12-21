-- What a game's compendium shows (docs/TODO.md §1, "Compendium visibility"). Everything
-- beyond plain 5e of the game's edition, and monsters for players, defaults to hidden.
ALTER TABLE campaigns ADD COLUMN compendium_all_editions INTEGER NOT NULL DEFAULT 0
    CHECK (compendium_all_editions IN (0, 1));
ALTER TABLE campaigns ADD COLUMN compendium_show_playtest INTEGER NOT NULL DEFAULT 0
    CHECK (compendium_show_playtest IN (0, 1));
ALTER TABLE campaigns ADD COLUMN compendium_show_universes_beyond INTEGER NOT NULL DEFAULT 0
    CHECK (compendium_show_universes_beyond IN (0, 1));
ALTER TABLE campaigns ADD COLUMN players_can_see_monsters INTEGER NOT NULL DEFAULT 0
    CHECK (players_can_see_monsters IN (0, 1));
