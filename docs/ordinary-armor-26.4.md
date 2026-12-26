# Equipped armor, seeded ordinary Survival

Press **E** in a living seeded world with the newer vitals state. Four extra
player-inventory slots (Head, Chest, Legs, Feet) sit to the right of crafting.
Use left/right click to move a single compatible piece, or Shift-click a piece
in the hotbar/backpack to equip it if its slot is empty. Shift-click equipped gear
to return it to the backpack, then hotbar; a full inventory leaves it in place.
The crafting table and furnace do not acquire player equipment slots.

| Set | Head | Chest | Legs | Feet | Set total |
|---|---:|---:|---:|---:|---:|
| Copper | 2 | 4 | 3 | 1 | 10 |
| Iron | 2 | 6 | 5 | 2 | 15 |
| Gold | 2 | 5 | 3 | 1 | 11 |
| Diamond | 3 | 8 | 6 | 3 | 20 |

One point is one half of an armor icon. The existing B3 armor sprites appear over
the hearts only when nonzero. A carried piece, a hotbar selection or an item in
storage is not equipped. An empty fourth armor slot is **not** offhand.
This is not a claim of mob combat mitigation, armor wear on damage, enchantments,
right-click-in-world equipping, or third-person rendering of worn gear. Fall and
drowning are not reduced here. No substitute fabricated pieces are given to the
player. This package does not admit leather, chainmail, netherite or other gear.

**Evidence.** In [go-mclib 26.4 items](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/items/items_gen.go)
the equippable slot and the add_value equipment slot are checked independently
by the generator; stack limit and max wear agree with the existing registry.
The armor tags in the independent Minestom projection must match all 16 item
keys. The normal crafting grid uses the existing 26.4 recipe IR. No JAR, Java
source, Mojang textures or donor inventory UI is bundled. Priority logic is
adapted from [VoxelCraft's MIT inventory](https://github.com/jtbirdsell/voxelcraft/blob/4ac206015d13bf7475ecbd3648a648ca767d7bae/src/gameplay/item.rs);
the donor's outdated absence of copper armor and its combat formula have **not**
been imported. Notice in THIRD-PARTY.txt. Item icons already exist in the original
Atomic Atelier. Absence of gear leaves legacy save bytes untouched. Malformed
slots/counts/wear are rejected before overwriting a save.

Offline reproducibility:

    python3 tools/atomic264_armor.py /path/to/pinned/items_gen.go | diff - atomic-client/assets/armor-26.4.json
    cargo test --manifest-path atomic-client/Cargo.toml --locked --lib armor264::contract -- --test-threads=1
    cargo test --manifest-path atomic-client/Cargo.toml --locked --lib normal_inventory_hit_tests

**Native manual smoke:** craft copper boots at the workbench using four earned
ingots, two in the left column and two in the right, middle empty. Close it,
open E, select the boots and click the Chest slot (must reject without losing
boots), then Feet. Close E; expect exactly one half-filled pip above the hearts.
Save and quit, reopen the same named world, E → Shift-click Feet. The boots
must occur once in the backpack/hotbar; the entire armor row is now hidden.
Coordinates in the 320×232 logical panel before scaling: boots slot center
(293,83); chest slot center (293,46); hotbar centers (41 + 29i,216);
backpack centers (41 + 29(i % 9),130 + 26(i / 9 floor)). Viewport origin +
panel scale are calculated by NormalLayout. No native equivalence or paired
Java observation is implied by the headless tests.

**Earned from nothing:** the ordinary seed-2 headless test starts at (2,1,3),
uses the real look ray each time, mines three oak logs, crafts both pickaxes,
and routes around the actual cave floor. It uses 478 collision movement frames
and 96 successful digs, including the copper at (-15,-5,-15) and (-15,-6,-15).
Four raw copper are smelted with three planks in a placed furnace. At the real
bench four ingots become boots, then equip → save/reopen → return to bag.
The 168 logical actions are checked against the native keyboard/mouse itinerary.
Run the complete test locally:

    cargo test --manifest-path atomic-client/Cargo.toml --locked --lib fresh_seed_2_earned_copper -- --nocapture

The sibling native runner can import .github/atomic-loop-armor.py; its script
requires a fresh ordinary world and the actual window. It fails on an intervening
ray, inventory divergence or ambiguous pixels. The sprite reader can be tested
on composites, but those are **not** native evidence; only successful OS driver
runs and resulting original frames qualify.
