# Thermal transaction adaptation
The transaction ordering, burn/consume-fuel, wet sponge, ratio rescaling and
per-recipe extraction XP algorithms in atomic-client/src/thermal264.rs adapt
MIT-licensed VoxelCraft source (Brendan Hallas), commit
af4618ba05e64ba59d168053767733027af32488:
https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/furnace.rs#L415-L625
The MIT license is reproduced alongside this note. No source renderer,
materials, recipes or original assets are embedded. This adapter instead
resolves every cooking plan against Atomic's existing 26.4 RuleSet and
registry. A generated 347-row fuel fact table evaluates only pinned cooking
context providers in mcmeta 7161196877ca83314bf2ebf209f4def73fe0456f,
and item cooking_fuel components in pinned Minestom data 26.4-rv1.
The compiler checks SHA and source commit and loads only cooking contexts.

Scope: plain stable item keys, stack count and wear; no arbitrary
per-stack custom-component support, data packs, hopper routing, screen,
block drops, or XP orb entities. Host must validate deserialized saves (or
use Thermal::restore), pass each 20 Hz world tick, preserve overflow drops,
and award returned XP by recipe on actual player extraction. Automation
extraction does not clear XP. Only meaningful station-input stacks can be
inserted through this API (manual Java slot permits unrelated inputs).
Fuel and input remainder semantics are different: one input is consumed,
and wet sponge may fill the empty bucket slot; all admitted input items
have no registry crafting remainder, and output is plain. The cooking data
has no recipe-specific remainder field. Do not silently use this to
simulate arbitrary recipes with custom remainders. There is no Java
26.4 executable comparison here, only exact pinned data + donor
transaction behavior and tests.
