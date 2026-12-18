# Horizon structure reference iteration (MIT snapshot)

`long_set.rs` is unchanged from the [MIT snapshot 59dff1a](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/worldgen/long_set.rs). It reproduces Java fastutil's iteration ordering for distinct insertion keys. The separate port-side wrapper handles duplicate inputs while preserving each key's first index. License and copyright are in [LICENSE](LICENSE).
