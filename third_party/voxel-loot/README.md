# VoxelCraft deterministic loot evaluator adaptation

- Upstream [VoxelCraft af4618ba05e64ba59d168053767733027af32488](https://github.com/BrendanH18/VoxelCraft/tree/af4618ba05e64ba59d168053767733027af32488/src/loot_data)
- MIT license selected from MIT OR Apache-2.0; exact notice in LICENSE-MIT,
  also embedded in the binary when the evaluator is linked.
- Source paths and SHA-256:
  - `src/loot_data/table.rs` cb8c74a802b1207f42f3697133a1c11ef7a560486f897ed851bd73ed5c0946db
  - `src/loot_data/condition.rs` d588e4416ed8007ca2b2bb5241e6b634eec8dbbc800044dfd1fd6d532d3c6251
  - `src/loot_data/function.rs` 7241b64b9b039787e932e02b5e3ff1b1f673c21d96dbfb089ae6ff6e0d2752e7
- The source-derived adaptation in `atomic-client/src/loot_program264.rs`
  preserves the donor's condition→entry expansion→choice→create/modify
  behavior for an exactly one-roll pool with one choice. In particular an
  EMPTY choice succeeds and halts alternatives, and no RNG is consumed for
  a single deterministic choice. This is not the unchanged full donor
  interpreter: typed Atomic IDs, strict source compiler, explicit errors,
  plain-tool-only condition semantics and deterministic count plans replace
  coupled donor systems. No donor assets or built-in loot JSON included.
- The full donor is not linked. Its broader source recognizes unsupported
  dynamic choices and can skip invalid item/table references, so importing
  those paths unchanged is unsafe. The separately tested untouched table.rs
  minimal-host probe is evidence for its core algorithm, not a claim that
  all donor behavior has been transferred.


The component extension adapts only the `CopyComponents` include-filter
behavior at `src/loot_data/function.rs:581`. It validates a real matching
ordinary Thermal host before accepting proven no custom_name. Unlike the
donor, a missing or unrepresentable source is refused. No arbitrary NBT,
components, names, donor state or world imports. Source review confirms
separate container spill and XP paths; those are not altered by the loot
template (see docs/loot-component-programs-26.4.md).
