# Atomic: missing 53 loot rows, Java 26.4

**Result: 0/53 newly two-source-verified.** There are 1,473 source loot IDs,
1,420 previously matched between the pinned 26.4 sources; the remaining
53 belong to 12 separate context groups. Never count them as independently
verified mechanics, and do not infer a body from a similarly named table.

This is a derivative audit: the TSV/JSON include categorical metadata, numeric
counts, IDs, table-reference IDs and hashes only, not the original loot JSON.
No game JAR, protected assets, recordings, or raw table sets were fetched.

## Exact inputs

- [mcmeta data commit 7161196877ca83314bf2ebf209f4def73fe0456f](https://github.com/misode/mcmeta/tree/7161196877ca83314bf2ebf209f4def73fe0456f/data/minecraft/loot_table), commit message “Update data for 26.4”, 2026-12-08. Audit reads only the 53 pinned Git blobs; verifies Git object hashes and exact group counts. Each row has raw SHA-256 + sorted compact canonical JSON SHA-256 (same algorithm as existing Atomic loot index).
- [Minestom 26.4-rv1 data artifact](https://repo.maven.apache.org/maven2/net/minestom/data/26.4-rv1/data-26.4-rv1.jar), already obtained, SHA-256 e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb. Constants: 26.4 / protocol 778 / DataVersion 5136 / packs 104.0 and 129.0. All 79 JSON members scanned for exact canonical ID strings and loot-shaped dicts; no Java bytecode decompiled or executed. The prior 1,420 archive table hashes and full keys independently rechecked against the existing Atomic twin index. Of the 1,420 table objects, 1,376 have an explicit pools array; the other 44 omit it. No loot-shaped dict with an explicit pools array was found outside the four original archive loot members. All 53 missing source rows contain pools; this structural scan therefore addresses that representation.
- [go-mclib generator at exact 26.4 commit 3705082273ae2c6c46db30e988ea5bdc12ff88f4](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/generate/gen_loot_tables.go#L6-L21), [version](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/version_gen.go), [MIT](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/LICENSE.md). Source confirms it emits mappings from block/entity registry names to loot IDs, NOT table bodies. The independently pinned tree has only three filenames containing loot (two generated ID-mapping files and their generator). Not a second source for these 53 bodies.
- Previously audited [VoxelCraft af4618ba05e64ba59d168053767733027af32488](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/loot_data/builtin.rs) documents 26.3 built-ins plus 26.4 block additions, not an exact 26.4 complete body reference. Pumpkin pinned 87cc42ad5031651bcb2775b4c181e25f38b39b27 was 26.4.1, not 26.4. Trove and VRI audits established interpreter logic but not an independently version-matched 53-table body dataset. No further source fetched without given evidence. Absence of a second source here is not a claim that no other source exists anywhere.

## Groups

| Group | Tables | Context | Pools | Archive suffix collisions |
|---|---:|---|---:|---:|
| archaeology | 6 | archaeology | 6 | 1 |
| barrels | 1 | chest | 2 | 0 |
| brush | 1 | entity_interact | 1 | 1 |
| carve | 1 | block_interact | 1 | 1 |
| charged_creeper | 6 | entity | 6 | 5 |
| dispensers | 3 | chest | 3 | 1 |
| equipment | 3 | equipment | 5 | 0 |
| harvest | 3 | block_interact | 4 | 2 |
| pots | 1 | chest | 1 | 1 |
| shearing | 22 | shearing | 22 | 20 |
| spawners | 5 | chest | 6 | 0 |
| till | 1 | block_interact | 1 | 1 |
| **Total** | **53** | | **58** | **33** |

The 33 suffix collisions are false aliases: full IDs absent, every full canonical body hash differs, and every body hash still differs when excluding only random_sequence as a diagnostic. In particular:
- archaeology/desert_pyramid versus chests/desert_pyramid: different context; 1 vs 3 pools.
- charged_creeper/creeper versus entities/creeper: same broad context but 1 vs 2 pools.
- dispensers/trial_chambers/corridor versus chests/trial_chambers/corridor: same broad context, first pool 1 vs 10 entries.
- shearing/sheep/white versus entities/sheep/white: shearing vs entity; first rolls provider dictionary vs integer.
- till/rooted_dirt versus blocks/rooted_dirt: block_interact vs block; first pool has different field vocabulary.

The one full-ID mention in other archive JSON is minecraft:till/rooted_dirt,
at net/minestom/data/block_transformer.json, minecraft:hoe element 1,
property loot. The transformer describes rooted dirt changing to dirt, a
clicked-face drop strategy and one item durability cost. This is independent
evidence of an action-to-table *reference*, not of the referenced body; the
body remains unverified. No other full missing ID string was found.

## Practical priority (not gameplay readiness)

Shearing is 22/53 (41.51%) and supplies a distinct interaction context, not
an entity death alias. Harvest includes beehive, cave vine and sweet berry
bush. Brush, pumpkin carving and rooted-dirt tilling similarly require real
tool interaction/state/consumption semantics rather than ordinary mining.
Trial chamber equipment, dispenser, pot and spawner groups (12 rows total)
matter for encounter/reward progression; they are not generic chest aliases.
Archaeology and charged-creeper rewards need independently confirmed contexts.
None is currently newly admitted for execution merely by cataloging.

## Reproduce locally (no writes in the game checkout)

```sh
python3 -B audit_gap53.py /path/to/atomic-minestom-data.jar /path/to/pinned-mcmeta /path/to/atomic/atomic-client/assets/loot-index-26.4.json . --check
```

Without --check the command writes only summary.json and loot-gap53.tsv
to the explicit output directory. With --check it compares exact bytes.
The scan is exact for JSON table-shaped bodies and canonical ID strings in
these inputs; it does not claim to decode an arbitrarily different schema
or a compressed undocumented payload, and does not infer aliases from
same suffix or table references.
