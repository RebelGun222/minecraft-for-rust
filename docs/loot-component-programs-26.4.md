# Exact 26.4 custom-name component templates — isolated ordinary thermal route

## Verified matrix (71 whole block tables)

All rows come from the already dual-source-matched loot index plus the
local pinned Minestom archive (every canonical JSON SHA again verified).
The six include signatures are exact; every source is block_entity.
The 71-row TSV records each admitted or denied key plus whole source hash.

| Exact included components | tables | whole-template result | actual ordinary host |
|---|---:|---|---|
| custom_name | 34 | 19 exact self + survives_explosion, 7 exact self/unconditional, 8 statues also copy_state (denied) | furnace, blast_furnace, smoker only |
| custom_name, container, lock, container_loot | 17 | denied | shulker boxes absent |
| custom_name, item_name, tooltip_display, banner_patterns, rarity | 16 | denied | banners/components absent |
| bees | 2 | denied | bee hosts absent |
| pot_decorations | 1 | denied (also dynamic sherds) | decorated pot host absent |
| profile, note_block_sound, custom_name | 1 | denied | player-head host absent |

**26** complete invariant templates genuinely compiled: 3 real supported
thermal routes, 23 data-only (not in gameplay); 45 denied whole templates
(8 statue extra state + 37 other component schemas). Thus **68/71 remain
unadmitted to ordinary gameplay**. The chest-like rows are not activated:
Atomic ordinary Material/Save has no world chest, barrel, hopper, etc.
The existing 27-slot storage is player inventory storage, not a block entity.

The existing 1039/34431 plain-state asset, plain oracle, and prior plain
denial TSV remain byte-identical; this separate context family is not
added into that denominator. Component asset SHA256:
d6f2d3541dddde56b3858c22432ef7b17f89ad8eaa8cef9696586237df388924.

## What is proven, and what is not

The three actual 26.4 thermal loot tables have one pool with one item,
survives_explosion, and only the custom_name copying modifier. The item is
the station itself. Full source hashes:

- furnace: 88001b053defb551c63a7d128166323dd973bdc337e24227ffe8bf970408e8f5
- blast_furnace: 982c34c1126a240bea490d08c3e5f7bf4e7dd72b1c1cfda8ea473d375a443b06
- smoker: ce260907514e113b72752997924ca62a47f9f40472da8894a4b2bb7456adb763

Whole table source projection contains no test of facing, lit or inventory.
The registry has eight named states for each station (facing × lit); Thermal
records actual burn but Atomic does not record facing. Rather than guessing
a default state ID, the component evaluator has a **state-independent context
with state=None**, and only a compiler/runtime-proven invariant template may
use it. A state-dependent predicate without a confirmed state is an error.

Actual plain Atomic host is a matching `Thermal` record with `valid()`
successful. Thermal, Thermal::Stack, Survival::Stack, Survival::Save and
WorldDoc have deny_unknown_fields and closed plain schema, with no custom_name
or generic component storage and no ordinary renaming entry point. This
proves known absence for a validated ordinary Atomic record only. Missing,
wrong, invalid, unknown name or present name (unrepresentable) refuse before
drop/XP RNG or world/inventory mutation, even when outer eligibility is
ineligible. The typed component template accepts only KnownAbsent; a
hypothetical named record is not silently stripped and no Java import
claim is made. Ordinary practice remains the existing path.

The existing contents+XP transaction is unchanged; station item is decided
through the shared Pool/Entry/Modifier engine, while stored input/fuel/output
are validated separately (including worn/unsupported item refusal), capacity
reserved, XP overflow preflight performed before random fractional award,
then old world removal/spill/XP/wear commit occurs once. No new save schema,
no new item constructor or invented block state. Ineligible miner receives
no station item, but the verified independent contents and XP removal path
still executes as before. No Java RNG sequence equivalence claim.

## Independent donor source cross-check

Pinned MIT VoxelCraft af4618ba05e64ba59d168053767733027af32488:
- [world/kept.rs lines 248–289](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/kept.rs#L248-L289)
  constructs block entity component item view, including retained name.
  SHA256 4a1bff7a2d4ea4aa85cdcf4902ff030d8568d43cce83d6d08b2c4b3e2aeef591.
- [loot_data/function.rs lines 581–604](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/function.rs#L581-L604)
  filters source components according to include/exclude. Donor skips a
  missing block_entity_item; Atomic explicitly rejects unknown source.
  SHA256 7241b64b9b039787e932e02b5e3ff1b1f673c21d96dbfb089ae6ff6e0d2752e7.
- [world/furnace.rs lines 765–782](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/furnace.rs#L765-L782)
  removes owning thermal companion, takes all slots and separate XP awards
  as side effects independent of block_drops; its source comments describe
  AbstractFurnaceBlockEntity.preRemoveSideEffects.
  SHA256 e5b1ed72b862652727180196cef5e324ee4b03f8441ff7ad2efb618a83e7792d.
- [world/chest.rs lines 151–178](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/chest.rs#L151-L178)
  separately spills contents, unpacks waiting loot, while shulker takes a
  different stash-and-carry branch. Cannot conflate these with custom_name
  item projection. SHA256 a6eb36ba54d67a917d5b6fafdf10cde8f36164924defe0d1298aadc85ddb8f99.
- [world/mod.rs lines 3959–3991](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/mod.rs#L3959-L3991)
  upstream furnace saved-state and filled removal test. Source reviewed;
  not a Java native run. SHA256 2a45731ae2f327ba9a7cedfeb2d308362386c62db84d00d57935cb9cd3f9d184.

Selected upstream source files only were fetched and Git blobs verified;
no donor game assets or full binaries fetched or copied into this repo.

## Reproduce

    python3 -B tools/atomic264_component_programs.py ../atomic-minestom-data.jar atomic-client/assets/loot-index-26.4.json atomic-client/assets/registry-26.4.json /tmp/loot-component-programs.json /tmp/loot-component-matrix.tsv
    cmp /tmp/loot-component-programs.json atomic-client/assets/loot-component-programs-26.4.json
    cmp /tmp/loot-component-matrix.tsv docs/loot-component-matrix-26.4.tsv
    python3 -B -m unittest discover -s tools -p test_atomic264_component_programs.py -v
    cargo test --locked --offline --manifest-path atomic-client/Cargo.toml --lib component_template_data_only_and_three_validated_hosts_are_distinct
    ATOMIC_GUI_PROBE=1 cargo test --locked --offline --manifest-path atomic-client/Cargo.toml --lib thermal_break_tests -- --nocapture

Headless proof: all 26 typed templates independently compare source SHA and
expected singleton result with explicit synthetic KnownAbsent, but actual
ordinary host limited to three. Unknown/present and missing/wrong host,
unknown state test and unsupported generic route fail. All three station
state domains are explicitly probed for output invariance. Seven thermal
break tests include unchanged previous 3×8 full tool/filled station matrix,
wrong-tool no-drop, pickaxe wear, inventory pickup/save/reopen, capacity and
XP overflow, worn/unsupported contents refusal, corrupted name/component
save (21 cases across 3 station types) and missing/wrong living host.
Original bytes preserved on rejected load and re-save. Real accepted
post-commit diagnostics use `state=state-independent`, never fabricate
facing. Windows GUI remains untested for this extension.
