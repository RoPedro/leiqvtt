# Class sheets: layout study

Study of the 11 fan-made, class-specific 5e sheets (pt-BR, 2014 rules) the GM uses as a
reference, and what our classic sheet should take from them. Written 2026-12-21.

The PDFs stay in the GM's downloads, not in the repo. This file describes **structure
only**: their ability texts and artwork are not copied here and must not ship with
leiqvtt.

Covered: Bárbaro, Bardo, Bruxo, Druida, Feiticeiro, Guerreiro, Ladino, Mago, Monge,
Paladino, Patrulheiro. **There is no Clérigo sheet**; §4 derives one.

Marks: **[seen]** is on the PDFs, **[data]** is in the 5etools class files, **[decided]**
is agreed with the GM (2026-12-21), **[proposal]** is our suggestion and still open.

**Status: documentation only, nothing built.**

## 1. Decisions [decided]

1. **Skills go under their governing ability.** Each ability box carries its own saving
   throw and skills, instead of three separate lists (§6.1).
2. **Ability blocks all have the same height**, that of the longest one (a save and five
   skills), so the boxes are evenly spaced as on the official sheet. This replaces the
   earlier choice of shrinking each block to its rows: the GM saw it built and preferred
   even spacing over the saved space (2026-12-22).
3. **Archived: exclusive layouts per class, and the feature cards.** There is one layout
   for every class, filled from the compendium's class data. §3 stays as a reference for
   *what* each class needs, not for how to draw it.
4. **Abilities open their full text on click** and can be **shared in the chat** (§6.2).
5. **Clérigo is modelled on the Druida** (§4), since there is no PDF for it.

## 2. Page 1 [seen]

A4 portrait, three columns of about the same width under a header band. The left column
is the same on every sheet, the middle starts the same and then changes, and the right
column belongs to the class.

```
┌ name ribbon ──────┬ race · background ─┬ emblem  CLASS NAME ──────┐
│                   │ alignment · XP     │ (level) subclass field   │
├───────────────────┼────────────────────┼──────────────────────────┤
│ 4 small stats     │ COMBAT (grey)      │ feature card      (lvl 1)│
│ ABILITIES (grey)  │ ATTACKS            │ feature card      (lvl 2)│
│  6 ability blocks │ RESOURCES (grey)   │ subclass card     (lvl 3)│
│                   │ class-dependent    │ …                        │
│ racial traits     │ (cards, favourite  │ …                (lvl 20)│
│ profs │ languages │  spells, slots)    │ (casters: spell list)    │
└───────────────────┴────────────────────┴──────────────────────────┘
```

Grey panels hold what is read or changed during play; white frames hold text and lists.

### Header

- Name; race, background, alignment, XP; then the class banner with an emblem.
- The round badge under the emblem has no label. Its form field is `Level`.
- The subclass field uses the class's own word: Caminho Primitivo, Colégio, Patrono, …

### Left column

- **Small stats (2×2):** Proficiência, Percepção Passiva, Inspiração, **Intuição
  Passiva**. The WotC sheet doesn't have the last one.
- **Ability block (×6),** in the order STR, DEX, CON, INT, WIS, CHA:
  - A framed box: name on top, **modifier large**, **score in the oval** below.
  - A rule runs right from the box's top, and the rows hang under it.
  - First row: the saving throw, marked with a **diamond**.
  - Then that ability's skills in alphabetical order, marked with a **circle** plus a
    **smaller circle** behind it. The fields are `Proficiency …` and `Expertise …`.
  - Each row is: marker, bonus, name. No "(DEX)" suffix, since the group says it.
  - Block height is almost constant, so CON (save only) leaves empty space.

  | Ability | Rows |
  |---|---|
  | Força | save, Atletismo |
  | Destreza | save, Acrobacia, Furtividade, Prestidigitação |
  | Constituição | save |
  | Inteligência | save, Arcanismo, História, Investigação, Natureza, Religião |
  | Sabedoria | save, Adestrar Animais, Intuição, Medicina, Percepção, Sobrevivência |
  | Carisma | save, Atuação, Enganação, Intimidação, Persuasão |

- **Traços raciais:** free text.
- **Proficiências:** six checkboxes (light, medium and heavy armor, shields, simple and
  martial weapons). Beside it: languages, then tools and others.

### Middle column, fixed part

- **Combat:** CA (shield shape) with a small inner shield for the **shield bonus**,
  Iniciativa, Deslocamento; current HP (large) with **max HP in the small square** at its
  corner, and temporary HP beside it; hit dice used / total with the class die printed in
  a badge (`d12`, `d8`, …); death saves, three successes and three failures.
