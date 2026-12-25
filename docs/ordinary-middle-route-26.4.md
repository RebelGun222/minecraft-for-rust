# Physically reaching the real generated middle-layer dry ore
Test-only reusable staircase planner, checked on the actual default v15
Atomic seed 42 generated world. Not a Java seed parity or native GUI test.

Each independent run begins with an empty fresh Survival world. The common
physical controller mines original starter wood and stone, crafts wooden
and stone picks and a furnace, extracts natural coal from the source
upper pocket, smelts three earned raw iron, and crafts an actual iron pick
through the regular inventory/workbench. Then the test searches actual
middle-layer source cells for an admitted ore and derives the route from the
reachable surface. It rejects unsupported or ore-bearing excavation cover,
avoids immediate reversal and preflights every preserved floor support
and full tool-wear budget. Actual ray, ordinary mining progress ticks,
loot/pickup delay and player collision sweeps are verified at every action.
No direct world edit, item injection, teleport, flight, or artificially
placed target. The same carved stair is physically jumped back to surface.

Pinned donor probe: jtbirdsell/voxelcraft MIT 4ac206015d13bf7475ecbd3648a648ca767d7bae,
tools/worldgen-probe264/u6_expected.json (source middle y32..63 translated
to Atomic y−64..−33).

| Target | Actual source cell | Descending steps | Actual feet min→return | Blocks mined / iron pick wear | Actual route frames (all) | Drop |
|---|---|---:|---|---|---|---|
| gold_ore | [11,-60,5] | 59 | −58→1 | 178 / 178 of 250 | 1068 (1329) | 1 raw_gold |
| iron_ore | [10,-59,10] | 58 | −57→1 | 175 / 175 of 250 | 1050 (1296) | 1 raw_iron |

Exact checked dry ordinary loot receipts: gold state 132, source SHA256
6fb5ce0e3698e45d4f66bd77bd798213211232d29a0770031c2128bad9a2154f; iron
state 134, source SHA256
5454d5a53f6ec0c1e21328454028c3ad55c5296008b1135f3e9054997c6c933c.
Each route yields the single exact corresponding item and leaves
furnace-awarded experience unchanged (ore XP remains outside admitted
scope). Both reopen and save twice with byte-identical snapshots, verifying
all excavated cells remain mined, all stair supports persist, and inventory
and tool wear survive. Local combined focused tests: 2 passed, 0 failed,
3.42s (headless CPU; not playable FPS). No claim of fluid, mobs,
illumination, or long-run underground survival parity.
