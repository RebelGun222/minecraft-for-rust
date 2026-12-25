# Packet 9 candidate: ordinary fast thermal stations

Initially developed against ba9d245d, then integrated on top of Preview #8. Test-branch candidate; not a published release.

## Admission: exact 26.4 facts, no fabricated starter stock

From the repository's pinned `atomic-client/assets/recipe-rules-26.4.json`,
expand each processing recipe's ingredient tag to canonical item keys:

| Station | Recipe IDs | Distinct executable input keys | Ambiguous key mappings |
|---|---:|---:|---:|
| Furnace | 73 | 163 | 0 |
| Blast furnace | 25 | 62 | 0 |
| Smoker | 9 | 9 | 0 |

Reproduce:

```sh
python3 tools/atomic264_station_admission.py
```

Actual recipe grid:
- blast furnace: five iron ingots, a furnace, three smooth stone. Smooth stone
  comes from stone and stone from cobblestone: six furnace processing jobs
  for three smooth stone (each 200 ticks at ordinary speed).
- smoker: four entries from the actual logs item tag around a furnace.
- smoking accepts potato, beef, chicken, cod, mutton, porkchop, rabbit,
  salmon, kelp. No other inputs admitted.

### Reachability is not complete

The existing ordinary Atomic starter has five logs, eleven Stone blocks and
five iron-ore blocks. It remains byte-for-byte unchanged in this candidate.
Without additional natural resources:

- Blast furnace needs at least 14 cobblestones for a wooden-to-stone pick route,
  furnace and three smooth stone. The starter's eleven are exhausted by stone
  pick (3) and furnace (8). Its five iron ores are exhausted by the five
  ingots in the blast-furnace recipe, so no additional raw iron remains even
  if the smooth-stone constraint were solved.
- Smoker requires four unprocessed logs in addition to the wooden pick,
  workbench and furnace bootstrap. The minimum wooden-tool bootstrap consumes
  9 planks (4 table + 3 pick + 2 stick recipe), which needs three logs:
  at least seven logs total, versus five. Moreover, ordinary Survival does not
  produce any of the nine smoking ingredients through actual farming,
  animals, fish, or kelp; crafting/registry exposure alone is not acquisition.

Therefore neither station is presented here as obtainable and useful from
the current fresh ordinary template. No added re-spawning resources, artificial
food, starter inventory, grants, new rooms, or hidden controls mask this gap.
Natural-world generation, ordinary food acquisition and full progression require
separate verified work.

## Candidate implementation

An explicit controlled synthetic v10 prepared-stock fixture contains only
registered 26.4 item IDs. It represents the stock that could exist in a
previously progressed world; **not evidence of acquisition in this game**.
The actual production 3x3 cursor-driven recipe grid consumes those stacks,
ordinary physical placement stores distinct BlastFurnace and Smoker materials,
and ordinary right-click opens the existing 39-slot thermal editor with the
proper caption. Input/fuel/outputs, ticking and XP use the same persistent
`thermal264` core and exact 26.4 recipe/fuel tables; no parallel handcrafted
processing or fuel table was added.

Catalog metadata is generated from the existing numeric dry harvest plan for
the two exact block keys. Full-cube placeholder visuals are deliberately
not authentic Java textures, facing or lit block-state rendering; no claim
of visual state parity is made.

A new ordinary outer save v11 owns these material identities and station
companions. Older/practice/generic Creative/world readers cannot accept
station-bearing v11 data or freely place a station without its companion.
First real migration keeps `survival.pre-stations-v11.json` byte-for-byte.
Old outer schema and ordinary Furnace continue to behave unchanged.

The empty-station break subset is verified against the pinned mcmeta
7161196877ca83314bf2ebf209f4def73fe0456f and Minestom 26.4-rv1 canonical table
hashes (already in `loot-index-26.4.json`):

- blast_furnace: 982c34c1126a240bea490d08c3e5f7bf4e7dd72b1c1cfda8ea473d375a443b06
- smoker: ce260907514e113b72752997924ca62a47f9f40472da8894a4b2bb7456adb763

Both table structures contain one self item with survives_explosion and
copy_components of custom_name from the entity. Ordinary stations contain
no custom_name/components, the actual host rejects a nonempty break before
mining, and only the plain non-explosion/known-harvest subset is admitted.
Generic custom names, explosion, enchantment and block-state data are not
admitted by this candidate.
The conservative refusal to break an occupied station is a known gameplay
limitation, not vanilla inventory-spill parity. Fractional XP in play may be
zero or one per individual smelt; only the deterministic test selects a
fixed roll.

## Evidence and how to repeat

```sh
cd atomic-client
cargo test --locked --offline --lib ordinary_fast_stations
cargo test --locked --offline
```

Test-first red: real matched blast-furnace grid output could not be placed
in ordinary Survival; `place_against` returned false. Green: both actual
grids, two distinct placed cells and exact thermal identities, ordinary
ray recognition and shared real mouse-slot editor operations, incompatible
input rejection, nonempty break safety, 99+1 active ticks, one iron ingot
and one baked potato plus deterministic XP, v11 save and two reopens,
mismatched/duplicate/missing/future/old/practice records refused unchanged,
plain-empty exact station drops and one tool use per successful break.
Legacy save backup remained byte exact.

**Native Windows GUI and Java 26.4 physical comparison are not run.**
Future manual smoke on an isolated prepared ordinary v10 fixture (never a
real player's file): use the checked stock embedded verbatim in the test
`ordinary_fast_stations_from_prepared_fixture_use_real_crafting_and_slot_transactions`,
RMB workbench, craft each actual grid, place the selected items on distinct
cells, RMB each station, try mismatched input, transfer matching input+fuel,
close/F5 partway, reopen and inspect one result each and XP, then mine empty
stations with actual pick. Repeat two full exits/reopens. Current fresh
world cannot substitute for this fixture.
