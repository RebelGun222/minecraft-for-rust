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


## Native timestamp candidate: known phase, not physical-execution or Java phase

RED evidence on the exact prior Linux fcd0b0d preview (SHA256
0f6d297631e781afe01fe7d0c0c2a663b03f1432eb41abf75683492175f11a5e):
normal Creative seed 2 remapped J/V through actual Russian menu. Independent
held control one edge; expired pair two edges 85/99, no toggle. Four complete
XTEST J down/up/down/up calls dispatched at a measured down-gap bounded
128.48–179.88ms while the verified unique game child, not launcher, was
SIGSTOP'd for 228.95ms. Actual rendered gap 305.65ms. Macroquad reported
only one physical action sample (pressed=true, down=false, tick137) and
one edge tick138, no toggle. This is a native product input-queue failure,
distinct from an earlier driver late gap (two observed edges 170/179).

The candidate preserves the existing vendored Miniquad 0.4.8 (registry
edition git cc6f8d1f5056eef6c4abb34b2bec376e0e262a9d; licenses retained
in LICENSE-MIT / LICENSE-APACHE). New narrow adapter
`third_party/miniquad-0.4.8/src/timed_button.rs` is activated only for the
current ordinary Creative world's remapped Jump (keyboard or mouse) in
its own focused window; no global hook or other inputs are recorded.
Win32 `GetMessageTime` / `GetTickCount` use the native uptime-ms clock.
X11 records XKeyEvent/XButtonEvent timestamps and an explicit
PropertyNotify timestamp on this own window as epoch (no assumption that
X server time equals host/process monotonic). X11 without detectable
auto-repeat, and backends without this timestamp source, retain the
earlier frame-sampled path; parity is not claimed there. Queue overflow,
focus/menu/world/selection changes disarm/reset gesture state; repeat and
already-held inputs cannot generate new edges.

The native **input clock** has explicit stable 20Hz phase at that window
epoch; `event_tick = ceil(extended_elapsed_ms / 50)`. It is not the
physics execution tick and not a statement about underlying Java phase.
Unsigned native milliseconds are extended across rollover; out-of-order
or ambiguous half-range discontinuities fail closed. Donor FlightTap
receives one actual edge per input tick, with ordered coincident events
scheduled on successive input ticks, preserving original seven-tick
decrement-before-edge test. Exact examples at epoch=1000:
1000→1300 maps ticks0→6 (accept), 1000→1301 maps 0→7 (reject),
1001→1350 maps 1→7 (accept), 1001→1351 maps 1→8 (reject). No universal
350ms cut-off; the phase-dependent boundary is deliberately tested.
Receipts retain actual native ms, phase-derived event/input ticks,
ordinal and independent actual execution tick. Motion is applied when the
real game consumes the queue, never backdated. Held movement, geometry,
sweep/landing/ground impulse, old world schema, offhand, Survival and V1
remain separate. Native keyboard/mouse proof, Windows and Linux gates,
regression, focused/menu/stale-key and physical save/reopen are still
required before any integrated release or parity assertion.

### Actual Linux delayed-frame before/after (private local renderer)

Exact candidate 90ef779 integration-preview Linux binary SHA256
59a18a972386fe9d93cb549f02c04fa789852fbdecf86439db688554184c46af.
Same ordinary remapped J/V seed2 physical probe, one independently verified
game process stopped (State T) 248.73ms, actual presented frame 492.75ms.
Driver inter-down dispatch bound 100.37–190.81ms. Native X11 own-window
timestamp sequence down/up/down/up: 11201631,11201670,11201784,11201820
(153ms down interval; epoch 11164520). One macroquad sampled pressed=true,
down=false at execution tick182, just as the earlier RED. New ordered native
queue produces two real donor edges input ticks743 and746, ordinals4 and5,
both actual physics execution tick182; window7 then0, toggle true. The
independent .85s held control had five actual native autorepeat events but
only one logical edge and no toggle; expired pair input ticks679→693,
gap14, no toggle. Actual physical save/reopen restored flight in ordinary
seed2 (native process exit0). This proves the specific Linux delayed-frame
correction, not Windows parity or general Java equivalence.

The independent Linux opt-in gate is
`python -B .github/atomic_flight_subframe264.py <exact-preview-Atomic>
<evidence-directory> --accept-linux-stall` inside a disposable authorized X11
display. It requires actual own-game-process identity and stopped state,
real native timestamp/epoch/ordinal/input-tick/execution receipts, physical
held/expired/stalled controls, and normal save/reopen pose. It fails closed
when the intended delay or process/traces cannot be established. Ordinary
native path is a separate gate; deliberate Windows stall remains open.
