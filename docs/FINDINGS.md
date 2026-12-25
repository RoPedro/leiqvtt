# Findings

Mistakes we found in data that comes from outside this project, so they can be fixed or
reported upstream. How our own importer and rules work belongs in the other docs.

## 5etools inconsistencies

Only what we believe is **human error**: the entry contradicts its own text, or an equivalent
entry, and nothing in the 5etools code or format explains it. Deliberate simplifications and
things the format can't express don't go here.

Each entry says where it is (version, file, entry, line), what's wrong, why we think it's a
mistake, how it should look, and what leiqvtt does meanwhile.

### Dhampir and Reborn (VRGR) are missing `skillProficiencies`

- **Found:** 2026-12-23, 5etools v2.42.0
- **Where:** `data/races.json`, in the `race` array:
  - `"name": "Dhampir", "source": "VRGR"` (line 2354)
  - `"name": "Reborn", "source": "VRGR"` (line 13232)
- **What's wrong:** the "Ancestral Legacy" trait of both gives "proficiency in two skills of
  your choice", but neither entry has a `skillProficiencies` field.
- **Why it's a mistake:** Hexblood (VRGR, line 9185), the third lineage of the same book, has
  the same "Ancestral Legacy" text word for word, and does have the field. The code that
  completes `"lineage": "VRGR"` entries (`mergeSubraces` in `js/render.js`) adds ability
  scores and languages, not skills, so nothing fills the gap later. One visible effect: the
  "Skill Proficiency" filter on the races page finds Hexblood but not these two.
- **How it should look:** the same field Hexblood has, added to both entries:

  ```json
  "skillProficiencies": [
  	{
  		"any": 2
  	}
  ],
  ```

- **In leiqvtt:** corrected by hand in `CORRECTIONS` (`crates/dnd5e/src/proficiencies.rs`).
  The correction applies only while the field is missing, so an upstream fix takes over.
