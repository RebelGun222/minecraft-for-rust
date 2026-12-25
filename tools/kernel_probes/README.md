# Independent component probes

Run from the root of a full Atomic checkout with the baseline commit available. Each probe creates a fresh scratch project outside the game. It compiles the library target of **one** donor. Neither project starts the donor's executable. Python 3.12+, Rust 1.101.0, Git and a native linker are sufficient on Linux. For the optional cross-build install the x86_64-pc-windows-gnu target and MinGW. The full libraries are large.

```sh
git clone --filter=blob:none --no-checkout --depth 1 --branch v0.0.8 https://github.com/neotoxicfr/rustcraft.git ../rustcraft
git -C ../rustcraft sparse-checkout set --no-cone '/Cargo.*' '/LICENSE-*' '/crates/*/Cargo.toml' '/crates/*/src/**/*.rs' '/crates/*/benches/**/*.rs'
git -C ../rustcraft checkout --detach df6fcaf9f8bcbece87a9753be82a955343674b46
git clone --filter=blob:none --no-checkout --depth 1 --branch 1.12 https://github.com/BrendanH18/VoxelCraft.git ../voxelcraft
git -C ../voxelcraft sparse-checkout set --no-cone '/Cargo.*' '/LICENSE-*' '/build.rs' '/src/**/*.rs'
git -C ../voxelcraft checkout --detach af4618ba05e64ba59d168053767733027af32488
python3 tools/kernel_probes/prepare.py rc ../rustcraft ../probes/rc
python3 tools/kernel_probes/prepare.py vc ../voxelcraft ../probes/vc
for d in rc vc; do
  manifest="../probes/$d/atomic-client/Cargo.toml"
  cargo run --locked --manifest-path "$manifest" --bin proof || exit 1
  cargo build --locked --manifest-path "$manifest" --target x86_64-pc-windows-gnu --bin proof || exit 1
done
python3 tools/kernel_probes/report.py ../probes ../probes/closure.json
diff -u third_party/probe-closure.json ../probes/closure.json
```

The preparer checks each copied source against the pinned Git object. It supplies empty include targets for unused extraction, resource, reference and model inputs. The VoxelCraft build script receives a tiny synthetic tool description and empty asset and recipe-book manifests. No JAR, login, pack, artwork, recording or music is required. The probes must never be shipped. The unused generated recipe book can produce a compiler warning from VoxelCraft.

Both adapters run the same Atomic actions on the same initial world from 6d599cb1. Each uses its donor's collision calculation. The Rustcraft adapter reads a temporary, immutable section projection, then checks the result stack through the container NBT API. The VoxelCraft adapter also exercises the donor's crafting grid and inventory. Mining, state mutations, ground items, Shift crafting and the two real file reopenings run through Atomic. No donor server or world generator is started. No parity test is implied.

The dependency report lists the crates reached from each root through normal and build edges. It filters by target and counts each name and version once. Package licenses are the declared Cargo expressions. Null checksums identify local path dependencies tied to Git in the manifest. The probe lockfiles have no effect on the shipping client or launcher.
