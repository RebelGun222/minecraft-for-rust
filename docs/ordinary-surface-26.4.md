# Ordinary dry surface: grass block and dirt
This admission uses existing Atomic surface geometry and own built-in grass-top,
grass-side, dirt PNGs. Dirt inventory and drop icons now use the same material
instead of showing a generic named-item placeholder. No new texture or donor
game asset is included.

* Java 26.4 IDs: `minecraft:grass_block[snowy=false]` state 9;
  `minecraft:dirt` state 10. Only existing Atomic dry states are represented.
* Existing pinned harvest facts: 0.6/0.5 hardness, neither needs correct tool
  for drops. The existing dry tool plan covers the checked tool families; bare
  hand and explicitly admitted normal plain materials use speed 1. Unknown,
  enchanted, airborne, and unsupported tool contexts are outside this scope.
  The actual legacy mining transaction consumes exactly one wear on an
  admitted durable tool, no wear on plain items.
* Whole deterministic imported loot programs: the grass alternative resolves
  to dirt for a known plain non-Silk tool. Dirt resolves to itself. Absolute
  source SHA-256 values preserved in loot-programs-26.4.json:
  grass `7d490f8a2f9699fd0c33b2e8e28bc697d82dc5999ad6c321cc8da74e3fea463a`,
  dirt `1ed9d21723d4992ad750c88b64439cb2b358a884e7ada50398572e9c28ef52f7`.
* Normal production controller tests start from a newly opened ordinary world,
  verify progress on consecutive ticks, one drop, delayed pickup, valid
  adjacent placement consuming the stack, rejected nonadjacent placement,
  second break, exact material ID in persistence, and two byte-identical
  reopen-save roundtrips. A separate prepared-tool test confirms actual shovel
  wear and rejected sword/unsupported contexts. Existing non-geology surface
  mining and practice placements do not change.
* This is not a Java replay or complete surface simulation; snowy variants,
  Silk Touch, grass spread and all environmental state transitions remain
  unimplemented. Integration v15 must gate the admission by the new
  `world.ore_geology` marker only (the isolated v14 generator test base has
  temporarily supplied its `world.deep_geology` marker).
