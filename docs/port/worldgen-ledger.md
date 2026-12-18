# Worldgen port ledger (Java 26.4.1)

Use this table to choose what to transfer next. The loaded, SHA-pinned Java JAR
is the behavior oracle. The dual-version test runs both original clients; the
main regression compares Rust to the target version. A reference marked
**verified primitive** is not a feature already wired into an in-game world.

| Java behavior | Rust implementation | Verified contract | Still missing |
|---|---|---|---|
| `WorldOptions.parseSeed`, `XoroshiroRandomSource`, `PerlinNoise.get` | `src/worldgen.rs` | Java 26.4.1 exact seed, RNG and scalar bits | Legacy noise volume and complete terrain pipeline |
| `NormalNoise.create`, `NoiseStack.get` | `src/worldgen.rs` | 64 shared named samplers exact across Java; all 65 match Rust at the tested points | Bulk sampling and interpolation |
| `SimplexNoise.get` scalar | `src/horizon_simplex.rs`, MIT Horizon primitive | 3,584 original points, 7,168 exact 2D/3D values against both Java versions | Use in biome/End terrain; independently verify the changed End logic |
| Biome temperature, frozen modifier and precipitation | `src/horizon_simplex.rs`, MIT Horizon biome temperature | 16,128 cases across 7 original biomes match 26.3/26.4.1 and Rust, including 2,752 active frozen modifications and cache eviction | Biome selection, server weather, snow/ice placement |
| Worldgen random wrapper and feature seeds | `src/horizon_worldgen_random.rs`, MIT Horizon subset | 5,904 exact Java 26.3/26.4.1 cases incl nesting, signed seeds, forks and draw counts | Gaussian and named factories outside this import; decoration runtime still separate |
| Block pile placement | `src/minecraft/block_pile.rs`, MIT Horizon kernel | 2,100 original Java 26.3/26.4.1 traces; all 75,216 reads/writes, five providers, rejected writes and RNG tail | Runtime feature registry and chunk decoration wiring |
| Block column placement | `src/minecraft/block_column.rs`, MIT Horizon kernel | 3,528 original Java 26.3/26.4.1 traces; 18,853 reads/writes; six original presets, obstruction, tip priority, write rejection and RNG tail | Runtime feature registry and chunk decoration wiring |
| `FlatLevelGeneratorSettings.updateLayers/getLayers` | `src/worldgen.rs` | Nine shared named preset layers; Rust uses target state IDs | Chunk fill, heightmaps, placement and menu integration |
| `RandomSpreadStructurePlacement.getPotentialStructureChunk` | `src/minecraft/structure_spread.rs` | 20 original grids and synthetic edge cases match both versions | Eligibility, frequency, rings, biome checks and building generation |
| Structure-reference set visit order | `src/minecraft/structure_order.rs`, MIT Horizon helper | 1,182 Java fastutil sets, 323,798 inputs, 251,027 exact visits including rehash and first insertion | Actual structure placement and shared RNG consumption |
| `RandomState.sampleBlockValueUncached`, supported scalar density nodes | `src/density.rs` | 18 shared functions, 8,064 exact samples on each Java version and Rust | Biome classification; height surface and bulk upscaling |
| `CubicSpline.Multipoint.sample`, `LerpFunction.Sampler.sampleValue` | `src/density.rs` | 12 original offset/factor/jaggedness/depth trees, 5,376 additional exact samples on both Java versions | Blending old chunks and connection to game |
| `UpscaleFunction` scalar evaluation and ore-vein density | `src/density_upscale.rs`, `src/density.rs` | 5,370 interpolation samples and 2,240 additional selected ore-density samples, Java 26.4.1 | Bulk interpolation, placement of actual ore, and integration into chunks |
| `BlendedNoise`, `SmearedPerlinNoise.get` | `src/worldgen.rs`, `src/density.rs` | 3,066 actual Overworld, Nether and End `base_3d_noise` samples and 5,782 standalone smeared-Perlin cases bit-exact with both Java versions and Rust | Bulk buffers and actual chunk generation |
| Uncached `final_density` and selected cave graphs | `src/density.rs` | 4,480 exact scalar cases in Java 26.4.1: normal, amplified and large biomes plus entrances and spaghetti caves | Volume/cache semantics, old terrain blending, density around structures and aquifers |
| Preliminary and chunk surface level | `src/density.rs` | 5,376 exact Java 26.4.1 uncached samples across the three Overworld presets | Chunk/column integration and material application |
| Pre-aquifer density sign for 56 original columns | `src/density.rs`, `tests/BulkDensityOracle.java` | 21,504 points: Rust scalar bits match Java scalar; signs also match Java bulk at all points, but 1,935 raw float values differ between bulk and scalar | Exact bulk values; aquifers change 15 solidity decisions in this fixture |
| `NoiseBasedChunkGenerator.getBaseColumn` | `src/aquifer.rs` with historical MIT Horizon aquifer | All 56 original Overworld columns across 7 seeds: identical 384-block hash and top Y, 21,504 states total and 7,034 solid positions | Full chunk parity including fluid update flags, surface materials, carving, decorations and GUI integration |

## Verification gate

1. Confirm the specific Java method and data version, then check whether
   identical data and behavior permit a batch. Keep differences explicit.
2. First reproduce the behavior from Java, then write the Rust slice. Preserve
   RNG draw order, arithmetic width and rounding. Do not enable FMA in a
   float operation that must match Java's separate multiply and add.
3. Run `tests/verify-shared-worldgen.sh` for dual-version claims and
   `tests/verify-port.sh` for Rust parity. Use `MC_PARITY_PROFILE=release` for repeated hot-cache verification; debug remains the default.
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
