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

### Ranger and Rogue (PHB) are missing the quiver in `startingEquipment`

- **Found:** 2026-12-25, 5etools v2.42.0
- **Where:** `startingEquipment.defaultData` of the 2014 class:
  - `data/class/class-ranger.json`, `"name": "Ranger", "source": "PHB"` (block at line 104;
    its text is at line 101)
  - `data/class/class-rogue.json`, `"name": "Rogue", "source": "PHB"` (block at line 81; its
    text is at line 76)
- **What's wrong:** the text next to it (`default`) gives the bow with "a quiver of 20
  arrows", linked to `quiver|phb`, but the structured list has only the bow and the arrows.
- **Why it's a mistake:** `quiver|phb` exists as an item, and the 2024 Ranger and Rogue list
  their quiver in `defaultData`. Of all the classes with both a text and a list, these are the
  only two where a linked item is simply absent from the list.
- **How it should look:** the quiver added next to the arrows:

  ```json
  "_": ["longbow|phb", "quiver|phb", "arrows (20)|phb"]
  ```

  for the Ranger's last group, and for option (a) of the Rogue's second group:

  ```json
  "a": ["shortbow|phb", "quiver|phb", "arrows (20)|phb"]
  ```

- **In leiqvtt:** nothing yet: starting equipment isn't used. It needs a correction when it is.

### Rakdos Cultist (GGR) marks a flavor table as its feature

- **Found:** 2026-12-25, 5etools v2.42.0
- **Where:** `data/backgrounds.json`, `"name": "Rakdos Cultist", "source": "GGR"` (line 20733):
  the table is at line 20850 and the feature at line 20906.
- **What's wrong:** `"data": {"isFeature": true}` is on "A Flair for the Dramatic", a table for
  choosing a performance style, and not on "Feature: Fearsome Reputation".
- **Why it's a mistake:** of the 175 backgrounds, this is the only one where a block titled
  "Feature: …" lacks the mark, and the only one where a block without that title has it.
- **How it should look:** the mark moved to the feature:

  ```json
  {
  	"type": "entries",
  	"name": "Feature: Fearsome Reputation",
  	"entries": ["…"],
  	"data": {
  		"isFeature": true
  	}
  }
  ```

- **In leiqvtt:** features are found by their title; the mark only counts in an entry with no
  titled feature (`crates/dnd5e/src/backgrounds.rs`).

### Custom Background (PHB) offers one tool where the book gives two

- **Found:** 2026-12-25, 5etools v2.42.0
- **Where:** `data/backgrounds.json`, `"name": "Custom Background", "source": "PHB"` (line 5480),
  the third set of `skillToolLanguageProficiencies` (line 5493).
- **What's wrong:** the sets are two languages, one language and one tool, and **one** tool.
- **Why it's a mistake:** the entry's own text gives "Languages and Tool Proficiencies: Two of
  your choice", and the other two sets add up to two.
- **How it should look:**

  ```json
  "skillToolLanguageProficiencies": [
  	{ "anyLanguage": 2 },
  	{ "anyLanguage": 1, "anyTool": 1 },
  	{ "anyTool": 2 }
  ]
  ```

- **In leiqvtt:** no correction needed: the player picks as many as most sets give, which is two.