- **Attacks:** name, bonus, damage/type. 3 to 5 rows, more for martial classes.

### Page 2

The same on all 11: name; age, height, weight, distinguishing mark, eyes, skin, hair,
scar; portrait; personality, ideals, bonds, flaws; background; allies; enemies;
additional traits; nine equipment slots (head, amulet, cloak, armor, hands/arms, two
rings, belt, boots), each with an attuned mark; PC, PP, PE, PO, PL; five magic items with
name, attuned and effect; backpack.

Nothing on it depends on the class.

## 3. The parts that change per class [seen]

> **Archived as a design** (§1, decision 3): we won't build a layout per class or these
> cards. Kept because it lists the resources, choices and abilities each class needs.

### 3.1 Resource panel

Built from four widgets:

| Widget | Looks like | Used for |
|---|---|---|
| **Counter** | used / total, optional badge below | Fúria, Chi, Inspiração, … |
| **Value** | square box with one value | Crítico Brutal, Ataque Furtivo, … |
| **Spell pair** | two linked circles | spell attack bonus, spell save DC |
| **Slot grid** | a column of checkboxes per spell level | spell slots |

| Class | Die | Attack rows | Subclass field | Resource panel |
|---|---|---|---|---|
| Bárbaro | d12 | 5 | Caminho Primitivo | Counter Fúria (badge: damage); value Crítico Brutal |
| Bardo | d8 | 3 | Colégio | Spell pair; counter Inspiração de Bardo (badge: die); values cantrips known, spells known, Canção de Descanso die |
| Bruxo | d8 | 3 | Patrono | Spell pair; counter Espaços de Magia (badge: slot level) |
| Druida | d8 | 3 | Círculo Druídico | Spell pair; counter Forma Selvagem (badge: max CR) |
| Feiticeiro | d6 | 3 | Origem de Feitiçaria | Spell pair; counter Pontos de Feitiçaria |
| Guerreiro | d10 | 4 | Arquétipo Marcial | Values Surto de Ação, Ataque Extra, Indomável |
| Ladino | d8 | 4 | Arquétipo Ladino | Value Dano de Ataque Furtivo |
| Mago | d6 | 3 | Tradição Arcana | Spell pair; values cantrips known, spells known |
| Monge | d8 | 3 | Tradição Monástica | Spell pair (DC is for chi); counter Pontos de Chi (badge: martial arts die) |
| Paladino | d10 | 5 | Juramento Sagrado | Spell pair; slot grid 1–5; counters Sentido Divino, Cura pelas Mãos |
| Patrulheiro | d10 | 4 | Conclave | Choices Inimigo Favorito (levels 1, 6, 14) and Terreno Favorito (1, 6, 10); then spell pair and slot grid 1–5 |

### 3.2 Spell area

| Class | Favourite spells | Slots | Spell list |
|---|---|---|---|
| Mago | 6 | grid 1–9 | 32 rows: level, **prepared**, ritual, name |
| Bardo | 5 | grid 1–9 | 32 rows: level, ritual, name |
| Druida, Feiticeiro | 4 | grid 1–9 plus a cantrips-known box | 32 rows: level, ritual, name |
| Bruxo | 4 | counter, not a grid | 32 rows: level, ritual, name |
| Paladino | none | grid 1–5 | 26 rows, "prepared" |
| Patrulheiro | none | grid 1–5 | 12 rows, "known" |
| Others | none | none | none |

- **Favourite spells** are the few cast all the time: name, range, casting time, a
  concentration mark, save, and a second line for the effect.
- This matches our split between the Attacks & Spells box (favourites) and a separate
  full spell list.

### 3.3 Feature cards

One card per ability: centred title, thin rule, text, and a round badge with **the level
it is gained** on the top right corner. Cards run in level order down the right column.
Martial classes start them in the middle column instead of a spell area.

| Card type | What it looks like | Examples |
|---|---|---|
| **Text** | short summary, not the book's full text | Evasão, Ataque Extra |
| **Text that scales** | one card, later levels in bold inside it | Surto de Ação (17), Indomável (13, 17) |
| **Text with a table** | small table in the card | Forma Selvagem, Fonte de Magia |
| **Choice** | titled, blank | Estilo de Luta, Dádiva do Pacto |
| **Choice list** | large, blank, badge = how many are known | Invocações Místicas, Opções Metamágicas |
| **Subclass** | generic title ("Característica de …"), blank, level filled in | every class |
| **Limited spells** | row per level: gained at, spell level, used, spell | Arcana Mística |
| **Group** | several abilities of one resource, each with its level | Chi (levels 2 to 20) |
| **Free text** | "Características adicionais de combate" | Bárbaro, Guerreiro, Ladino |

