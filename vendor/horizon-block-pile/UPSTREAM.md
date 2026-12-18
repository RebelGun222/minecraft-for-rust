# Horizon block pile (MIT snapshot)

Source: [Horizon commit 59dff1a](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/worldgen/block_pile.rs), MIT blob `2db19f9b45bf521c4ea517d1070c59d8af88f5c8`. The placement loops, random thresholds, support rule and write flags are preserved. Registry decoding and Horizon world types are replaced with a narrow port-side world and provider interface; the Java oracle checks all five original providers using that interface. See [LICENSE](LICENSE).
