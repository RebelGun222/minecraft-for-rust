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