Cards by class (**S** = blank subclass card):

- **Bárbaro:** Fúria 1, Defesa sem Armadura 1, Ataque Descuidado 2, Sentido de Perigo 2,
  S 3, Ataque Extra 5, Movimento Rápido 5, S 6, Instinto Selvagem 7, Crítico Brutal 9,
  S 10, Fúria Implacável 11, S 14, Fúria Persistente 15, Força Indomável 18, Campeão
  Primitivo 20.
- **Bardo:** Inspiração de Bardo 1, Canção de Descanso 2, S 3, Canção de Proteção 6, S 6,
  S 14, Inspiração Superior 20.
- **Bruxo:** S 1, Dádiva do Pacto 3 (choice), S 6, S 10, Arcana Mística 11, S 14, Mestre
  Místico 20, Invocações Místicas (choice list).
- **Druida:** Forma Selvagem 2 (table), S 2, S 6, S 10, S 14, Corpo Atemporal 18, Magias
  da Besta 18, Arquidruida 20; plus a free box for known beast forms.
- **Feiticeiro:** S 1, Fonte de Magia 2 (table), Metamágica 3, S 6, S 14, S 18,
  Restauração Mística 20; plus Opções Metamágicas (choice list).
- **Guerreiro:** Estilo de Luta 1 (choice), Retomar o Fôlego 1, Surto de Ação 2, S 3,
  Ataque Extra 5, S 7, Indomável 9, S 10, S 15, S 18.
- **Ladino:** Ataque Furtivo 1, Ação Ardilosa 2, S 3, Esquiva Sobrenatural 5, Evasão 7,
  S 9, Talento Confiável 11, S 13, Sentido Cego 14, S 17, Elusivo 18, Golpe de Sorte 20.
- **Mago:** Recuperação Arcana 1, S 2, S 6, S 10, S 14, Dominar Magia 18, Assinatura
  Mágica 20.
- **Monge:** Artes Marciais 1, Chi 2 (group), Movimento sem Armadura 2, S 3, Defletir
  Projéteis 3, Queda Lenta 4, Ataque Extra 5, Golpes de Chi 6, S 6, Evasão 7, Mente
  Tranquila 7, Pureza Corporal 10, S 11, Idiomas do Sol e da Lua 13, Corpo Atemporal 15,
  S 17.
- **Paladino:** Sentido Divino 1, Cura pelas Mãos 1, Estilo de Luta 2 (choice),
  Destruição Divina 2, Saúde Divina 3, S 3, Ataque Extra 5, Aura de Proteção 6, S 7, Aura
  de Coragem 10, Destruição Divina Aprimorada 11, Toque Purificador 14, S 15, S 20.
- **Patrulheiro:** Inimigo Favorito 1, Explorador Natural 1, Estilo de Luta 2 (choice),
  S 3, Consciência Primitiva 3, Ataque Extra 5, S 7, Caminho da Terra 8, Camuflagem 10,
  S 11, Desaparecer 14, S 15, Sentidos Selvagens 18, Matador de Inimigos 20.

### 3.4 What the PDFs leave out

Compared with the 2014 class lists in the data. Ours should have these:

- **Ability Score Improvements and feats** appear on no sheet.
- **Bardo:** Pau pra Toda Obra (Jack of All Trades) 2, Especialização 3 and 10, Segredos
  Mágicos 10, 14 and 18.
- **Ladino:** Especialização 1 and 6, Gíria de Ladrão 1, Mente Escorregadia 15.
- **Druida:** Druídico 1.
- **Monge:** Defesa sem Armadura 1.
- **Guerreiro:** Retomar o Fôlego has a card but no use counter.
- **Paladino:** no counter for Canalizar Divindade, which every oath uses.
- **Multiclass** isn't supported: there is one banner, one hit die, one resource panel.

## 4. Clérigo, modelled on the Druida [decided]

The two are very similar: both are full casters who **prepare** spells, and both have
**one** main resource. Their differences, from the 2014 class data:

| | Druida | Clérigo |
|---|---|---|
| Hit die | d8 | d8 |
| Subclass | Círculo Druídico, level 2 | Domínio Divino, level 1 |
| Subclass abilities | 2, 6, 10, 14 | 1, 2, 6, 8, 17 |
| Main resource | Forma Selvagem: 2 uses, unlimited at 20 | Canalizar Divindade: 1 use at 2, 2 at 6, 3 at 18 |
| Resets on | short or long rest | short or long rest |
| Side value | max CR of the form: 1/4, 1/2 at 4, 1 at 8 | max CR for Destruir Mortos-Vivos: 1/2 at 5, 1 at 8, 2 at 11, 3 at 14, 4 at 17 |
| Extra | known beast forms | none |
| Spells | slots 1–9, cantrips known, prepared | the same |

