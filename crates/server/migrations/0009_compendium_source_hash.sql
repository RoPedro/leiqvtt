-- A fingerprint of what was stored for each source (SHA-256 over its entries), so a
-- re-import skips sources whose content hasn't changed (docs/TODO.md §1).
ALTER TABLE compendium_source ADD COLUMN content_hash TEXT;
