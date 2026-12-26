# Seeded ordinary Survival food (26.4 data)
Only worlds with active vitals support this package. Existing v17 with no vitals,
v1–16, Creative and training untouched. No newer save structure: pending use, like
pending mining, is transient; the completed food/bowl/inventory and donor hunger
state already use saved v17 fields. A pending use is cancelled when leaving.

## Sources
- MCMeta 26.4-summary revision 88c34457d51e355d4539d2aec79e4ba508cda173,
  [item_components/data.json](https://github.com/misode/mcmeta/blob/88c34457d51e355d4539d2aec79e4ba508cda173/item_components/data.json),
  blob 5e2e0f50a633e457b5ccdf9cfdcaa7c2d7f2ffc8, raw SHA256
  71396de279ed78699bbbcc41483ae9aadefc3e0cad607666ce96fdd7dafc74e3.
  Reproducible factual projection: tools/food264/project.py validates input/source,
  versioned registry stack counts and remainder IDs. It admits 30 foods without
  effects and with plain eating, including three singleton bowl-returning stews;
  golden apples, suspicious stew, effect-bearing foods/drinks are excluded.
  Only mushroom stew is demonstrated as naturally obtainable by this package.
- Default duration 1.6 seconds when absent, 0.8 for dried kelp; documented
  in [official Java 1.21.2 component spec](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-2)
  and exact MIT Horizon item_use_catalog.rs blob 943099692feff6e9e0947a9c5f7ec6eb72329de8,
  same final 26.4 blob. Duration = (seconds*20) as i32.
- Exact MIT item_use_lifecycle.rs shared by pre-relicense and final 26.4. Actual
  countdown/complete invokes donor FoodData.eat_properties. No Mojang JAR/assets.
- Mushroom harvested by an empty hand or plain non-tool item: native ID maps
  to existing exact registry state, pre-existing validated instantaneous harvest
  category, and existing 26.4 deterministic loot engine. Red table SHA
  c8cdace9f2f3eda8d735ce35cf4c51d8a300bd3476d4bf14bd43ec84b0c075da;
  brown table SHA 313f592aced72f880807f971e5bbd178a135ea0ac6d691ca3e45f39fa5f8e158.
  No alternate/hardcoded yield. Placeable/replantable mushrooms, other native
  plants/leaves and unsupported tools remain unimplemented.

## Input
Collect natural mushrooms (no random chance) and normal logs. Use E to craft
planks and a crafting table. Place it, right-click it to open the 3×3 grid,
craft four bowls from 3 planks. In the 2×2 inventory grid craft mushroom stew
from a bowl + any 2 mushrooms (exact existing recipe tag). Select it in the
hotbar (the current UI uses generic text initials for unknown item textures).
Only if hungry, hold Use / RMB for 32 ticks (~1.6 seconds). The HUD notice
shows progress; release, switch slot, attack, open a menu, or pause cancels.
Food +6 capped at20, saturation +7.2000003 capped at resulting food, replaces
the singleton stew with one bowl in its existing slot even if inventory full.
No immediate health increase: actual natural regeneration consumes saturation
on later ticks. Each press activates one eat, no automatic held repeat,
sounds/particles, special food slowdown, or eating pose are implemented.
The expected normal interaction order gives opened crafting/furnace stations
and gates priority over starting food use. GUI probe logs start, cancellation
and completion plus existing actual vitals transitions.
