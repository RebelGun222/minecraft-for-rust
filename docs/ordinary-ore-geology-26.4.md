# Temporary Atomic ore geology, save v15 (grouped Preview #16 candidate)

Not Java generation, not all VoxelCraft U6, not an Anvil import. New worlds only.
The old v14 generator, exact pure-host U5 oracle and byte writer remain readable
and unchanged. In v15 a full dry geology pass is applied to the predeclared
source chunk (0,2,0), then the adjacent complete (0,1,0) and canonical quarter
x,z0…15 of (0,0,0). Source coordinates translated x/z−16 and y−96. No seed
search, resampling, resource-conditioned crop or inventory grant. Upper starter
surface and existing old [4,−1,3] stone preserved; four actual coal cells are the
only upper stone-host U6 additions. The lower quarter footprint and absolute
bounds are deliberate before inspecting contents.

- Absolute Atomic bounds y≥−64 throughout x/z−16…15; deeper y−96…−65 only
  x/z−16…−1. Outside those bounds, placement and save admission reject.
  Void y<−100; old v14 remains y≥−32 with void−36, older modes unchanged.
- Complete first U5 granitoid/tuff pass: original deepslate threshold uses
  pinned fastnoise-lite1.1.1 (MIT notice shipped) and exact donor noise
  seed+9, OpenSimplex2 FBm frequency .010, octaves2, midpoint10 jitter5.
  Atomic base host is intentionally pure stone, not donor deepslate terrain.
- Complete original approved standard U6 coal/iron/gold/diamond ore passes;
  emerald is admitted but source mountain gate y>96 and radius1 cannot write
  any target y≤95. All pass parameters and stamp/jitter/hash algorithms
  from jtbirdsell/voxelcraft MIT pin 4ac206015d13bf7475ecbd3648a648ca767d7bae.
  Explicit Atomic host restriction: apply ore writes only to the initial
  U5 stone classification, preserving every U5 granitoid/tuff. For seed42
  original selected pass already has zero overlap. Seed43 upper original
  would overwrite 9 andesite; our source-verified host policy preserves them.
- No skipped cells converted to air or stone. Unsupported copper, redstone,
  lapis, high-altitude iron and both raw-block vein passes are not admitted
  as operations. For fixed seed42 source region, independent execution of
  each omitted U6 operation on the U5 host found 71 potential copper cells
  in middle, zero elsewhere; redstone/lapis/high iron/copper vein/iron vein
  zero in selected three volumes. Complete unfiltered source U6 middle
  also produces exactly those 71 copper. Seed43 control middle copper28.
  Independent original excluded U5 dirt/gravel pocket operation on seed42
  gives upper 279 dirt +252 gravel, middle 1103 gravel, lower262 gravel;
  clay pass zero throughout. Neither pocket operation is admitted.
  Other donor stages (cave/fluid/geode, plants,
  climate terrain, entities, structures) not run/admitted; not claimed empty.
- Existing legacy CoalOre/IronOre plus eight survival-only canonical shared
  ore entries map through the separately verified ordinary ore controller;
  Creative registry and its 99 palette choices do not expand. New ore entries
  require full static shape/registry/item/harvest/common plain loot admission;
  the visual module supplies exact licensed donor painter surfaces, not
  original Java graphics. Unsupported IDs or a missing declared admission
  cause creation refusal rather than partial world output.

## Independent exact source vector

`python -B tools/worldgen-probe264/u6_reference.py --source <local pinned Git source>`
or `--source-files <four exact raw source files>`. Existing source hash and
license verification is reused. Original U5 invocation and original complete
U6 calls executed, with non-stone source variant cells blocked in a temporary
reference host and restored before reading the result; no source code
rewriting of original stamp math. A separate complete U6 and each excluded
pass report potential unsupported cells. The script compares the full result
to u6_expected.json. Raw normalized ordinal bytes: 0 stone,1 granite,2
diorite,3 andesite,4 tuff,5 coal,6 iron,7 gold,8 diamond,9 emerald,10 deep coal,
11 deep iron,12 deep gold,13 deep diamond,14 deep emerald;
x + width*y + width*32*z.

