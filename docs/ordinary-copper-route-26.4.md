# Actual fresh candidate v16 natural copper route (test-only)

The existing physical player/ordinary inventory/thermal harness chooses a
real route in the candidate `Survival::new_ordinary_v16()` source constructor
(outer16/world13; before the separate default-entrypoint switch). Zero initial
items. No prepared supplies, direct world edits, teleport, flight, simulated
reward, or Java named-sequence/seed parity claim. The earlier staircase planner
from 41b434ad is reused without a second pathfinder, crafting grid, loot RNG or
smelting code. The old singleton-mining wrapper retains exact `1..=1` pickup and
all ray/tick/grounded/wear checks; its new counted form also checks real drop
range and actual count pickup, including aiming at an observed obstruction's
edge on every actual mining tick.

Independent pinned MIT jtbirdsell/voxelcraft `4ac206015d13bf7475ecbd3648a648ca767d7bae`,
`tools/worldgen-probe264/u6_stochastic_expected.json`: 71 actual normal copper
ore cells in candidate's middle layer; no lapis in this seed. From the actual
runtime-generated world, the planner selects `[-7,-43,-5]`, then the real nearby
`[-8,-43,-5]`. 42 descending steps; the first access budgets 127 uses, the
second vertical estimate 4 and its observed diagonal-edge cover is separately
bounded by 8 safe ray breaks plus one ore. The initial legitimately earned
stone pick has 127 remaining uses, so this two-ore route deliberately earns and
uses an iron pick, not an exhausted stone pick or a granted replacement. Actual
mining requires 131 uses of 250, including the three actual adjacent ray
obstructions `[-8,-41,-4]`, `[-8,-41,-5]`, `[-8,-42,-5]`. Every staircase support
survives. All 69 other copper cells and every surviving world block identity
match the exact pre-excursion roster. Physical ascent returns to y=1; measured
837 collision-sweep frames for the route, not a GUI frame-rate claim.

Copper source block state 33224, exact 26.4 loot source SHA-256
`84402c68ff44d2ac53d120428693d70327dad6bc46765bc27ee5688873b3332b`, V2 plain
count range 2..5. Independent MIT BrendanH18/VoxelCraft source primitive pinned
by `tools/ore-rng264/donor_reference.py` (`src/world/loot.rs` SHA-256
`4639544256562d0b1069cf7d6ae95ba253ffe52f8bf274228b5b79159cea8e0b`): running
that exact independent extractor with the bound sequence `[4,4,4,4,4]` instead
of its usual mixed sequence yields first two draws 0,0 and the exact snapshots
below. The actual live host controller (not these constants or a second RNG)
produces 2 + 2 raw copper. Deterministic cover/crafting leave the initial RNG
unchanged, each successful copper block advances once, snapshots are read from
real serialized saves, and both resolved draws match the independent witness.

| Stage | RNG lo | RNG hi |
|---|---|---|
| Fresh / earned tools / deterministic cover | `5d9fa095462ac77a` | `23bd3d16f45d2f73` |
| First natural copper | `40a06841f27d645c` | `3b277e8097e229d8` |
| Second natural copper / smelting / both reopens | `6b132468059ca97e` | `1659f4d847b8716c` |

Actual old iron-furnace residual burn is allowed to cool first. The route has
three earned oak planks with 300 burn ticks each transferred by real furnace
cursor operations (one-by-one fuel placement), not a prepared coal/charcoal
stock. The pinned 26.4 recipe `minecraft:copper_ingot_from_smelting_raw_copper`
is 1→1, 200 ticks, 0.7 XP. Actual controller produces nothing during the
first 199 ticks, one ingot on tick 200, and all four by tick 800 from four raw
copper and three planks. Output is actually collected; XP 2..3 from the four
smelts, no ore XP asserted beyond admitted subset. Both subsequent opens and
F5-equivalent saves preserve exact bytes, all inventory, 101 residual burn
and the whole excavated geometry/RNG snapshot.

Separate old-world test creates real v15 by its retained prior constructor,
physically mines an original log, saves/reopens the v15 copy in the v16 reader
and checks no new ore, no RNG field, no regenerated log, entire world roster,
and two byte-identical saves. This is read-through of an isolated v15 world,
not a migration/new-seed claim or a native Windows GUI test.
