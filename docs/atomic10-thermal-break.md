# Ordinary thermal station destruction — isolated proposal, not a release

Initial independent baseline: atomic-9-blast-isolated, commit 1602c74c9868460dffcb0eb50145c7e2c6c3f7fe
(ordinary furnace, blast furnace and smoker). The isolated patch was then integrated with the Preview #9 source. Tests operate on disposable files only; no stable profile or public release is modified. No material is granted in the production path.

## Independent evidence, scope, limitations

Pinned Java 26.4 factual sources, no executable or original artwork:
Minestom data 26.4-rv1 and mcmeta 7161196877ca83314bf2ebf209f4def73fe0456f
contain three structurally identical block loot tables:
- furnace block ID 253, default state 6884, hardness 3.5, requiresTool true;
  table SHA 88001b053defb551c63a7d128166323dd973bdc337e24227ffe8bf970408e8f5
- blast furnace ID 941, state 24949, hardness 3.5, requiresTool true;
  table SHA 982c34c1126a240bea490d08c3e5f7bf4e7dd72b1c1cfda8ea473d375a443b06
- smoker ID 940, state 24941, hardness 3.5, requiresTool true;
  table SHA ce260907514e113b72752997924ca62a47f9f40472da8894a4b2bb7456adb763

All are stateful (8 states). Each loot table specifies the self block item
with survives_explosion and copy of custom_name only. No inventory or stored
XP appears in those loot tables. Ordinary thermal storage has no custom name.
Existing harvest264 cross-check establishes wood or better pickaxe, with
tool-specific speed. Thus normal plain block loot is separately tool-gated.

Open-source comparator: **VoxelCraft (MIT or Apache-2.0)**, commit
af4618ba05e64ba59d168053767733027af32488:
- https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/furnace.rs#L628-L631
- https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/furnace.rs#L765-L779
  SHA e5b1ed72b862652727180196cef5e324ee4b03f8441ff7ad2efb618a83e7792d
- https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/mod.rs#L3959-L3992
  SHA 2a45731ae2f327ba9a7cedfeb2d308362386c62db84d00d57935cb9cd3f9d184

The comparator actually removes the companion when the block is replaced,
emits all three slots independent of block-drop permission, then releases
one XP award per used recipe. Its own test checks items, XP and companion
removal. This donor targets **26.3**, not 26.4. No source was copied into
the patch. It establishes a useful conservative Atomic transaction model,
not Java 26.4 parity. The Pumpkin parity tracker explicitly identifies
furnace XP on output/break as missing (#4496), so it was not treated as a
verified implementation. Exact Java 26.4 block-entity side effects and
orb pickup/timing are still unverified.

## Narrow proposed behavior

Ordinary player direct block break, on verified dry grounded context, bare
hand or admitted plain pickaxes only. Block item is emitted only if
harvest eligibility is true; contents and accumulated XP are separate.
No explosion, piston, command removal, multiplayer, effects, enchants,
or arbitrary custom data. Legacy Mine practice furnace guard unchanged.

Atomic's existing Drop serialization stores no wear and accepts count=1
except separately documented slab count. Rather than alter any existing
save format or silently repair a tool, plain admitted contents emit unit
drop records and the entire MAX_DROPS capacity is reserved before commit.
Worn stacks, practice-only compacted items/gate, or unrecognized item/stack
representations fail closed and remain in the station. No item or floor
drop is created from consumed fuel or unfinished progress.

Thermal's preexisting per-recipe XP rounding is factored into a shared
non-mutating helper used by both extraction and destruction. The host
preflights the worst rounding bound against persisted u64 experience
capacity before drawing RNG, then stages actual awards and the entire
contents before world removal. The companion is removed once only after
world removal success, and the staged contents/XP committed. An already
automation-extracted output does not cancel accrued XP. Atomic credits its
existing persisted player XP total, NOT a modeled world XP orb; this is an
explicit divergence from the donor's spatial orb representation.

The new ordinary Furnace branch uses the verified harvest plan but does
not force an unrelated v10 format upgrade for bare/wood/stone picks. v9
ordinary-furnace and v11 fast-station saves remain their prior versions.
Existing helper replay's obsolete "all filled break forbidden" check is
changed to the verified airborne refusal condition, still preserving
state and wear; direct filled-break tests separately replace the old
policy. The old practice-filled guard test remains unchanged.

## Verification

Test-first original branch failed:
filled_ordinary_stations_break_once_spill_save_pickup_with_and_without_tool
returned Failed("Take the contents out before breaking the furnace")
instead of Progress(26,27).

Final isolated tests:
- 5/5 focused thermal_break_tests pass. Three station families x 2
  tool contexts: actual placement/thermal ticking/progress/break, block
  drops only with pick, contents and XP independent, saved state before
  break and after break/pickup/reopen, unchanged v9/v11 headers, repeat
  mining no duplicate.
- capacity and XP counter overflow rollback exactly (all state, wear,
  contents, existing drops and XP), then successful retry.
- output already drawn via automation still pays XP once at break.
- worn input and compacted fuel fail closed and retain state; unsupported
  compacted fuel's existing save bytes unchanged.
- Complete client lib suite 226/226, including prior ordinary and Mine
  furnace, fast-station, thermal, save and recipe tests.

The fixture stocks are deliberately test-only and do not establish an
acquisition route for all ingredients; no production starter resources
were added.

The integrated test extends the initial hand/stone subset: all three station
families × bare hand and seven plain pickaxes (wooden, stone, copper, iron,
golden, diamond and netherite), 24/24 valid per-context traces. Each verifies
the penultimate tick, the final tick, one durability increment, independent
contents / XP, committed world removal and save/reopen. For the ordinary
furnace, the first real use of an admitted registry pick explicitly upgrades
ordinary v9 to v10; older atomic wood/stone tools do not. This says nothing
about an acquisition route for every pick type.

Reproduce on the integrated branch:

    cargo test --locked --manifest-path atomic-client/Cargo.toml thermal_break_tests
    cargo test --locked --manifest-path atomic-client/Cargo.toml

Windows real mouse / two restarts is a separate CI gate using one explicitly
prepared blast-furnace layout and a stone pickaxe, not 24 native UI cases.
