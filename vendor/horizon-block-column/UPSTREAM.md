# Horizon block column (MIT snapshot)

Source: [Horizon commit 59dff1a](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/worldgen/block_column.rs), MIT blob `72a95c73c86736a790b4022916946733a9453ba4`. The placement loops, predicate lookahead, height truncation, tip priority, write flags and work budget are retained. The rest of the Horizon registry/decoder is replaced by caller-supplied sets, directions and providers; no official installation or data pack is opened by this module. See [LICENSE](LICENSE).
