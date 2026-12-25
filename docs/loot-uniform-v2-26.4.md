# Plain loot V2: source-backed candidate, intentionally not a playable host

**Status:** isolated compiler/evaluator with independent evidence, not wired
into ordinary world, inventory, saves, entities, fishing, gift or containers
at this stage. No old loot outputs, fingerprints, random state or save
formats changed; historical V1 implementation file SHA is still
`c826a138663fae99759f74690a613cd7cc4da6c5bbe594920eb4929d27e59ffb`. A caller must separately prove context and stage the
returned RNG snapshot, products and world edit as one transaction.

## Mass admission

Same 26.4 cross-checked source facts: pinned Minestom data-26.4-rv1 archive
SHA256 e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb,
index pinned mcmeta 7161196877ca83314bf2ebf209f4def73fe0456f. The compiler
requires the exact archive, registry, index, V1 asset and can_silk_touch
predicate hashes; it independently verifies all 1,420 matching table
canonical hashes. No raw source loot tables are delivered.

| Context | Source | Existing V1 subset | New V2 | Remaining denied |
|---|---:|---:|---:|---:|
| Block | 1,226 | 1,039 | 62 | 125 |
| Chest | 58 | — | 23 | 35 |
| Entity | 110 | — | 52 | 58 |
| Fishing | 4 | — | 1 | 3 |
| Gift | 21 | — | 19 | 2 |
| Barter | 1 | — | 0 | 1 |
| **Total** | **1,420** | **1,039** | **157** | **224** |

The 62 block tables add 464 exact static state IDs to the independently
checked V1 34,431: together 1,101/1,226 tables and 34,895 static states at
the **evaluator** level only. Existing separate component-owner programs
remain their own denominator; no blanket claim that any of these are
currently physically placed or acquired. V2 includes all seven previously
denied ores (copper and deepslate, lapis and deepslate, redstone and
deepslate, nether gold), chorus plant, glowstone, melon, sea lantern,
potted flowers, and other simple multi-pool/state-count tables, not merely
handwritten ore exceptions. All unsupported rows and first reasons in
`tools/loot-uniform264/denied.json`.

Each admitted numeric expression is bounded integer constant or literal
inclusive uniform (0..255). V2 retains ordered source pools, roll counts,
weighted item/empty choices, first-success alternatives for block rows,
state predicates, non-explosion behavior, exact no-Silk/Fortune-zero
context, set_count (no additive count), bounded limit_count, and exact
Fortune-zero formula distinctions. Other context-dependent non-block
conditions, luck values, references, tags, nonplain metadata, enchantment
payloads, unproved providers, unsupported count bonuses and component
functions are denied as a whole; no prefix of a denied table becomes loot.
A failure to evaluate one late operation discards the whole staged output.

**Important:** redstone's `uniform_bonus_count` invokes a bound-one draw
at Fortune zero in the pinned donor, after the 4..5 count draw (both lit
states); ore_drops at Fortune zero invokes none. Equal uniform endpoints
are also no-draw. No random outcomes, seed equivalence, or stream parity
with Java are claimed. Each plan accepts a copied caller RNG snapshot and
a bounded-draw function; the evaluator never uses global randomness,
modulo reduction of invalid tickets, or writes an inventory. The function
contract requires draws mutate only the supplied copied state. A later
host must choose and persist a verified RNG, install its new snapshot only
with successful world/drop commit, and handle capacities and rerolls.

## Independent execution

- Checked-in raw IR SHA256
  c739c66a73270867fb5492b8e384741b5199ed7268f0084d09ae9b77cc93430e.
- Independent Python oracle reads original Minestom tables, actual source
  state/property IDs and actual source item stack limits, and uses only V2
  **admitted identity names** (never the compiled expression trees).
- 157 rows × 559 table/state contexts, 12,606 controlled cases, 126,444
  exact bounded calls and 69,138 ordered output stacks. For each context,
  low/high base traces and every alternative ticket at each draw site on
  either base trace; expected per-row digest covers state, selectors,
  complete draw trace and outputs. This is not a Cartesian product of all
  multi-pool choices. Every distinct admitted uniform range is additionally
  tested for each integer ticket and singleton endpoints.
- Independent original MIT VoxelCraft executable fragment witness checks
  969 inclusive number/set-count cases, five zero-Fortune ore-drops and
  five zero-Fortune uniform-bonus cases (including exact calls), 250 original count-limit cases, 138
  weighted tickets; this is separate from the Python oracle.
- Regression tests reject unknown context/tool/state, unknown eligibility,
  denied rows, out-of-bound tickets, and late failure after previous
  outputs in a genuine chest without publishing an output prefix or
  mutating the caller's RNG.

Reproduction from repository root with exact pinned original inputs
available locally:
```sh
python3 -B tools/loot-uniform264/compile.py PATH_TO_DATA_JAR \
 atomic-client/assets/loot-index-26.4.json atomic-client/assets/registry-26.4.json \
 atomic-client/assets/loot-programs-26.4.json atomic-client/assets/loot-uniform-v2-26.4.json \
 tools/loot-uniform264/denied.json --check
python3 -B tools/loot-uniform264/oracle.py PATH_TO_DATA_JAR \
 atomic-client/assets/loot-index-26.4.json atomic-client/assets/loot-uniform-v2-26.4.json \
 tools/loot-uniform264/expected.json --check
python3 -B tools/loot-uniform264/donor_reference.py PATH_TO_PINNED_DONOR/src/loot_data
cargo test --locked --manifest-path atomic-client/Cargo.toml --lib loot_uniform264
```

Source license: same pinned MIT VoxelCraft source as old deterministic
interpreter, full notice in THIRD-PARTY.txt and third_party/voxel-loot.
No main/stable release changes or Windows GUI claim from this isolated
candidate. Do not silently activate it in a preview.
