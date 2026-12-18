# Horizon Simplex noise (MIT snapshot)

`simplex.rs` is historical code (only imports adapted) from [Horizon commit 59dff1a](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-core/src/noise/simplex.rs), with its [MIT license](LICENSE). The adapter in `src/horizon_simplex.rs` uses this port's existing verified Perlin offset/permutation construction and noncryptographic RNG. It does not import the horizon-core workspace.
