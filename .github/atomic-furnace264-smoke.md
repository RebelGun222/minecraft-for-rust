# Ordinary furnace 26.4 integration — native smoke procedure

Run on a disposable Atomic profile / copy, not a real user's saves. Use ordinary Play → Solo/Survival, not Ore Practice. This is a **native visual test procedure**, not a record of already executed Windows clicks. The headless tests exercise the production controller and save reader/writer.

## Complete legal route (new world)

1. Start ordinary Survival; F5 before mining. Hash this `survival.json` (outer version 1) and record hashes for unrelated practice/Creative files.
2. Mine three logs in the existing spawn path and one additional log to the east at [4,1,1]. Pick up all four. Keep one log as the later smelting input.
3. E opens 2×2; place one log per crafting transaction and take 4 planks; repeat for three logs (12 planks total). Craft the workbench with 4 planks, then 4 sticks using 2 planks vertically. Close, choose and place the table. RMB opens its ordinary 3×3 grid. Craft a wooden pickaxe with three planks in the top row, two sticks in the middle column. This leaves 3 planks, 2 sticks and one log.
4. Mine 8 actual floor Stone cells with the pickaxe: [-1,0,2], [0,0,2], [1,0,2], [3,0,2], [3,0,3], [3,0,4], [4,0,2], [4,0,3]. Approach and pick up each cobblestone. The new starter supplies these; pre-existing worlds are never retrofitted.
5. RMB the workbench: put one cobblestone into each of the 8 outer cells, leave the center empty, then click the Furnace output. Close the grid, select the resulting Furnace in the hotbar and RMB place it against an unoccupied cell above solid ground (not against the workbench, which opens its inventory). Save. Confirm version 9, one thermal companion for the placed Furnace, furnace item removed from player inventory, and exact original SHA-256 in `survival.pre-thermal-v9.json`.
6. RMB the placed furnace (not E). The top-left slot is Input, bottom-left Fuel, right Output. There are exactly 27 inventory and 9 hotbar slots below. At a known 1280×720 client rectangle, normalized panel coordinates below map using `k=min((w-14)/320,(h-14)/232)` clamped to 0.01..2, panel origin ((w-320*k)/2,(h-232*k)/2). The same helper `Normal-InventoryClick` in live.ps1 uses that formula.

| Slot | Normalized center |
|---|---|
| Input | (105,41) |
| Fuel | (105,93) |
| Output | (215,67) |
| Bag i (0..26) | (41+29*(i%9),130+26*floor(i/9)) |
| Hotbar i (0..8) | (41+29*i,216) |

7. Click the real player's log stack, then Input (LMB). Select planks, RMB Fuel to deposit exactly one plank, return remaining cursor to its source. Verify nonexistent / unsuitable input (e.g. stick) cannot go into Input; Output rejects depositing. Close with E/Esc. Wait roughly 10 seconds of active game or save partway and restart. One plank burns 300 game ticks, log→charcoal uses 200 ticks. Only normal elapsed game ticks advance state, not wall-clock time when game is off.
8. RMB furnace again and click the produced charcoal, put in an actual empty inventory slot, close, F5. Count exactly one charcoal; ensure Input/Fuel/Output have no duplicate. The displayed XP total increases by 0 or 1 for the one 0.15-XP charcoal recipe; deterministic headless test injects roll 0.0 and requires 1. No levels, orbs, enchantments or native lit/facing block states are claimed.
9. Save/return, restart, open furnace again; verify no extra charcoal or XP. Repeat a second restart. Outer version remains 9, thermal inner version "26.4"; unrelated save file hashes and old backup hash remain unchanged. Copy rollback file into a separate disposable profile as `survival.json` and open it: legacy state, no furnace, no charcoal, no XP. Do not copy rollback over live saves.

## Additional checks

- Full-inventory/no-loss output test and malformed/foreign schema rejection: `cd atomic-client; cargo test --lib ordinary_furnace` executes the same production slot editor and survival persistence classes, including no loss with full hotbar and bag. `cargo test --lib hit_regions_do_not_overlap` covers 320×210, 550×420, 1280×720 and 1920×1080.
- Old practice furnace is still the separate E-key practice panel. Do not change those controls or the checks in .github/live.ps1.
- Exact 26.4 furnace recipe processing is provided by thermal264. Availability of every ingredient, the blast furnace/smoker and all ordinary material placements, modern Java world generation, visual texture parity and XP levels are **not** claimed by this integration.
