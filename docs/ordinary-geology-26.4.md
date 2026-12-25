# Historical U5-only intermediate — save v14 (not distributed)

Fresh Preview #16 worlds use [combined U5/U6 v15](ordinary-ore-geology-26.4.md). The following describes the retained pre-release v14 reader and source regression case, not the current default.

This is **Atomic seed 42**, not Java 26.4 seed generation, infinite terrain,
donor-world import or donor-game parity. Newly created ordinary worlds preserve
the exact previous surface, iron, logs and single subsurface stone. No starter
inventory is granted. They now have a contiguous 32×32×32 solid dry rock layer
under that surface, x/z −16…15, y −32…−1. Other modes and existing saves remain
unchanged. This is a materialized world, never regenerated on load.

## Licensed source and admission

The exact first U5 stone-variant blob pass of MIT
[jtbirdsell/voxelcraft](https://github.com/jtbirdsell/voxelcraft/blob/4ac206015d13bf7475ecbd3648a648ca767d7bae/src/world/worldgen.rs)
revision `4ac206015d13bf7475ecbd3648a648ca767d7bae`, not BrendanH18/VoxelCraft.
Copyright (c) 2026 Jordan Birdsell, full MIT notice in THIRD-PARTY.txt (also
displayed in the launcher). Source SHA-256:
`d69da518d917acf6ba8042ef4558c891290625ecd6948d21824969cd35c4a148`.
The original source's mix64/hash3, jittered cell_feature, region-cell sweep
(salt 0x57A1E_B10B, size 14, reach 7), stone variant selection, radius
3…6, squashed jittered ellipsoid and first-writer-on-host-stone rules are
adapted to a pure four-value rock enum. Source chunk (0,2,0), x/z0…31,
y64…95 (same complete chunk previously probed in tools/worldgen-probe264).
Translate x/z−16 and y−96, not resample or select arbitrary ore-rich crops.
All candidate centers are above the donor deepslate band (10 ±5 plus 4),
so the tuff branch is unreachable. Host is Atomic's own solid stone.
No donor caves, ores, water, gravel, dirt blobs, geodes, biomes, plants,
structures, entities or assets are run, sampled or replaced by air/stone.
No dependency was added to the shipped runtime. Every cell maps exactly to
legacy stone or an already admitted named ordinary granite/diorite/andesite.

The actual independent original donor first U5 invocation was executed on
Chunk::filled(STONE), with all called source methods unmodified, in a standalone
MIT-source harness. Source-hash check and offline reproducer:
`python -B tools/worldgen-probe264/u5_reference.py --source <explicit local pinned Git checkout>`
or `--source-files <directory containing the four exact raw worldgen.rs,
block.rs, chunk.rs, LICENSE files>`. No network is used by this helper.
The production module matches both independent full raw byte digests:
(order x+32*y+1024*z; 0 stone /1 granite /2 diorite /3 andesite).

| Atomic seed | Stone | Granite | Diorite | Andesite | SHA-256 |
|---|---:|---:|---:|---:|---|
| 42 | 30893 | 828 | 667 | 380 | db445d019b6b20d30aef356da0367cd0928fd56a367ad6001add7e2bd03e8a13 |
| 43 (test only) | 29756 | 502 | 787 | 1723 | 97b80aeea41a40cfc709a3feed279f80e83ce911ead7af9e135247ab7f212ad5 |

The preserved older subsurface stone [4,−1,3] also classifies as stone.
The compiled mask is an algorithm, not a hard-coded placement table. Existing
prepared cube matrix remains 66; physically generated granite/diorite/andesite
and their three 2×2 polished recipes are the next distinct acquisition routes,
not 66 fresh-world obtainable items. Ordinary mining requires an actually
crafted eligible pickaxe; there is no special debug drop or inventory grant.

## Persistence and boundaries

New ordinary saves are outer version 14, inner world version 11,
`survival_format:"atomic-survival-geology-v14-u5-seed42"`. This exact marker
binds the identified generator mode; subsequent modifications are fully
materialized, not replayed against a seed. All prior formats keep their old
coordinate bounds, markers, migration rules and byte snapshots; no migration
of an existing save into geology is allowed. Saving a geology world over a
different valid world, or the reverse, is refused. Unknown/mismatched
outer/inner version, marker, unknown cube, duplicate occupancy or out-of-range
coordinate fails before rewriting. Existing v13 and older clients refuse
v14 rather than interpreting the deeper geometry. No existing game folder
or user profile was read. Synthetic fixtures only.

New block bounds y≥−32, void respawn y<−36; old modes stay y≥−8 and void
y<−12. New spawn prefers surface over an excavated deep column, otherwise
uses existing spawn ordering. The original intact spawn is [0.5,1,5.5].
Normal ray/collision/mesh/placement/save paths are used. Player can dig the
surface, descend and mine dry blocks; falling off the finite platform is
the existing void behavior, not an unimplemented loaded-chunk simulation.
HUD labels the temporary Atomic geology, not Java terrain.

## Local verification and limitations

Exact mask/golden, empty inventory, unchanged old surface/ore, full physical
cell snapshot hash, two reopens with mined-out cells not regenerated, old
save bytes/strict format refusal tested in native Linux Rust. Initial v14
save **1,111,367 bytes** (<2 MiB world reference limit; Survival reader limit
4 MiB unchanged). Debug CPU sampled creation/reopen/save ~0.47/0.21/0.69 s
during parallel regression tests. Production face visibility pass traverses
33,802 occupied cells, emits 6,300 exposed spans; individual removed interior
cell exposes six new spans. ~300 ms unoptimized traversal on executor,
not frame time or native GPU measurement. Existing section storage and mesh
rebuild-on-edit mechanism retained. Native Windows GUI/driver cost is a
separate test by the integration owner.
