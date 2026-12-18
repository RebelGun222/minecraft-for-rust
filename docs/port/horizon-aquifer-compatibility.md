# Horizon aquifer compatibility, Java 26.4.1

The runtime-independent column adapter uses the [historical MIT implementation](../../vendor/horizon-aquifer/UPSTREAM.md), not the later LGPL source. With locally reconstructed Java 26.4.1 graph inputs it matches all 56 original column fingerprints. An independent synthetic test also runs the adapter without an installed game. The playable chunk generator does not use this adapter yet.

Optional newer-source comparison reference: [Horizon commit 55f0a90](https://github.com/horizon-rust/horizon/tree/55f0a90753567e901910031c21a0dbdc2cbe96d2/crates/horizon-world/src/worldgen). The experiment reads Horizon's aquifer source from a separate checkout and adapts imports, sample/volume interfaces, positional RNG and registry lookups in a temporary Rust test. The aquifer's computation is not rewritten. Horizon's upstream notices apply to its source; this repository does not package the newer Horizon source or a linked binary through this test.

From the port checkout run:

```sh
MC_JAR=/absolute/path/26.4.1.jar \
MC_LIBS_CP='/absolute/path/to/launcher/libs/*' \
HORIZON_AQUIFER_DIR=/absolute/path/horizon/crates/horizon-world/src/worldgen \
bash tests/verify-horizon-aquifer.sh
```

The test pins the Java JAR and three Horizon source hashes. It compares all 384 block decisions in each of 56 columns (seven seeds) twice: with the original Java pre-aquifer density buffer and with this project's Rust scalar density. It checks all solidity flags and the whole-column state hash in both runs. Java is a local oracle for this development test, not a component of the aquifer. This is not a test of a playable Overworld, surface materials, full chunks, or runtime independence from an installed Java game. No launcher, identity module or official assets are copied.
