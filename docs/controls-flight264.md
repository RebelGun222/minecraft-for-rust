# V2 ordinary action routing: dry held Jump and Creative flight

Separate local package; not published and not a Java runtime comparison. New
V2 worlds use the real action binding's independent pressed/down states. No
changes to V1/practice movement, inventory, world schema, terrain generation,
assets or legacy F recovery path. Native Windows/Linux routes must still be
run on the integrated candidate; test results below are Rust headless.

## Licensed donor scope

MIT Horizon [`59dff1a36bb3a2308f120480e57a2e01c4ba1aae`](https://github.com/horizon-rust/horizon/tree/59dff1a36bb3a2308f120480e57a2e01c4ba1aae), notice retained at `third_party/horizon-vitals/LICENSE`:

| Source | MIT blob | Independent exact final 26.4 reference blob |
|---|---|---|
| `crates/horizon-client/src/motion.rs` | `14e51c4f0c4088631eb2ad58ae85ca72ec92149e` | `0f4f1e485dd2a939249eab9080572bcae4b45461` |
| `crates/horizon-client/src/motion/environment.rs` | `b3e11059693be39566ada33be341ef0664e5ead1` | `7d761749304f13b41b652457336b081f4b5f26c9` |
| `crates/horizon-client/src/motion/player_init.rs` | toggle inline in MIT `motion.rs` | `64c657aaec373e2cb4e9286a48191dc4ca83dc4b` |

Final reference: `fdbb47cf967baeb810516332a19c79716f27cc39` (reference only, not imported source).
MIT motion.rs L1261–1264 decrements `no_jump_delay` before the jump phase;
MIT environment.rs L284–310 resets on not jumping/flying, accepts grounded
jump at zero, then sets delay 10. Final motion.rs L1828–1831 and
motion/environment.rs L380–399 use the same dry transition. MIT motion.rs
L1052–1073 decrements the seven-tick flight window before the next rising
jump edge, toggles on the second admitted edge; on ground activation calls
jump-from-ground. Final motion/player_init.rs L10–37 agrees. MIT motion.rs
L1166–1171 / final L1360–1365 clear flight on ground (non-spectator).
Only scalar timer transitions are adapted in
`third_party/horizon-vitals/action_controls.rs`. Existing MIT
`dry_jump_scalar.rs` supplies unboosted vertical impulse/gravity/drag.
No wet jump, mount, spectator, sprint, effects, ground crouch or offhand
implementation is imported. `Sneak` is remappable for V2 flight descent
only; F in V2 is an ordinary physical button, no direct toggle or fake swap.
Flight retains Atomic's existing 6 blocks/s movement scale with actual swept
AABB collision (not donor flight acceleration/inertia); near-boundary
resident clamps remain. The ordinary V2 dry controller uses 20Hz logical
vertical steps with fractional horizontal sweeps, handles released/queued
edges separately from held input, and bounds continuously elapsed active
frames at 2s. Passive unpowered movement retains the earlier 100ms cap.
Menu/suspension clears transient press/tap state, not current airborne
position. Opening a V2 Survival world does not grant the Creative flying
ability even if a prior descriptor has `flying:true`; normalization happens
in the live Player only, no automatic file change. Creative retains its
stored flag. Flight landing uses actual support, no spawn teleport.

## Evidence to date

RED before implementation: **0/4**. In an explicit flat collision fixture
within real V2 resident terrain, 2.6s held Jump through the old live
press-only dispatch produced one takeoff [0]; with a low ceiling, feeding
held state directly produced starts [0,3,6,9,12,15,18,21,24,27]. Two Jump
edges did not toggle Creative flight; old flight crossed a wall at x=2 and
reached x=5.0000005.

GREEN exact release candidate: **8/8** (`controls_flight264_contract`),
including starts `[0,12,24,36,48]` over 52 logical ticks, ceiling starts
`[0,10,20]`, release/repress `[0,5]`, six-vs-seven tick double tap at three
frame partitions (50ms,17+33ms,13+17+20ms), held alone non-toggle, real
remapped F/G action samples, body-swept wall/ceiling/floor and landing at
same x/z, saved Survival flag normalized without file rewrite, genuine
Creative flag roundtrip, and exhaustion once per accepted physical jump.

`ATOMIC_TEST_STREAM=1` read-only `Atomic stream flight:` receipts show tick,
edge, toggled, flying_before/after, feet, ground_contact, window. Existing
`ATOMIC_TEST_DRY_JUMP` tick receipts preserve before/after/requested/moved/
velocity/started/landed and append tick, held, edge, cooldown. These are
consumed actions and actual completed sweeps, not injected input or Java
runtime results. Native gates must physically use the remapped actions and
verify the actual presented state.

The same exact compiled candidate binary passed `movement::` 27/27
(including the eight new action tests and historical one-shot candidate),
`controls264::tests` 4/4, death/respawn 4/4, and signed V2 interaction
4/4. These are headless checks, not the native gate.
