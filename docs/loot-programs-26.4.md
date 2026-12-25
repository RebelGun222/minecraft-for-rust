# Deterministic ordinary block loot programs (26.4)

This is the first production slice of a common interpreter, not full Java
loot compatibility. Compile the entire strict family, not a hand-maintained
list of drops: 1028 of 1226 structurally cross-checked block tables, including
the preexisting 723 self-one + 106 slab plans and **199 additional table
programs**. 198 block tables denied (see loot-program-denied-26.4.tsv).
194 non-block tables in the 1420 corpus remain outside this runtime family.
Additional 53 unsynchronized external-group tables remain outside.

| Classification | table rows | state IDs executed |
|---|---:|---:|
| old self-one | 723 | 28169 |
| old slab-state | 106 | 636 |
| newly compiled deterministic programs | 199 | 5615 |
| total family | 1028 | 34420 |

The old public audit/mode counts remain unchanged. Actual live ordinary
Survival routes are oak_log x/y/z, stone, cobblestone, oak_planks,
crafting_table, dry cobblestone_slab top/bottom/double, and the three already-playable basic/chiseled/cracked stone-brick variants. The three masonry variants reuse exactly the same state/tool resolver and fail before mutation on unsupported outcomes. This replaces
prior single oak route, ad hoc ordinary legacy drops and prior 26.3 slab
loot in these routes. Others (practice, ores, stations, grass/dirt,
Creative-only records) are deliberately not silently activated; 199 is new
**interpreter coverage**, not 199 newly accessible blocks or game mechanics.

Compiler consumes only pinned locally present Minestom archive already
checked against mcmeta 7161196877ca83314bf2ebf209f4def73fe0456f;
each table canonical digest matches the existing index. Explicit finite
schema: no-pool empty or one pool, roll=1, single entry, alternatives with
bounded children, item/empty; predicates always/survives_explosion,
exact silk-touch reference, confirmed matching state; fixed count <= stack
limit and explosion_decay. Denied unknown fields, null/missing required
values, nonconstant providers, other refs, dynamic/tag entries, weights,
unsupported modifiers, multiple pools etc before projection. Independently
compared single predicate via pinned mcmeta
[data/minecraft/predicate/tool/can_silk_touch.json](https://github.com/misode/mcmeta/blob/7161196877ca83314bf2ebf209f4def73fe0456f/data/minecraft/predicate/tool/can_silk_touch.json)
and Minestom predicate.json: canonical SHA256
83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5.
It tests level>=1 Silk Touch; current Atomic Stack explicitly has only
item/count/wear and deny_unknown_fields, so the actual known plain item or
bare hand has no Silk Touch. Unknown/enchantment-bearing future stacks do
not belong to this path. No explosion, no RNG, no fictional tag context.

Runtime takes actual registry state, real current Atomic held item or bare
hand and external HarvestEligibility. Unknown table/state/tool/eligibility
is Unsupported, never NoDrop. Entire result is validated before removal,
drop, wear or XP commit; no new save format. Opt-in ATOMIC_GUI_PROBE=1
prints exact source hash, state, drop/count after actual accepted break
commit. It is diagnostics only and does not change inputs or behavior.
See third_party/voxel-loot/ for MIT source attribution.

Reproduce with prior authorized archive in dev only:

    python -B tools/atomic264_loot_programs.py ../atomic-minestom-data.jar atomic-client/assets/loot-index-26.4.json atomic-client/assets/registry-26.4.json /tmp/loot-programs.json /tmp/loot-denied.tsv
    cmp /tmp/loot-programs.json atomic-client/assets/loot-programs-26.4.json
    cmp /tmp/loot-denied.tsv docs/loot-program-denied-26.4.tsv
    python -B -m unittest discover -s tools -p test_atomic264_loot_programs.py -v
    cargo test --locked --offline --manifest-path atomic-client/Cargo.toml

Generated typed program asset SHA256:
361ede91e7f1933c46e34b29befedde0fe8515551e89e2d02887f23ce01d9df2.
Reproducible deny list is sorted by exact block key; successful rows carry
their original source schema hash. No full raw loot table bundled anew.
All old mode states checked against old executor; concrete plain stone,
glass, slab and log and actual mine/pickup/save/reopen behavior tested.
Independent source-form oracle in tools/loot-reference264 compares all
34,420 admitted state outputs (28,805 old, 5,615 new), bare and plain
unenchanted pickaxe with supplied eligible harvest, against explicit
Minestom state IDs/properties: 2,931 empty outputs, 899 distinct nonempty
item IDs, digest 3c5406600aa86f1994d3645828c7322dcf717c14b7cd73fffe64a4fbee371848.
Rust independent differential test passed. Native Windows input and real
Java comparison remain untested; no Java byte/seed parity or multiplayer claim.
