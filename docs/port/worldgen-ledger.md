# Worldgen port ledger (Java 26.4.1)

Use this table to choose what to transfer next. The loaded, SHA-pinned Java JAR
is the behavior oracle. The dual-version test runs both original clients; the
main regression compares Rust to the target version. A reference marked
**verified primitive** is not a feature already wired into an in-game world.

| Java behavior | Rust implementation | Verified contract | Still missing |
|---|---|---|---|
| `WorldOptions.parseSeed`, `XoroshiroRandomSource`, `PerlinNoise.get` | `src/worldgen.rs` | Java 26.4.1 exact seed, RNG and scalar bits | Legacy noise volume and complete terrain pipeline |
| `NormalNoise.create`, `NoiseStack.get` | `src/worldgen.rs` | 64 shared named samplers exact across Java; all 65 match Rust at the tested points | Bulk sampling and interpolation |
| `FlatLevelGeneratorSettings.updateLayers/getLayers` | `src/worldgen.rs` | Nine shared named preset layers; Rust uses target state IDs | Chunk fill, heightmaps, placement and menu integration |
| `RandomSpreadStructurePlacement.getPotentialStructureChunk` | `src/minecraft/structure_spread.rs` | 20 original grids and synthetic edge cases match both versions | Eligibility, frequency, rings, biome checks and building generation |
| `RandomState.sampleBlockValueUncached`, supported scalar density nodes | `src/density.rs` | 18 shared functions, 8,064 exact samples on each Java version and Rust | Biome classification; height surface and bulk upscaling |
| `CubicSpline.Multipoint.sample`, `LerpFunction.Sampler.sampleValue` | `src/density.rs` | 12 original offset/factor/jaggedness/depth trees, 5,376 additional exact samples on both Java versions | Blending old chunks and connection to game |
| `UpscaleFunction` scalar evaluation and ore-vein density | `src/density_upscale.rs`, `src/density.rs` | 5,370 interpolation samples and 2,240 additional selected ore-density samples, Java 26.4.1 | Bulk interpolation, placement of actual ore, and integration into chunks |
| `BlendedNoise`, `SmearedPerlinNoise.get` | `src/worldgen.rs`, `src/density.rs` | 3,066 actual Overworld, Nether and End `base_3d_noise` samples and 5,782 standalone smeared-Perlin cases bit-exact with both Java versions and Rust | Bulk buffers and actual chunk generation |
| Uncached `final_density` and selected cave graphs | `src/density.rs` | 4,480 exact scalar cases in Java 26.4.1: normal, amplified and large biomes plus entrances and spaghetti caves | Volume/cache semantics, old terrain blending, density around structures and aquifers |
| Preliminary and chunk surface level | `src/density.rs` | 5,376 exact Java 26.4.1 uncached samples across the three Overworld presets | Chunk/column integration and material application |
| Pre-aquifer density sign for 56 original columns | `src/density.rs`, `tests/BulkDensityOracle.java` | 21,504 points: Rust scalar bits match Java scalar; signs also match Java bulk at all points, but 1,935 raw float values differ between bulk and scalar | Exact bulk values; aquifers change 15 solidity decisions in this fixture |
| `NoiseBasedChunkGenerator.getBaseColumn` | Not implemented in Rust | 56 original Java fingerprints in `tests/fixtures/26.4.1-overworld-base-columns.txt`, using absolute world Y for both solidity and block lookup | Match the 56 columns per voxel, then material/surface/carving/decorations |

## Verification gate

1. Confirm the specific Java method and data version, then check whether
   identical data and behavior permit a batch. Keep differences explicit.
2. First reproduce the behavior from Java, then write the Rust slice. Preserve
   RNG draw order, arithmetic width and rounding. Do not enable FMA in a
   float operation that must match Java's separate multiply and add.
3. Run `tests/verify-shared-worldgen.sh` for dual-version claims and
   `tests/verify-port.sh` for Rust parity.
4. Only mark an in-game path working when its runtime wiring was exercised.
   Do not treat successful primitive tests as evidence of a playable Overworld.
   Profile before introducing vectorization; maintain an exact scalar reference.

The ledger format and test gates were prompted by the supplied Horizon
`vanilla-parity` and `horizon-simd` guides. The project is not a Horizon mod;
no Claude configuration, Horizon source, or attached Python script was
installed or executed.

## Before optimizing

Measure fixed seeds and coordinates on the same host and build profile.
Report generation time per chunk (median and tails) separately from frame
time, with warm/cold runs distinguished. The supplied Horizon benchmark
archive suggests controlled repeated runs; its performance numbers are not
our Rust client's measurements.