Other Clérigo abilities: Intervenção Divina 10 (always succeeds from 20).

The Druida PDF's spell list has no "prepared" mark, only level and ritual. Ours needs
one for both classes, as on the Mago's sheet.

## 5. Where the content comes from [data]

Almost everything can be read from an imported 5etools class entry, so classes don't
need hand-made layouts:

| Sheet part | 5etools field |
|---|---|
| Hit die | `hd` |
| Subclass field label | `subclassTitle` |
| Save proficiencies | `proficiency` |
| Armor and weapon checkboxes | `startingProficiencies` (some classes list single weapons, which need text beside the boxes) |
| Abilities and their levels | `classFeatures` |
| Levels that give a subclass ability | `classFeatures` entries with `gainSubclassFeature` |
| Subclass abilities once chosen | the subclass's `subclassFeatures` |
| Choices and how many | `optionalfeatureProgression` (Estilo de Luta, Metamágica, Invocações, Pacto) |
| Counters and values by level | `classTableGroups` (Rages, Rage Damage, Ki Points, Martial Arts, Sorcery Points, Sneak Attack, invocations, pact slots) |
| Spell slots, cantrips, known | `casterProgression`, `cantripProgression`, `spellsKnownProgression`, `preparedSpells` |

What the data does **not** give directly:

- **Counters written only in prose:** Inspiração de Bardo, Forma Selvagem, Surto de Ação,
  Retomar o Fôlego, Indomável, Sentido Divino, Cura pelas Mãos, Canalizar Divindade. Each
  needs a small hand-written rule (total by level, when it resets), which fits the
  "hand-written rules" decision in TODO.md §1: mechanics only, no book text.
- **When any counter resets.** The class table has totals only.
- **Repeated features.** "Brutal Critical (1 die)", "(2 dice)" and "(3 dice)" are three
  entries. The PDFs show one ability that scales, and ours should too.
- **Tasha's optional features** (Steady Aim, Primal Knowledge, …) sit in the same list,
  marked `isClassFeatureVariant`. They must not show up as standard abilities.
- **pt-BR text.** The imported text is in English, so the full text on click is too.

## 6. What this means for our sheet

### 6.1 Ability groups [decided]

- The six groups replace the ability column, the saving throws panel and the skills
  panel. Order: FOR, DES, CON, INT, SAB, CAR; the rows are the table in §2.
- In each group: the box (modifier large, score in the oval), then the saving throw
  (diamond), then the skills (circle, plus a small second circle for expertise).
- Every block is as tall as the longest one (INT and SAB: a save and five skills), so
  FOR and CON leave empty space below their rows, on purpose.
- The box fills the whole height of its block, and a line from its top edge runs over
  the list, as on the PDFs. Without them the even spacing reads as wasted space.
- Rows stay clickable to roll. The "(DES)" suffix goes away.
- No server change: `Sheet.skills` already carries each skill's ability. Expertise is
  stored today but can't be set in the UI yet; the second circle adds that.

### 6.2 Abilities [decided, details proposed]

- Decided: clicking an ability opens its **full text**, and an ability can be **shared in
  the chat**.
- **Features column [decided, 2026-12-22].** It is the sheet's right column (§6.5). One
  container per feature, the same for every class and for multiclass characters (GM's
  mockup):

  ```
  ┌──────────────────────────────────────────┐
  │ Rage   Bonus Action                 (💬) │
  │ Barbarian, Level 1                       │
  └──────────────────────────────────────────┘
  ```

  - Title, then the action type beside it. No label when the feature needs no action.
  - Origin (class or subclass) and the level it was gained, below.
  - On the right, the chat icon (Tabler `message-circle`, given by the GM). Clicking it
    posts the feature in the chat: **title, origin, level and description**.
  - Clicking anywhere else opens the description.
  - The column **scrolls on its own** when there are many features.
- Subclass abilities join the list when a subclass is chosen. Abilities on the same
  resource (Chi) and repeated entries (Crítico Brutal) become one line.
- The full text can use the existing compendium reader.
- Sharing needs a new chat message kind (an additive protocol change). The browser sends a
  **reference** to the feature; the server checks that the sender may read it and fills in
  the title, origin, level and description.
