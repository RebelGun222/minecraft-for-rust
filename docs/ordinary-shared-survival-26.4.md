# Ordinary dry shared full-cube family, 26.4, candidate #15

The independent 99-row matrix `ordinary-shared-admission-26.4.tsv` enumerates
every existing Creative cube, explicit state/block/item IDs, full source
loot hash, flammable flag, sound category, note-block instrument label
(metadata only), tool/shears tags, surface evidence and decision. The
runtime admission is generated from this same bounded data, then validates
actual shared model/surface/static shapes, independent harvest/loot and
catalog item mapping. No manual per-ID placement/mining rules.

| Family | Ordinary placement/mining from an already obtained item |
|---|---:|
| Planks (excluding legacy oak identity) | 12 |
| Wool | 16 |
| Stone bricks (3 old + mossy) | 4 |
| Masonry: granite/diorite/andesite/deepslate/nether brick/blackstone/tuff/sulfur/cinnabar/calcite/brick/end stone | 34 |
| Concrete and terracotta | 0 of 33; only generic gray fallback |
| Total | 66 of 99 (3 prior +63 new) |

All 66 have actual existing, distinct original geometric swatches and an
existing common full cube render model. The same renderer retains explicit
own/authorized user local art precedence and original Creative behavior.
No textures were added, copied or reconstructed. The older 33 have valid
identity/shape/loot/harvest facts but only a generic bundled gray fallback;
not admitted to ordinary gameplay until individually authorized distinct
art exists. No external packs fetched or embedded.

All admitted IDs have one exact registry state, item=self, stack64/no
wear/remainder, full static selection/collision/occlusion and empty
interaction, no position offset, and exact 26.4 plain self-one loot. The
physical outline/collision are two-source static samples. Harvest uses
existing exact dry plan and externally supplied eligibility. All 28
admitted tier tools are supported by the same plan; planks have verified
axe family, wool is harvested with bare hand or admitted plain tools;
shears/swords/unverified tools fail before progress/drop (not guessed).
Wool has explicit shears-major-speed tag but the current exact tool
comparator excludes shears. No special axe interactions are assumed.

Minestom explicit flammable Boolean exists for all 99: 26 admitted
flammable (10 ordinary planks +16 wool), 40 not flammable (including
crimson/warped planks). This is a dry ordinary context only; no fire,
burning, special note-block or sound parity claimed. Note instrument
mapping is explicit source-derived metadata only: no notes, melodies or
audio generated, no note-block implementation added. Existing minable
and sound categories are not silently equated to other features.

**Acquisition is separate.** 63 new block IDs can be placed, broken,
picked up, saved and reopened from an item legitimately obtained in
ordinary gameplay. Test stocks are explicitly prepared fixture inventory,
never granted at starter or through a new worldgen/recipe shortcut.
Fresh-world acquisition is not certified for these 63; the prior three
stone brick routes remain unchanged. Other development owns the existing
ordinary minecraft:stone source route and fresh-world graph.

## Save compatibility

Previous ordinary v12 outer envelope/inner world9
`survival_format=atomic-survival-shared-v12` still admits exactly the
previous three placed shared identities. v12 inventory already supported
named 26.4 items; we do **not** invalidate old legal inventories because
one previously unplaceable named item is now usable. On first actual
placement of any additional ordinary world cube: outer **v13**, inner
world **10**, marker `atomic-survival-shared-v13`. The ID is
`atomic:<cube>` in world.shared_cubes; ordinary inventory retains the
existing Java Named item ID, e.g. minecraft:birch_planks.
Never substitute minecraft:stone or legacy oak. Exact prior bytes are
backed up once to survival.pre-shared-v13.json, or next numbered filename
when prior backup differs (no overwrite). Existing v12 keeps v12 until
that first placement; v13 stays v13 even after removal of all new cubes.
Old v12 with new **world** ID, forged incompatible marker/header, unknown
or unadmitted IDs, duplicate occupancy or corrupted JSON are refused
before save overwrite. A coherent empty v13 is legitimate after removal.

## Reproduce

All generation inputs are pinned local assets/archive plus exact MIT
Go-mclib note instrument metadata, revision 3705082273ae2c6c46db30e988ea5bdc12ff88f4,
[blocks/block_instruments_gen.go](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/blocks/block_instruments_gen.go),
git blob cf8911453cb00f40b4b558fa42eee2615861ae18. Only instrument labels,
not audio or music, read. Exact generator:

    python3 -B tools/atomic264_ordinary_shared.py atomic-client/assets /path/to/authorized-local-minestom-data.jar /path/to/pinned/block_instruments_gen.go /tmp/ordinary-shared.json /tmp/ordinary-shared.tsv
    cmp /tmp/ordinary-shared.json atomic-client/assets/ordinary-shared-26.4.json
    cmp /tmp/ordinary-shared.tsv docs/ordinary-shared-admission-26.4.tsv
    python3 -B -m unittest discover -s tools -p test_atomic264_ordinary_shared.py
    cargo test --locked --offline --manifest-path atomic-client/Cargo.toml --lib survival_shared_family_tests

Generated admission SHA256:
ff7081aac97406e8b6bed7b5d7129623014b62f3e169735a3b8b8c83bb967cd1.

Tests: actual place/select ray/full collision/mine/drop/pickup/save/reopen
all 66 (prepared stock), all 99 admitted/denied, 1848 exact tier tool
plans, explicit shears/sword/unknown and airborne rejection, drop capacity,
invalid stock, old v12 preservation, new v13 exact numbered rollback,
malformed/forged/denied IDs and two restarts. Additional test
exact_native_v12_fixture_emits_v13_from_real_placement uses the exact native
synthetic v12 fixture (birch×2, axe wear5, stone bricks sentinel).
Optional test-only `ATOMIC_TEST_EXPORT_SHARED_V13` path uses create_new
and emits actual writer bytes of placed birch, no hand-written v13.
Then actual mining 30 ticks, pickup, axe wear6 and original stone brick
sentinel verifies common route. Windows native smoke and frozen historical
executable guard are separate; no Java parity claim.
