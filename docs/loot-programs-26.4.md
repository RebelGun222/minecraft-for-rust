# Deterministic ordinary block loot programs (26.4)

## Baseline (prior #12 evidence)

This was the first production slice of a common interpreter, not full Java
loot compatibility. Compile the entire strict family, not a hand-maintained
list of drops: 1028 of 1226 structurally cross-checked block tables, including
the preexisting 723 self-one + 106 slab plans and **199 additional table
programs**. 198 block tables were denied at baseline (current deny list updated below).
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

Prior #12 typed program asset SHA256:
361ede91e7f1933c46e34b29befedde0fe8515551e89e2d02887f23ce01d9df2.
Reproducible deny list is sorted by exact block key; successful rows carry
their original source schema hash. No full raw loot table bundled anew.
All old mode states checked against old executor; concrete plain stone,
glass, slab and log and actual mine/pickup/save/reopen behavior tested.
Baseline independent source-form oracle in tools/loot-reference264 compared all
34,420 admitted state outputs (28,805 old, 5,615 new), bare and plain
unenchanted pickaxe with supplied eligible harvest, against explicit
Minestom state IDs/properties: 2,931 empty outputs, 899 distinct nonempty
item IDs, digest 3c5406600aa86f1994d3645828c7322dcf717c14b7cd73fffe64a4fbee371848.
Rust independent differential test passed. Native Windows input and real
Java comparison remain untested; no Java byte/seed parity or multiplayer claim.


## Current extension: pure Fortune-zero ore drops (#13 candidate)

Of the 198 previously denied block rows, operator table presence (overlap,
not additive) ranked: survives_explosion 103, copy_components 71,
explosion_decay 65, Silk predicate 56, set_count 50, shear predicate 35,
apply_bonus 31 (ore_drops 17 / uniform_bonus_count 10 / binomial_with_bonus_count
4), table_bonus 20. The resource family is best for real ordinary iron ore;
copy_components needs real block-entity components, and uniform/binomial may
draw even when visible output is unchanged. Other 194 contexts remain
110 entity + 58 chest + 26 gameplay (21 gift, 4 fishing, 1 barter); prior
direct-pool donor probe exercised 54 non-block rows only as data, not game
events. No new mob/chest/fishing event has been invented.

One exact additional compiler term is accepted:
`apply_bonus` / `minecraft:fortune` / `minecraft:ore_drops` with precisely
these fields. Known ordinary Atomic Stack or bare hand means Fortune 0;
unknown/enchantment context still fails. Original pinned VoxelCraft MIT
[function.rs lines 490–517](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/function.rs#L490-L517)
returns input without calling RNG at level 0. Independent Pumpkin GPL-only
[loot/mod.rs lines 360–374](https://github.com/Pumpkin-MC/Pumpkin/blob/87cc42ad5031651bcb2775b4c181e25f38b39b27/crates/pumpkin-core/src/world/loot/mod.rs#L360-L374)
confirms that control flow (review only, no code imported). Uniform and
binomial are expressly rejected. The separate dev reference
`tools/loot-reference264/ore_zero_reference.py` verifies SHA-256 of the
source, extracts the two untouched MIT formula match arms, and compiles
them into a counted host. Four level-zero calls: count unchanged and
generator calls/state unchanged; positive-level control: exactly one call.
Production uses source-derived primitive with a denying RNG closure and
separate counted-generator state test. That proves no draws in this
admitted branch, not native Java sequence parity or general RNG admission.

| Rows | old self-one | old slab | newly compiled vs before #12 |
|---|---:|---:|---:|
| 1039 | 723 | 106 | 210 |

All prior 1028 program rows compare identical by complete JSON value;
11 additional whole rows, each one state: coal_ore, deepslate_coal_ore,
deepslate_diamond_ore, deepslate_emerald_ore, deepslate_gold_ore,
deepslate_iron_ore, diamond_ore, emerald_ore, gold_ore, iron_ore,
nether_quartz_ore. The six other ore_drops rows remain denied: amethyst_cluster has additional
unadmitted fields/conditions; copper_ore, deepslate_copper_ore, lapis_ore,
deepslate_lapis_ore, nether_gold_ore use nonconstant set_count. Deny list now 187. Only **iron_ore** newly uses
the actual ordinary game interpreter route. Coal remains practice-only;
other new rows remain verified data-only. Existing iron dry mining tool
eligibility, grounded guard, timing, wear, wrong-tool no-drop and v10 save
guards are unchanged; removed old manual raw_iron_drop. Same route now
emits post-commit receipt for iron state134. Tests use actual starter ore
with wooden/stone picks, invalid wear refusal, mine/pickup/two reopens.
This is not 11 new placeable blocks or new gameplay features.

Current independent source-form golden (regenerate using oracle README):
1039 rows / 34,431 state IDs / 28,805 old / 5,626 new / 2,931 empty /
905 distinct nonempty item IDs. Exact digest:
a2f53a2595040f1d3c6369ac9ce8c8e3742813b876d6f19bcc002513038311b7.
Current typed asset SHA-256:
69a9978523012d0b6ecc65744390ceed56c1434c44440cca4ac4136f5fd8b9ab.


The optional component family is maintained separately from this plain-state
asset; the 1039/34431 plain denominator and oracle are unchanged. See
[loot-component-programs-26.4.md](loot-component-programs-26.4.md)
for 26 state-invariant data-only templates and 3 validated ordinary
thermal routes.