- Long descriptions start folded in the chat, with a "show more" [decided].
- **Sharing hidden content [decided, 2026-12-22]: show it in the chat, keep it hidden
  everywhere else.** Everyone who receives the message can read that ability's full text,
  even if their compendium settings hide it. Nothing else changes for them: searching
  still doesn't find it, and the rest of that content stays hidden.
  - Example: in a 2014 game, Ana has "Show all editions" on and shares Tactical Mind, a
    2024 Fighter ability. Bruno has it off. He can read Tactical Mind from the chat, but
    his compendium still shows no 2024 content.
  - Only the shared ability is readable. Sharing one ability of a monster doesn't show
    its HP, AC or other actions.
  - The server enforces this (AGENTS.md rule 4): access comes from the chat message, for
    that ability only.
  - Proposal: ask the GM to confirm before sharing something the players can't see, to
    avoid spoilers by mistake.

### 6.2.1 Where the action type comes from [data, proposal]

The class JSON has no action field: Rage says "as a bonus action" only in its text.
Measured on the 5etools data (class and subclass features, without the ASIs):

| Source | 2014 (PHB) | 2024 (XPHB) |
|---|---|---|
| Structured, `class/foundry.json` (`activities[].activation.type`) | 4 of 493 features | 163 of 541 |
| Found in the text (bonus action, reaction, action) | 101 | 120 |

- **The Foundry file has the answer for 2024,** as data: Rage is `bonus`. It barely covers
  2014. The importer skips `foundry*` files today.
