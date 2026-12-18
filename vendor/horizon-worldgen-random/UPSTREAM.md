# Horizon generation random wrapper (MIT snapshot)

Source: [Horizon commit 59dff1a](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-core/src/random/worldgen.rs), MIT blob `aa16ab24`. The admitted subset keeps the tested bit draws, nested adapters, seeds, forks, positional draws and slime stream. Imports point to the existing Rust RNG implementation. Gaussian and named/seed factory methods were outside this verification and are excluded rather than left as stubs. A test-only accessor checks each nested counter. See [LICENSE](LICENSE).
