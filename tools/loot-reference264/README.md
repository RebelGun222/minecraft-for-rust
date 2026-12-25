# Independent plain, ordinary block loot reference (Java 26.4 target)

This developer probe compares actual Rust plan outcomes with an independent Python reference. Python reads original Minestom source-form loot tables, authenticates every relevant source hash against the previously two-source-matched index, and reads explicit state IDs/properties from Minestom, not Atomic's mixed-radix state decoder. From Atomic's generated programs it reads **only the list of admitted keys**, never the expression tree, expected items or counts.

The checked-in golden file contains numeric totals and per-256-state SHA-256 digests, not original tables, artwork or save data. Scope: a known ordinary unenchanted tool or an empty hand; harvest eligibility is **supplied as already confirmed**, not inferred here. No explosion, enchantment RNG or other contexts. The standard Rust test traverses all 37,840 state IDs, compares two real program contexts, verifies the exact covered set and every emitted item/count, and reports the affected state-ID range if one expression diverges. A separate game test is required to prove a block is present, mineable, dropped, picked up and survives reopening; gameplay and Java-client parity are not claimed here.

Reproduce independently with a local, pinned Minestom 26.4-rv1 data archive:

```sh
python3 -B tools/loot-reference264/oracle.py /path/to/minestom-data.jar atomic-client/assets/loot-index-26.4.json atomic-client/assets/loot-programs-26.4.json --verify tools/loot-reference264/expected.json
cargo test --locked --manifest-path atomic-client/Cargo.toml independently_match_every_admitted_block_state_and_exact_quantity
```

Source identities in expected.json; previously cross-checked mcmeta commit: 7161196877ca83314bf2ebf209f4def73fe0456f. A changed input is rejected rather than silently updating the golden. The no-components silk predicate is matched against its approved exact digest.


The next plain-ore extension adds only the exact Fortune ore_drops formula
known to make no RNG call at level zero. The optional source-only dev
probe verifies this using independently counted draws in the original MIT
VoxelCraft match arms (no game or assets). Supply the pinned
`src/loot_data/function.rs` file:

    python3 -B tools/loot-reference264/ore_zero_reference.py /path/to/pinned/function.rs

The script refuses a different source SHA. This is a draw-count/state
boundary test of the formula, **not** a Java RNG parity claim.
