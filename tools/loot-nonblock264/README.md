# 26.4 non-block loot: next verified mass slice (audit only)

**Recommendation: compile 23/58 confirmed container tables first, as one
strict plain-output weighted/multi-pool grammar.** They include all 16
village chest tables, three trial-chamber tables and four other chests.
This is the largest coherent *nonempty* family that passes this deliberately
restricted grammar (the 52 entity rows include 30 empty tables). No new
game context or engine is implemented here.

Existing Atomic chest exercise already has a sealed, once-only container,
atomic transfer, capacity checks and its own save. Its armorer profile
still targets 26.3, but the exact restricted plain item/weight/count
projection agrees with the separate pinned 26.4 armorer table. Keep that
old practice save/RNG contract intact: a new 26.4 source-backed container
must use an explicitly versioned host and not reread or reroll old slots.

## Inputs and denominators

- Existing exact two-source loot index: mcmeta
  `7161196877ca83314bf2ebf209f4def73fe0456f`; Minestom data-26.4-rv1 SHA256
  `e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb`.
  Verify every one of these 194 canonical source table digests against the
  existing index. All 327 explicit emitted item IDs exist in the exact
  1,686-item registry; all 1,686 stack limits independently compared to
  the archive.
- Of previously matched 1,420 tables, 1,226 are blocks and intentionally
  out of scope. The 53 single-source-only groups are also out of scope.
- Current 26.4 block IR handles one deterministic pool/entry, conditions
  and selected modifiers. It is not a weighted/multipool evaluator.
  Existing `rules/roll.rs` has weighted selection, multiple pools and
  number providers, but its `Random` is Atomic's test/replay seed generator,
  not claimed Java RNG. Existing `LootCrate` packs stacks in slot order and
  merges equivalent items, not validated Java shuffling/splitting.

| Context | Tables | Pools | Literal rolls / uniform | Top-level entries | Multi-entry pools | Explicit weight fields | Condition-bearing tables | Modifier-bearing tables |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| chest | 58 | 133 | 71 / 62 | 821 | 117 | 543 | 5 | 54 |
| entity | 110 | 125 | 124 / 1 | 146 | 10 | 8 | 40 | 61 |
| fishing | 4 | 4 | 4 / 0 | 26 | 4 | 19 | 2 | 2 |
| gift | 21 | 21 | 21 / 0 | 74 | 13 | 9 | 1 | 1 |
| barter | 1 | 1 | 1 / 0 | 19 | 1 | 19 | 0 | 1 |
| **Total** | **194** | **284** | **221 / 63** | **1086** | **145** | **598** | **48** | **119** |

67 tables have multiple pools, 84 have pools with multiple top-level entries,
68 have explicit weights (117 pools), 36 pools have conditions, 3 have pool
modifiers. 30 tables have no pools; they are all entity tables. 194/194
have different named random-sequence IDs matching their own table IDs.
Only one table, fishing root, has three quality fields, and none of these
194 tables carries a bonus_rolls field.

Recursive entry nodes: 1,105 = 1,034 item + 39 empty + 29 loot_table + 2
alternatives + 1 tag. There are 29 nested-table reference occurrences in
six tables, to 25 distinct targets; every target exists in the previously
two-source-matched index (not necessarily executed/admitted).

### Operator and random/context pressures

Occurrence counts (tables with at least one, in parentheses):

- 677 typed uniform providers (115); 63 specifically supply pool rolls.
  11 linear providers (11), inside enchanted chance expressions.
- set_count 608 (115), entity enchanted_count_increase 82 (51), random_chance 7 (7),
  random_chance_with_enchanted_bonus 11 (11).
- enchant_randomly 52 (19), enchant_with_levels 34 (9), set_damage 28 (12),
  set_potion 32 (12), exploration_map/filtered/discard each 18 (5).
- entity_properties 65 (22), killed_by_player 24 (22), damage_source_properties
  8 (4), location_check 10 (3), furnace_smelt 19 (16).

These are marginal counts, not disjoint sets or proof of execution.
See the machine report for every operator and row denominator.
Open-water, biome, event identity, actual attacker and item components
cannot be made up from source operator names. Fishing root references
fish/junk/treasure and its quality alters weights with luck.

## Strict bounded grammar, static results only

Accept only exact verified source rows, whole table or reject with first
divergent JSON location:

- table with ordered pools and named sequence identity; pool integer
  literal or uniform interval (0..256 audit bound), no conditions or
  nonzero luck-bonus; one or more item/empty entries;
- known canonical item, default or positive bounded integer weight,
  zero quality, zero or more set_count modifiers with bounded literal or
  inclusive integer uniform value, no additive count, conditions, references,
  extra unknown fields or nonplain payload;
- retain raw ordered roll products before capacity handling; maximum
  possible split count at registry cap is conservatively bounded. Each
  candidate chest is at most 15 raw split stacks (before merges) within
  a 27-slot inventory. This is a capacity bound, not a slot-fill algorithm.

