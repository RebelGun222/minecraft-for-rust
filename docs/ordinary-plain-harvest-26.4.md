# Common ordinary dry harvest plan for legacy blocks
Isolated fix after the exact №17 (baccb5a6) comparison. Old published
candidate unchanged. No new block material, hand-authored mining times,
new save format, or assertion of native Java parity.

The old Wood/Planks/CraftingTable branch used catalog hand/pick timers and
only charged legacy pick durability for requires-pick blocks. An actual
wooden axe broke an oak log in 60 ticks instead of the checked reference
30, and both wooden axe and wrong wooden pick lost no durability. The
prepared v10/native corridor's old workbench fixture also encoded no pick
wear. The correction reuses the already admitted ordinary loot route as
the single harvest admission predicate; applies the same pinned 26.4
`harvest264::dry_plan` to **all five existing ordinary legacy full cubes**
(oak_log, oak_planks, crafting_table, stone, cobblestone), dry slab, and
existing v15 surface. Ore and typed thermal paths still have their own
admission/format guards and shared-cube path is untouched.

The existing importer enumerates all 38 Tool components from the pinned
Minestom 26.4 source: 28 exact supported tools (7 tiers × 4 families), 10
explicitly excluded defaults. A new compile-time provenance check verifies
the remaining 1,648 item defaults have no mining attributes (only armor,
armor toughness, waypoint transmit range, attack damage/speed, knockback
resistance), and the registry has 1,686 identities including air. A known
plain non-tool may use dry bare-hand progress without wear. Unsupported
Tool defaults, invalid stacks, expired tools, invalid slots and airborne
contexts fail before edits; no invented fallback based on name suffix or
durability alone. The generated harvest asset remains byte-identical.
Special item callbacks, effects, enchantments and underwater/airborne
Java-speed simulation remain unclaimed.

## Concrete before/after
- Oak log + wooden axe: **60t/+0→30t/+1**, log×1 unchanged.
- Oak log + iron axe: 10t/+1; wooden/iron pick (wrong speed family):
  60t/+1, valid log×1. Bare hand remains60t/+0.
- Workbench + wooden pick:75t/+1, not effective family but valid drop,
  no collateral floor break; subsequent dry double slab action consumes
  its own additional +1 at30t, item count2 unchanged.
- Stone/cobblestone require eligible tier for their ordinary item;
  wrong tool still wears exactly one if the validated Tool plan charges
  durability, bare hand wears none and receives no loot. Correctly timed
  break creates exactly one item or the state-driven slab result. Old
  v14 surface no-drop and Mine/other practice boundaries preserved.

Actual production regression: **160** prepared placement/break/pickup
transactions (five block types × 28 audited tools, bare, and three known
non-tools). Each checks tick−1 unchanged, final tick exact, correct or
wrong-tool item balance, durability, delayed pickup and no duplicate.
Separate wooden/iron axe/pick on the actual oak path checks exact
30/10/60/60 ticks and +1 wear, two byte-identical reopens. Invalid slots,
already-broken tool, excluded sword, air and legacy/practice route guards
are checked. Existing fresh surface tests preserved (3/3).
Exact source-fact importer reproducibility: 3/3 with pinned archive and
independent reference inputs; expected asset unchanged.

Native future CI: independent disposable fixture group adds real named
wooden axe on a distant oak log, short 800ms press preserves state/drop/wear,
one actual event-stopped mouse break tied to authoritative committed
`ticks=30 wear=1` marker, actual loose one-stack x1, first reopen loose,
real W pickup, second reopen byte-identical, fixture cleanup exact.
Existing workbench/slab/furnace native checks verify +1 at each completed
break (not the old erroneous zero). Marker emits only after a real
successful transaction with explicit ATOMIC_GUI_PROBE opt-in; virtual
frame scheduling is not mistaken for Java timing. PowerShell syntax and
synthetic recovery controls pass; native execution must still be done in
Windows CI. No public release was made by this work.
