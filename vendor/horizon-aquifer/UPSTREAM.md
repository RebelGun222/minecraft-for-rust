# Horizon aquifer (MIT snapshot)

Source: [Horizon commit 59dff1a](https://github.com/horizon-rust/horizon/tree/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/worldgen), the MIT-licensed parent immediately before the [LGPL transition](https://github.com/horizon-rust/horizon/commit/fb1135c6020b09ba8d4645bd70b0a94a405f8ad1). Copyright and license text are in [LICENSE](LICENSE). Later aquifer optimizations from the LGPL tree are not included.

The import keeps the aquifer computation unchanged. It adapts only dependency imports to `src/aquifer.rs`; Horizon's config parser and its internal test module are excluded. This application's own test regenerates Java 26.4.1 expected results independently. No Minecraft Java program code, resources, installation, or Horizon launcher is part of this dependency.
