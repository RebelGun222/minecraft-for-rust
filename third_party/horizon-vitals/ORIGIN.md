# Horizon vitals (MIT pre-relicense donor)
Repository: https://github.com/horizon-rust/horizon
Exact commit: 59dff1a36bb3a2308f120480e57a2e01c4ba1aae
Paths relative to `crates/horizon-world/src`:
- `food.rs`: 77c931d6f0ef710c78517d9901286ee586529e79
- `combat_rules.rs`: b6baa708cb29b0be19d611251c50758b0ab156b7
Root LICENSE: e959a076e9fa4b8c1fcf990b2253a935da5bb5f4 (MIT; unmodified copy alongside source).
Both Rust sources are byte-exact. Only food is called at runtime; combat is
compiled and compared, but armor, effects and weapon attacks are not wired.
Final Horizon 26.4 comparison commit fdbb47cf967baeb810516332a19c79716f27cc39:
food blob 39455c76ffa5dda2d64f531434559f6f881115b0, combat blob
4f016ccdb71945ebed42d6319ec44fb7e582d27a, root LICENSE
e0b3a21b57ea21c95b51b4e8ba5d39a290fa94bf. Final comparative code is not
vendored. The finite normal domain test checks 720,000 bit-exact tick states
and 18,081 finite armor and magic math cases. Not a Java runtime comparison.
Final food changed signed-zero clamp and renamed healing hooks to allow
a broader host-level heal policy; armor added invalid NaN/inverted-clamp errors.
The Atomic adapter excludes those invalid states.

Food-use addition: item_use_lifecycle.rs, exact source path
crates/horizon-world/src/item_use_lifecycle.rs; MIT blob
f0f15096faff8db2c5cc6d06f97a60787f5f9943, same blob in final Horizon 26.4.
Used through Atomic's ordinary owned-hotbar adapter for effect-free food.