| Context | Passed whole-table grammar | Nonempty |
|---|---:|---:|
| chest | 23/58 | 23 |
| entity | 52/110 | 22 |
| fishing | 1/4 | 1 |
| gift | 19/21 | 19 |
| barter | 0/1 | 0 |
| **Total** | **95/194** | **65** |

The 23 chests include village 16/16, trial 3/13, other 4/29. Maximum
raw split stacks 15 (village fisher); maximum count from any one entry
12 (spawn bonus chest), maximum total count bound 83 (shipwreck treasure),
maximum rolls 13 (shipwreck treasure). All 37 candidate multi-entry chest
pools were independently ticket-expanded and compared against cumulative
interval lookup for all 1,239 tickets; 131 uniform chest fields had both
endpoints checked. Exact armorer's 1..5 rolls and four existing item
choices compare with 26.4, not a new random outcome claim.

First rejected chest examples: igloo_chest conditional pool (random
chance), buried_treasure pool-level potion modifier, trial_chambers/reward
nested table, Ancient City set_damage, woodland mansion enchantment.
Even if the remaining pools are simple, the *whole table* remains denied.

## Existing licensed donor and limits of execution evidence

The already pinned MIT/Apache-2.0 VoxelCraft
`af4618ba05e64ba59d168053767733027af32488` table.rs
(SHA256 `cb8c74a802b1207f42f3697133a1c11ef7a560486f897ed851bd73ed5c0946db`)
implements pool condition, number-provider rolls, luck bonus, entry
expansion, bounded weighted choice, empty outcomes, ordered modifiers and
outer modifier chains. Its number.rs implements integer/float uniform;
function.rs includes set_count; world/loot.rs supplies chest filling and
named sequence machinery. Donor source is from a neighboring implementation,
not a native Java 26.4 oracle. Existing pinned source locations:
[table](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/table.rs),
[number](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/number.rs),
[function](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/function.rs),
[world loot](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/loot.rs).

A separate existing minimal host executes **unmodified** donor table.rs
with controlled integer tickets (not donor Java-like RNG) and refuses
nonconstant providers, condition/modifier, refs/tags and other systems.
Against the actual non-block source rows this audit ran 69 tables:
47 entity, 19 gift, 2 chest, 1 fishing. 15 tables actually require a
weighted draw (12 gift, 2 chest, 1 fishing); others constant singleton
or empty. All 154 controlled endpoint cases and 100 draws passed against
independent ticket enumeration; output digest
`7516ed99059620095d9ab4be08b60bf23385c8171bbb564d3d13bbc8a26f4b9c`.
This does not execute the full 23-table candidate (uniform/count operators
are refused by that minimal host), or test Java RNG, container shuffle,
components, source of context, OS parity, or real in-game access.

Next work: reuse existing typed rule/one-time container transaction and
shared table-choice architecture rather than invent a third loot engine.
Compile the 23 supported rows with source receipts, injected RNG contract
and no fallback; validate staged output, item caps, no partial writes on
failure and no reroll after save/reopen, then independently witness the
existing native practice container using a versioned opt-in fixture
without changing old practice bytes. This is one actual host, not 23
newly attainable Survival chests. Ordinary world loot-table assignment,
chest block entity, world generation, Java seed/sequence state, and
slot distribution require separate verified work. Do not conjure
unsupported entity/fishing/gift events merely to claim those rows playable.

## Reproduce

No game source, assets or raw table sets are copied. The report stores row
identities, digests and numeric/categorical facts; the Rust donor harness
receives temporary source rows on stdin without recording them.

From the repository root, with the exact Minestom data-26.4-rv1 archive and the separately obtained pinned MIT VoxelCraft source (not its assets), set MINESTOM_ARCHIVE and DONOR_TABLE to those files. This command works exclusively in a disposable build directory and does not add a donor dependency to the game:

```sh
WORK=$(mktemp -d)
cp -R tools/loot-nonblock264/host "$WORK/host"
mkdir -p "$WORK/voxelcraft/src/loot_data"
cp "$DONOR_TABLE" "$WORK/voxelcraft/src/loot_data/table.rs"
cargo build --locked --manifest-path "$WORK/host/Cargo.toml"
python3 -B tools/loot-nonblock264/audit.py "$MINESTOM_ARCHIVE" \
  atomic-client/assets/loot-index-26.4.json \
  atomic-client/assets/registry-26.4.json tools/loot-nonblock264/report.json \
  --donor-harness "$WORK/host/target/debug/voxelcraft-loot-table-probe" \
  --donor-table-source "$WORK/voxelcraft/src/loot_data/table.rs" --check
```

The audit checks the pinned archive and donor source hashes, and individually checks all 194 table digests. Omit the donor options to compare just the independently computed metadata against the vendored report by supplying a separate output file; it will not include the donor-controlled test. The donor tester is not packaged with Atomic and is not a substitute for a Java run.