| Seed42 layer | Stone | Granite | Diorite | Andesite | Tuff | Coal | Iron | Gold | SHA256 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| upper 32³ | 30889 | 828 | 667 | 380 | 0 | 4 | 0 | 0 | 944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983 |
| middle 32³ | 31250 | 137 | 516 | 831 | 0 | 0 | 30 | 4 | 7c5fd87ab07934ecfaa756f40097030635fbc6be2d17127e0bd3e720f11c4252 |
| lower 16×16×32 | 7547 | 0 | 0 | 417 | 197 | 0 | 31 | 0 | 5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f |

Total 73,728 subsurface cells, plus 1,034 existing surface/wood/iron cells
(74,762 world total). Deep variants, diamond, emerald are admitted in the
ordinary controller but absent in this fixed source sample; no fresh
acquisition claim for them. Ordinary coal cells: [-5,-2,11], [-4,-3,11],
[-5,-3,11], [-5,-4,11]. Gold: [11,-60,5],[10,-61,5],[11,-61,5],[11,-62,5].
Existing surface iron5 plus new subsurface iron61. Tuff existing admitted
rock and its derivatives have actual natural source; an unassisted player route to deep tuff has
not been verified; validated controller and content are not a completed player run.

## Save v15

Outer 15, inner world 12, exact survival_format
`atomic-survival-geology-v15-u5-u6-seed42`; runtime-only world.ore_geology flag.
Compact representation only in v15: a recorded occupied negative-Y coordinate
without explicit companion is canonical Stone; all non-Stone materials,
including negative-Y Grass, and shared cubes remain explicit. No unrecorded
coordinate is treated as solid. Explicit negative Stone companion is rejected
as noncanonical. v14 and older retain old implicit Grass and exact byte writer.
No version migration from v14 (new-world capability only); incompatible
existing path overwrite refuses before writes, historical clients reject v15.

Actual initial v15 save 1,007,230 bytes, conservative world charge 1,202,395
bytes, below old 2MiB World reference and existing 4MiB Survival full limit.
The v15 only conservative coordinate/companion budget is checked before
placement and on load, at 2.5MiB world charge; 1.5MiB reserved for bounded
ordinary inventory, loose drops and thermal state. Final writer also explicitly
checks serialized total against 4MiB before atomic replacement. No increase
to global save limits. Initial generation and two reopens with removed cells
not regenerated, full materialized upper/middle/lower hashes, old v14 writer
SHA a3cecd472b08728398877b250d874a68a02c28e64c130deba373ab56d0f90b8d,
cross-format and forged header/marker/bounds refusal verified on Linux.
Native GUI and full fresh ore/crafting controls are integration-owner tests.

## Additional bound and CPU checks

Near-cap stress fixture filled the v15 coordinate/companion charge to 2,621,389
bytes (cap 2,621,440); next real placement refused with its stock intact.
Then the fixture contained the maximum 8,192 loose drops, 64 furnace
companions each with all 73 valid distinct smelting recipe tallies at max u32,
and all 36 inventory slots. Actual normalized saved size 2,960,559 bytes,
two reader/writer round trips. Conservative encoded non-world upper bound
1,546,752 bytes (all ASCII keys <=48 for items, <=57 for thermal recipes,
128 per drop, 640+73*96 per station, 36*128 inventory +4096 fixed keys).
Together with world charge cap it is below 4MiB. The fixture is a deliberate
stress state, not a gameplay item grant.

Optimized native Linux CPU-only actual mesh face visibility traversal of
74,762 cells: 12,444 visible spans in 24.43 ms; after one interior ore
removal, 74,761 cells/12,450 spans in 24.12 ms. This measures the production
occlusion scan used during rebuild, not GPU drawing, frame rate or user PC.
