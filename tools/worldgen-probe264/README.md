# Worldgen probe 264 (development only; not a runtime dependency)

Independent native terrain sample. The candidate is **not** BrendanH18/VoxelCraft, nor Java 26.4. This is [jtbirdsell/voxelcraft](https://github.com/jtbirdsell/voxelcraft/tree/4ac206015d13bf7475ecbd3648a648ca767d7bae) 0.1.0, MIT, pinned Git revision `4ac206015d13bf7475ecbd3648a648ca767d7bae`. MIT notice `LICENSE-DONOR-MIT` accompanies the source extraction. We retain only the probe adapter and expected factual outputs in this folder, not upstream source, artwork, binaries, assets, audio, generated terrain samples, or game code. Earlier BrendanH18/VoxelCraft and Rustcraft generators need additional fixture/resource admission; no incomplete fixture is used here.

## Reproduction

Requires Python 3.10+, Git, Rust 1.101.0 (tested, native Linux x64; Windows not verified), and a native linker. Obtain the exact public source into a separate directory, with only required files checked out (no donor build script is executed):

```sh
git clone --filter=blob:none --no-checkout https://github.com/jtbirdsell/voxelcraft.git ../worldgen-source
git -C ../worldgen-source sparse-checkout set --no-cone /LICENSE /src/world/worldgen.rs /src/world/block.rs /src/world/chunk.rs
git -C ../worldgen-source checkout --detach 4ac206015d13bf7475ecbd3648a648ca767d7bae
# One-time public Rust crate cache preparation; skip if cached:
cargo fetch --locked --manifest-path tools/worldgen-probe264/Cargo.toml
# No network needed after source and dependency cache are prepared:
PYTHONDONTWRITEBYTECODE=1 python tools/worldgen-probe264/run.py --source ../worldgen-source
# Fast offline contract tests:
(cd tools/worldgen-probe264 && PYTHONDONTWRITEBYTECODE=1 python -m unittest -v)
```

The `run.py` helper reads required *local* Git objects with lazy fetching disabled, checks exact commit and SHA-256 for each source and MIT notice, and creates a fresh temp directory. Cargo runs offline with locked standalone dependencies. The helper adds `#[cfg(any())]` on four unused item-drop/entity-pool APIs and one associated item constant, preserving every exercised generation pass. It never invokes a donor script or executable. It runs all 12 original generator unit tests, then its own CLI three times, generates 32^3 cells at fixed coordinates (0,2,0), (0,3,0), (-1,3,0) per run, seed42 twice and seed43 once. The sample writes raw donor ID/state streams only to that disposable directory. An independent read-only importer validates exact sizes and compares all six pinned chunk hashes and histograms to `expected.json`. Unsupported cells may never be accepted. On success or failure, the temporary project and generated samples are removed. A failure to access required local Git blobs or dependencies is a failure, not a network retry inside the run.

Dependencies: fastnoise-lite1.1.1 MIT, glam0.33.0 and rustc-hash2.1.2 MIT/Apache-2.0, num-traits0.2.19 MIT/Apache-2.0, autocfg1.5.2 MIT/Apache-2.0 (build-only; upstream lock was 1.5.1). All probe dependencies are checksum-pinned in Cargo.lock. Source file digests are pinned in run.py. Tests show deterministic repeat and seed changes in a native Linux x64 process; not proof of cross-platform floating-point identity, full donor-world fidelity, or Java equivalence.

## Result and refusal to ship

Each fixed seed produces 98,304 cells including air. Seed42 has 92,410 preliminary supported default states and 5,894 unsupported; seed43 90,865 and 7,439. `candidate_supported` is a narrow semantic count for air/grass/dirt/stone/default coal and iron ore, not proof of real gameplay. Generic Wood, Leaves, water, other stone variants, unsupported plants, and all unknown state bytes are excluded. Both samples have zero iron ore within the fixed slices. The complete crop cannot fit Atomic's existing ordinary bounds, so no profile/world is created. Do not select resource-rich seeds after inspecting results, synthesize resources, map unknown blocks to air or stone, or infer Java seed identity. `game_admission:false` is intentional, including when all proof tests pass. No default runtime, launch, save system, user world or updater is touched.

## Named admission matrix (dev-only)

`admission-matrix.json` is the exhaustive **host-policy snapshot at e6e1667b** for the same six actual chunks (three coordinates × seeds 42/43), not a new generator or a statement of Java world parity. `admission_matrix.py` first checks the six full raw chunk SHA-256s, lengths, exact original per-seed histograms, 20 numeric source IDs and byte state zero against pinned MIT `block.rs`. It resolves candidate named Java 26.4 keys against the existing Atomic registry, exact property domains/defaults and eligible mapped states, sampled outline/collision and evidence, harvest facts/exclusions, source loot SHA and admitted loot-program SHA, stable ordinary/shared representation, and original embedded vs procedural placeholder pixels. Unresolved state is `null`, never silently converted to default; ambiguous donor Tall Grass has both Java candidates noted, neither admitted. Asset digests make changed inputs fail and require an explicit review of the prior host snapshot.

```sh
python tools/worldgen-probe264/run.py --source ../worldgen-source --admission-matrix
# Or check six already generated disposable raw samples from the exact pinned probe:
python tools/worldgen-probe264/admission_matrix.py --source ../worldgen-source --samples /path/to/six/sample-*.bin
(cd tools/worldgen-probe264 && PYTHONDONTWRITEBYTECODE=1 python -m unittest -v)
```

Full matrix denominator: **196,608 cells / 20 distinct donor ID-state pairs** (all state byte zero, no observed iron ore). `candidate_supported` in the historical `expected.json` stays unchanged; it was a narrower preliminary encoding count, not the new runtime policy.

| Current group | ID pairs / cells | Admission scope |
|---|---:|---|
| Empty | 1 / 71,830 | Air absence only, never unknown-to-air |
| Dry rock | 4 / 102,470 | Stone, granite, diorite, andesite; ordinary plain representation + table facts; three shared rocks use original procedural **Placeholder** visuals, not installed texture files |
| Generic trunk | 1 / 299 | Conditional oak-like tree trunk, proven state byte zero axis Y; ordinary oak log route exists, no full donor tree admission |
| Surface | 2 / 16,326 | Dirt/grass render and save but old ordinary drop is null; keep blocked until correct item/loot/behavior |
| Falling cubes | 2 / 888 | Sand/gravel need gravity, correct loot, own art and actual ordinary codec |
| Generic leaves | 1 / 4,247 | Missing Java state, decay, shears and loot |
| Fluids | 1 / 4 | No verified Java level/simulation |
| Ores | 2 / 194 | Coal ordinary save refusal at this source snapshot; copper ordinary material and variable loot unsupported. No ore shortcuts. Later separate ore work may change this receipt. |
| Plants | 5 / 333 | Poppy/dandelion/grass/cane/pumpkin: missing actual ordinary models/state/biology/instant break or item path |
| Attachments | 1 / 17 | Glow lichen: missing Java face flags, support, lighting and loot. |

Status totals: host empty 71,830; host plain 102,470; conditional host 299; blocked runtime 17,549; blocked state 4,460. No full sample is admitted: `game_admission:false`. A compiled loot program and an existing named item alone are not connected gameplay; static shape facts are not a model or dynamic simulation. This audit does not claim the separately scoped lower geology or ore changes are already shipped, nor duplicate those changes. No game code, profile, world, data pack, texture asset, external binary or generated raw chunk is added by this matrix.

## Streaming V2 raw-tile checks (not Java parity)

Before generation, commit `da81251` preregistered the exact 24 columns in
`streaming-plan.tsv`: seeds 2, 42 and -2026, six old-window edge/just-outside
columns and two remote columns each. Center is local (16,16), signed global
coordinate `32*chunk+16`. The height is the donor's number of solid terrain
blocks; the surface block is height-1. At each center, take the entire 32³
tile containing height-1 and the immediately lower tile (no substitutions).
The native probe directly serializes original donor `Chunk.blocks/states`
in array order x-fastest, z, y, as u16 little-endian + u8. It checks the
exact raw lengths and stores only SHA-256, central terrain height and named
biome. The source-only prepare step checks the same pinned source bytes and
MIT license as the original probe. Original six samples remain unchanged.

```sh
PYTHONDONTWRITEBYTECODE=1 python tools/worldgen-probe264/streaming_reference.py --source ../donor-voxelcraft
cargo test --offline --locked --release --manifest-path third_party/atomic-voxelgen/Cargo.toml --test streaming_donor264 -- --nocapture
```

An explicit --target may reuse an existing release Cargo cache; default is
a disposable one. The initial fixture was created only once with
`--write-initial-fixture` (exclusive create, no regeneration in test).
The host test compares all preselected rows including mismatches rather than
choosing visually favorable samples after generating them.
48 tiles, 1,572,864 cells, 24 center height/biome pairs. This does not certify
host material/state mapping, bounds/streaming lifecycle, structures, adjacent
render seams or Java compatibility. Runtime visual/streaming behavior needs
its own native OS test; the original donor and Atomic adapter are compared
here only at raw tile/center access.