- **For 2014 the text works well,** because the books repeat fixed phrases ("as a bonus
  action", "use your reaction", "as an action"). All 101 hits were read by hand:
  - 90 are right.
  - 7 name two types and need the main one picked: Battle Magic, War Magic, Improved War
    Magic, Wild Shape, Combat Wild Shape, Invoke Duplicity, Elder Champion.
  - 4 are wrong: Arcane Charge, Hide in Plain Sight, Wild Magic Surge, Quivering Palm.
  - Among the features with no hit that still mention actions, none was a missed label.
- **For 2024 the text is weaker:** where the Foundry file names one of the three types, a
  plain text search agrees exactly in 99 of 126 features. Use the file first there.

Proposed order, first match wins:

1. What the player or GM set on the sheet.
2. A hand-written rule in the repo (the 11 cases above, and later fixes).
3. The Foundry file, for the same feature **and the same edition**. A 2024 answer is never
   used for a 2014 feature: Lay on Hands is an action in 2014 and a bonus action in 2024.
4. The text.
5. Nothing: no label.

The result is stored as a stable code (`action`, `bonus`, `reaction`, `special`) and
translated by the client. Not measured yet: races, feats and books beyond the PHB/XPHB.

**This is only the label.** Making Rage *work* (damage bonus, resistances, uses, advantage)
does need its mechanics written as rules, as D&D Beyond does. That is already decided in
TODO.md §1 ("Automation decisions"): hand-written rules, one feature at a time, and a
feature nobody automated just shows its text. The Foundry file also describes effects for
many 2024 features and can be a starting point.

### 6.3 Resources [proposal]

- One panel for every class, built from the four widgets of §3.1 and filled from the
  class data plus the small hand-written rules of §5. This is the same layout with
  different contents, not a layout per class.
- Counters spend and restore a use. Rage and similar are switches (already decided).

### 6.4 Principles [decided, 2026-12-22]

1. **Everything in a few glances.** The player finds what they need without hunting.
2. **Familiar.** Keep the WotC sheet's places and names where they work.
3. **More than paper.** Add what only a VTT can: click to roll, auto-import, full text on
   click, share in the chat, live values.
4. **Automate the trivial now, the rest step by step.** Skills and expertise are trivial.
   A feature whose mechanics aren't automated still shows and explains itself.
5. The videogame-like sheet stays a **later** goal, on the same backend.

### 6.5 Layout [decided, 2026-12-22]

```
        LEFT        │       MIDDLE        │        RIGHT
┌───────────────────┼─────────────────────┼─────────────────────┐
│ SKILLS            │ ACTIONS             │ FEATURES            │
│ ability groups:   │ the Attacks | Spells│ one container per   │
│ box, save, skills │ box                 │ feature (§6.2)      │
│ (§6.1)            │                     │ scrolls on its own ↕│
└───────────────────┴─────────────────────┴─────────────────────┘
```

**Rules, don't break these:**

- Three columns, in this order: skills, actions, features.
- Features stay in the right column. They **never** continue into the middle one, unlike
  some of the class PDFs (Bárbaro, Monge, Paladino, Patrulheiro).
- When features don't fit, their column scrolls; it doesn't grow the sheet or spill over.
- No tabs in place of the columns (an earlier proposal, dropped).

**Combat numbers [decided]:** CA, HP, initiative and speed sit at the top of the middle
column, above the Attacks | Spells box, as on the WotC sheet.

**Their place is reserved from the start [decided]:** the first version of the columns
already includes this container, before its contents work, so nothing else is put there.

```
MIDDLE COLUMN
┌ combat container (reserved) ────────┐
│ [ CA ]   [ Initiative ]   [ Speed ] │
│ [ HP: current / max ]   [ Temp HP ] │
│ [ Hit dice ]        [ Death saves ] │
├ Attacks | Spells box ───────────────┤
│ …                                   │
└─────────────────────────────────────┘
```

- It is its own component and grid area. Only combat numbers go in it.
- Initiative already works, so it moves there first. Proposal: the other boxes are drawn
  empty and dimmed with their labels, not clickable, until each one is built.

**Narrow windows [decided]:** when three columns don't fit, buttons on the sheet switch
between three modes:

| Mode | What it does |
|---|---|
| 1. Skills first | stacks skills, actions, features |
| 2. Actions first | stacks actions, features, skills |
| 3. Free scroll | keeps the three columns side by side, with vertical and horizontal scrollbars |

Details still proposed:

- The buttons appear only when the window is too narrow; a wide window always shows the
  three columns.
- **Mode 2, actions first, is the default** [decided]. The choice is remembered per person,
  in their browser.
- When stacked, the features list takes its full height and the sheet scrolls, so there
  is no scroll area inside another. In mode 3 the features column keeps its own scroll.

Not placed yet: resources, inventory and details.

### 6.6 Feature auto-import [data, proposal]

The player picks class, subclass and level, and the features appear. The compendium
already links each feature to its class, subclass and level (`compendium_class_ref`).
Tried on the GM's imported data with a Barbarian (Berserker) 5, a Monk (Open Hand) 6 and a
Cleric (Life) 6: every feature came out right, plus these extras to clean up:

| Extra | Example | Rule |
|---|---|---|
| Subclass placeholders | "Primal Path", "Divine Domain feature" | hide once a subclass is chosen; before that, show "choose a subclass" |
| Subclass introductions | "Path of the Berserker" | not a feature: use as the subclass's description |
| Tasha's optional features | "Primal Knowledge", "Focused Aim" | flagged in the data; off by default, the player adds them |
| Ability Score Improvement | level 4 | not a feature line; belongs to a later level-up step |
| Repeats that only improve | "Channel Divinity" 2 and 6, "Brutal Critical (2 dice)" | one line, the latest wording added to its description |
| Parts of a resource | Ki, with Flurry of Blows, Patient Defense, … | keep the parts as lines, since each has its own action type |

- The sheet stores **references** to entries, not their text. Raising the level adds
  features; lowering it hides the ones above it.
- The player can hide a feature or add one by hand (homebrew, feats, other classes).
- Class and subclass choices follow the game's compendium visibility, on the server.
- Race, background and feat features use the same list later.

### 6.7 Build order

1. **Class, subclass and level on the sheet, with feature auto-import (§6.6).** Include
   hit die and save proficiencies, which come from the same entry.
2. **Three columns (§6.5)** with the reserved combat container and the narrow-window
   modes, **and the features column (§6.2):** the scrolling list, description on click,
   action type (§6.2.1), show in chat.
3. **Ability groups (§6.1)** with settable expertise, and passive Insight.
4. CA, HP, speed, hit dice and death saves, inside the reserved combat container.
5. Resource counters with rests.
6. Spell slots and the full spell list, with prepared marks.
7. Inventory and details.

### 6.8 Built (2026-12-22)

Steps 1 to 3 of §6.7 and the layout of §6.5 are in the app:

- **Rules** (`crates/dnd5e/src/class_features.rs`): the cleanup of §6.6 and the action type
  of §6.2.1. The importer stores the Foundry file's answer as `activationType`, so data
  imported before this needs **one more import** to get the 2024 labels.
- **API** (`crates/protocol/src/sheet_feature.rs`): `PUT …/sheet/class`, `GET`/`PATCH
  …/sheet/features`, `GET …/features/text`, `POST …/features/share`.
- **Features come from the lists in the class and subclass entries**, not from their class
  columns: reprinted subclasses list features stored under the older edition's class.
  Checked on the real data: all 324 subclasses a class offers give features at level 20.
- **Who may read a text:** the sheet's owner and the GM always; anyone else looking at the
  sheet only when their own compendium shows the entry; everyone in the game once shared.
- **A new class** sets its saving throws and spellcasting ability and takes back the old
  class's. The hit dice show in the combat container.
- **Three columns hold down to a window about 740px wide** (GM's request); only below that
  do they stack and the buttons appear. Attribute boxes line up with the top of their
  list, beside the saving throw, not with its middle.
- **Not built:** the GM's confirmation before sharing something hidden from players, a
  "show upcoming" switch, and everything from step 4 on.

### 6.9 Race and proficiencies (built 2026-12-23)

The header has a race and, when the race has any, a subrace. Both list only what the
game's compendium shows that user, each with its source: "Elf (PHB)".

**Order of the choices** (class, subclass, race and subrace; `Filter::book_order` in
`crates/compendium/src/visibility.rs`): book by book, then alphabetically. Books go by
release date, oldest first in a 2014 game and newest first when 2024 content shows (a 2024
game, or "show all editions"), except that the XPHB then comes before every other book.
Undated books follow, led by PHB, XGE, TCE (or XPHB, TCE, XGE), then playtest material.
Other franchises (World of Warcraft) are always last.

**Where the proficiencies come from [data].** Not from the prose, and not from hundreds of
hand-written rules: 5etools already stores them as fields
(`"skillProficiencies": [{"perception": true}]`), including what the player chooses.
Compared with the text of all 393 imported race entries, the fields are right except for
these:

| Race | The text also gives | What we do |
|---|---|---|
| Dhampir, Reborn (VRGR) | two skills of choice | hand-written correction |
| Khoravar (EFA) | one skill or tool of choice | hand-written correction |
| Astral Elf, Eladrin, Sea Elf, Shadar-kai, Kalashtar (EFA) | proficiencies that change every rest | not on the sheet; the text says it |
| Githyanki (MPMM) | the same, but its fields list them as permanent, and as a tool where the text allows a weapon or a tool | follows the fields: one skill and one tool of choice |
| Human (Keldon) (PSD) | Strength saving throws | not on the sheet; tick it by hand |

New exceptions go in `CORRECTIONS` (`crates/dnd5e/src/proficiencies.rs`). The ones that are
mistakes in 5etools are logged in [FINDINGS.md](FINDINGS.md). Foundry's race
data isn't needed for this.

**Rules** (`crates/dnd5e/src/races.rs`):

- The importer stores every subrace merged with its race, so the subrace's entry has
  everything and only one entry's rules apply. Variants ("Elf; Drow Lineage", the 2024
  lineages) count as subraces.
- The plain version of a race is the race: "Human", not "Human (Base)".
- A subrace whose race is hidden stands on its own ("Elf (Pallid) (EGW)" in a 2024 game).
- Skills are ticked on the sheet and stay editable. The sheet remembers which ones the race
  ticked and takes back only those: a skill the character already had, or raised to
  expertise, is left alone.
- Changing the subrace keeps the picks that still fit; changing the race clears them.

**On the sheet:** "Other proficiencies & languages" sits under the skills, as on the WotC
sheet: armor, weapons, tools and languages from the race and the class, with the origin on
hover. The race's choices are fields in the same box, and a link in the header says when
some are missing. The features column links to the race's full text.

**API** (`crates/protocol/src/sheet_race.rs`): `GET …/compendium/races`, `PUT …/sheet/race`,
and new fields in `GET …/sheet/features`.

**Not built:** ability score increases (scores are typed in by hand, so adding to them could
count twice), speed, darkvision and resistances as sheet values, race spells and feats,
class skill choices, and backgrounds. Weapon proficiency is only
shown: attacks keep their own "proficient" box.

### 6.10 Class and race tabs (built 2026-12-23)

The features column has a **Class** tab and a **Race** tab (now **Origin**, §6.11), working like Attacks | Spells in
the actions box. Each has its own "About" button (the subclass's or the race's text) and its
own hidden features. Feats and anything added by hand are in the Class tab.

Both boxes share `SheetTabs.tsx`: the underline slides between the tabs, and one pane pushes
the other out at the box's edge, at the speed of the sidebar tabs and the toolbar
(`--transition-panel`; instant with animations off). Both panes stay mounted, so each keeps
its scroll position; the closed one is `inert`.

**Race traits** (`crates/dnd5e/src/race_traits.rs`) are the named blocks of the race's entry:

- Left out, because they only describe the race or the sheet shows them elsewhere: Age,
  Alignment, Appearance, Creature Type, Language(s), Size, Speed.
- Origin: "Elf" for the race's own traits, "Elf (High)" for the subrace's.
- Level 1, unless the text opens with the books' phrase for a later one ("When you reach
  character level 5, …"): then it appears at that level, as class features do. A level
  further into the text only improves the trait.
- The action type comes from the same phrases as class features. The few traits where that
  misleads (the action belongs to one of several options, as in Giant Ancestry) are in
  `NO_ACTION`.
- A trait isn't a compendium entry. On the wire it's a feature of kind `race_trait`, with a
  key made from the race's; hiding or relabelling it ends when the race or subrace changes.

### 6.11 Background, alignment and the header (built 2026-12-25)

**Header.** The name with the level beneath it, a divider, then three columns of two:
Background / Alignment, Race / Subrace, Class / Subclass. A choice with nothing to pick (a race
without subraces, a class before its subclass level) stays in its place, greyed out, saying
"No subrace option". In a narrow window the name and level go above the choices, and in a very
narrow one the choices become two columns.

**Background.** It works like the race (§6.9): the sheet stores which one, the player's picks
and the skills it put there, and reads the rest from the compendium
(`crates/dnd5e/src/backgrounds.rs`, `crates/server/src/sheet_background.rs`).

- A skill that both the race and the background give belongs to both, so it stays until
  neither gives it.
- When the data lists alternative sets ("one of these pairs"), the player picks from
  everything in them, as many as most sets give. They aren't asked which set.
- Its features are the blocks titled "Feature: …", plus the Ravnica guilds' spell lists. The
  Personality, Specialty and similar tables are only in "About".
- 2024 backgrounds, and some later 2014 ones, give a **feat**, or a choice of feats. It's listed
  as a feature that came with the background.
- Not applied, as with the race: ability score increases, starting equipment, and what the
  feat itself gives.

**Origin tab.** The Race tab is now "Origin", with the race's traits, then the background's
features and feats. "About <race>" comes first and "About <background>" beneath it. On the wire
`SheetFeature.given_by` says which choice a feature comes from.

**Alignment.** A button that opens the nine as a grid: chaotic to lawful across, good to evil
down. Each end has a color (good green, evil red, lawful yellow, chaotic blue, neutral grey), and
a card turns from the plain color into the gradient of its two on hover, on keyboard focus and
while it's the chosen one. The API uses the names (`lawful_good`); the sheet stores 5etools'
codes, as stat blocks do.

Hovering a card of the grid, or the button once there's an alignment, opens a small card that
follows the mouse with a description and an example. With the keyboard it opens beside the
focused one, and screen readers get the same text. The texts are ours, in the manner of the
books, in both languages. They're separate from the picker, to use elsewhere: names, texts and
colors are in `web/apps/vtt/src/alignment.tsx`, and the card that follows the mouse
(`components/CursorCard.tsx`) can show anything.

**API** (`crates/protocol/src/sheet_background.rs`): `PUT …/sheet/background`, and `background`
and `background_choices` in the sheet's features. `alignment` is part of `PATCH …/sheet`.

### 6.12 Hit points (built 2026-12-29)

- **Maximum:** the whole hit die at level 1, then half of it plus 1 a level, each with the
  Constitution modifier (at least 1 a level). A stat block's own number wins. It can't be
  edited; clicking it on the box's top border goes back to it. Bonuses from races and feats
  (Hill Dwarf, Tough) aren't counted yet.
- **Current:** follows the maximum while unhurt, may go below 0, and isn't capped at the
  maximum. `-` and `+` change it by 1.
- **Typing:** Enter saves, leaving the box puts the old value back. With 20 showing, `20+5`
  and `+520` both add 5 (same with `-`); `5+20` is refused. A macro wins over a plain
  number: with 0 showing, `-10` is a `-1` typed before the 0.
- **Temporary:** a new amount or a decrease, never an increase; stops at 0. Damage in the
  hit points box doesn't take from it.
- The rules and macros are in `crates/dnd5e/src/hit_points.rs`, run by the server. The
  client sends the text and the value it was typed around, so a macro applies to the latest
  value when two people change it at once.
- **NPCs:** players who see the sheet don't get its hit points (docs/TODO.md §6, "Who sees
  what").

### 6.13 Death saves (built 2026-12-30)

Clicking the box's label rolls an unmodified d20 into the chat, and the server counts it: under
10 a failure (a 1 is two), 10 or more a success (a 20 fills all three). The circles can be
clicked to correct a count, and getting back above 0 hit points clears both. It can be rolled
at any hit points. Players don't get an NPC's counts. Rules: `crates/dnd5e/src/death_saves.rs`.

## 7. Open questions

1. **Personal summaries.** Should each ability also have a short note the player or GM
   can write, or is the full text enough? *Suggested: leave it out for now.*
2. **Future levels.** Show only what the character has, or upcoming abilities too?
   *Suggested: only what they have, with a "show upcoming" switch.*
