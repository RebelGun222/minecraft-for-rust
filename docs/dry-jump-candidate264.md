# Candidate dry vertical travel 26.4 (opt-in only)

This package is not a release or an observation of a running Java edition.
The feature `candidate-dry-jump264` selects a dry-only 20 Hz powered-jump vertical
controller on ordinary seeded worlds, entered only by a grounded jump press
and left on landing or reaching liquid. Unpowered ledge falls, ordinary
walking and stepping remain the existing controller. Feature off is the existing controller;
legacy and practice worlds/flight are not dispatched to the candidate. No
save schema, terrain, collision provider, key binding, assets or HUD changes.

## Pin and scope

The permitted source is [Horizon MIT revision 59dff1a](https://github.com/horizon-rust/horizon/tree/59dff1a36bb3a2308f120480e57a2e01c4ba1aae).
Its existing MIT notice is retained in `third_party/horizon-vitals/LICENSE`.

| File | MIT blob | exact 26.4 final comparator blob |
|---|---|---|
| [living_motion.rs](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/living_motion.rs) | 9c496ed63ac75cc2f0000c8a738f4d99f9b46369 | 4ab7d010d23cac92ae7b08960c4a57f1b33447ca |
| [living_air.rs](https://github.com/horizon-rust/horizon/blob/59dff1a36bb3a2308f120480e57a2e01c4ba1aae/crates/horizon-world/src/living_air.rs) | dec52f4bc624adc56b9cd3332bdcda3096f08e99 | 3e8037a3cd05591d051cb3c48d6b4f279b57f416 |

Comparator revision `fdbb47cf967baeb810516332a19c79716f27cc39`: compare
`jump_power`, `jump_from_ground`, `modified_friction`, and the dry no-effect
vertical path of `travel_in_air` from the final 26.4 pin; MIT implementation
is the source of the adapted scalar code. Scalar operation order is the
same for jump strength 0.42, block jump factor 1, gravity 0.08, no boost,
custom override, sprint impulse, levitation, slow falling, unloaded chunks
or discard friction, and vertical air-drag modifier 1. Constants .42 and
.98 narrow through f32 as in the donor. The exact scalar projection is
tested in that domain; not all game attribute combinations are wired.

## Measured difference

Current ordinary seeded controller red test at first 50 ms:
actual y=1.3650004 from y=1; donor projection y=1.4199999868869781.
Legacy vertical jump uses 8 units/sec, integrated at 120 Hz before moving,
gravity 24 / sec² and -24/sec cap. Its earlier documented 120 Hz continuous
peak is 1.3; sampled 20 Hz peak 1.295.

Donor projection (relative to starting floor, no contact): after ticks
1/2/3/4/5/6: 0.419999986887, 0.753199980521, 1.001335979112,
1.166109260938, 1.249187078745, 1.252203340254. The first 10 production
controller logical coordinates are compared to that independent scalar
projection at 2e-5 position tolerance (the engine renders feet in f32).
A 2,000-tick scalar sequence checks terminal -3.9200038147009035
blocks/tick, not the old -24 blocks/sec cap.

The candidate clock carries frame remainder, latches an ordinary jump
**press edge** until the next logical tick, and uses the existing AABB sweep
and step-height decision. Contact clips the requested y in the existing
resolver; post-contact vertical velocity is reset before donor drag/gravity.
Vitalic exhaustion observes the real accepted delayed jump, not a stale
frame-edge flag. Saving/restoring uses the existing pose scheme; as before,
midair velocity is not persisted.

## Explicit limits / next gate

* Dry vertical candidate only; horizontal magnitude still uses existing 4.5
  units/sec with digital normalized direction. Sampling acceleration and
  horizontal input remains fractional-frame displacement through the existing
  sweep (no 0.225-block horizontal jumps for short taps), not donor's
  queue/inertia; vertical position presentation is not interpolated.
* Existing ordinary press-edge binding preserved: no Java held-space repeat
  or autojump schedule has been admitted. Midair press does not restart this
  jump; a new accepted press after landing does.
* Collision response and stepping are Atomic's existing swept world geometry,
  not a verified Java callback equivalence. Wet, ladders, sprint, status
  effects, custom block jump factors, flight are outside this candidate.
  Crossing water switches back to existing ordinary wet movement for the
  remaining frame; wet boundary timing is not a parity claim.
* Headless tests include a controlled seeded dirt-contact fixture, use actual
  world controller/ray/save APIs, not native
  Windows/Linux OS input, no Java runtime pairing. Enable the feature on a
  separate test build and rerun current genuine native world/menu/food/
  armor/air/death/drop journeys before considering a default switch. In
  particular short keys (sub-50ms) and jump-combined placement, ledge/step,
  actual powered landing/fall damage must pass native tests; no gate relaxation.

## Local regression results (b83bfde + this isolated candidate)

* Default release lib: 414 passed, 0 failed, 1 existing ignored survey.
* First overbroad dry-gravity prototype: 417 passed, 2 failed, 1 ignored;
  the genuine seed42 dry-cliff route entered water, and the 96-dig armor
  route's exact short x/z approach oscillated due to whole-tick 0.225-block
  pulses. Neither assertion was changed.
* Final narrowed powered-jump candidate release lib: 420 passed, 0 failed,
  1 existing ignored survey (74.64 s). This includes the unmodified
  seed42 cliff, seeded armor, food, air/death and all existing tests;
  6 new deterministic tests cover exact scalar/position traces,
  ceiling/landing and midair press, fractional frame partition,
  150-frame non-jump baseline preservation, actual camera-ray attack and
  exhaustion/save/reopen of the diagnostic seeded contact fixture.
* No Java runtime pair or candidate OS-input CI was run.

## Isolated native two-OS witness (not yet executed)

Candidate branch `atomic/dry-jump-candidate264`, independent workflow
`.github/workflows/atomic-dry-jump-native.yml`. A push by the integrator to
that branch containing the dedicated `.github/dry-jump-native-checkpoint`
starts both runners (not any existing release workflow). No tag, release,
EXE upload or default branch update. Both matrix jobs run the feature
regression and compile the explicit feature launcher, then require actual
OS keyboard/mouse in a clean disposable profile. Artifacts are only the
real rendered window PNGs, monotonic timestamps and JSON evidence, plus
actual failure diagnostics if a check fails.

With established native runner dependencies already available:
```bash
cargo build --locked --release --features integration-preview,atomic-client/candidate-dry-jump264 --manifest-path rebel-launcher/Cargo.toml
# Linux desktop/Xvfb:
xvfb-run -a -s "-screen 0 1366x900x24 -nolisten tcp +extension GLX" python -B .github/atomic-dry-jump-native264.py rebel-launcher/target/release/Atomic evidence/dry-jump
# Windows: pywin32/Pillow, existing CI Mesa configuration, focused client:
python -B .github/atomic-dry-jump-native264.py rebel-launcher/target/release/Atomic.exe evidence/dry-jump
```

Uses the existing physical launcher/ordinary menu driver and checks
loaded seed 2. Stationary Space must produce exactly one actual grounded
start, at least 10 collision-free ticks matching the pinned donor to
4e-5 position tolerance, a real clip on landing and same support height.
D+Space is physical input with actual horizontal distance >0.1. Both
must match requested/observed scalar recurrence on recorded complete
tick lines; collision steps are **not** certified as donor/Java contact
parity. Each phase requires an unmodified real native screenshot bracketed
by two actual post-present airborne position readings and visible world
pixel difference from its own pre-input image. Native PNGs and their hash/
timestamps are retained (under 24 MiB per phase), no synthesized clip,
music, frame interpolation, or capture of unrelated applications. Physical
Escape -> Save & Quit -> named world -> Play must reopen the saved seed and
actual position from the regular on-disk save. The existing native driver
logs its real semantic Create/Save controls and captures Save/Reopen menus.

The isolated cloud shell currently has no DISPLAY, Xvfb, xdotool or X11
socket. No extra local packages are installed. Thus no native pass is
claimed until both separate CI artifacts are actually returned, inspected
and contain their outcome JSON. The near-ceiling native case is explicitly
unverified in this short ordinary route (controlled seeded contact remains
headless). Held Space repetition, fluids, sprint, Java runtime and complete
movement parity are outside this bounded witness.

Local observation plumbing check: the instrumented headless first-jump
test emitted 12 actual completed controller tick rows. The same native
receipt comparator accepted all 11 collision-free rows, max free-position
error 1.7585520595e-7, peak 1.2522032261, last row clipped at index 11 and
actual feet returned [2.5, 1, 3.5]. Seven deliberate comparator fixtures
passed (including malformed/truncated, wrong scalar or coordinates, second
start, missing landing, wet scope rejection). These are **not** physical
OS/window evidence; both native workflow jobs remain required.

### First Linux native run and capture fix

Actual remote `45b81ec3f7a3a575e1a924b6770068cd3284a370`, run 52007654308,
Linux artifact 17934134566 (SHA-256
dc27da9dab96778eb3d41cfdc41873e213ff50437b39291a9386b49f9e279cb5):
standing physical Space produced 12 ticks, 11 free, max error 1.758552e-7,
peak 1.2522032261, actual landing feet [2.5,1,3.5]. All 4 actual PNG hashes
verified. Frame 02 differs from pre-jump world region by 23.7377 average
absolute RGB amount and visibly rises against hillside, but its old
capture/PNG encode/identify interval was 392 ms, spanning apex→landing;
therefore visual bracket gate failed. Moving/Save/Reopen not executed on
that Linux run. Do not count this as complete native pass.

Narrow driver-only correction: X11 raw RGB from the actual explicit window
ID (same ImageMagick capture backend, no root screen); Win32 native client
ImageGrab with foreground, work-area and ownership checks; bracket the
actual pixel acquisition before PNG encoding/hash. Still require both
adjacent post-present markers active and airborne, actual changed pixels,
hash and landing. Independent scalar and visual audit JSON prevent a
failed frame witness from being misreported as broken physics or a
physical pass from being reported as visual/Java equivalence. No change
to movement/render/input timing. The revised native artifact must be
separately inspected; this is not a claim of its pass.

Second Linux isolated run `471bb8b56e2804ccb0874669caaa9c4c950bd9d2`,
artifact 17935748282: native renderer reached the clean seeded spawn, but
runner ImageMagick 6 rejected `import -alpha off` (that switch is not in
the import CLI). Therefore no Space was sent in this second run. Use the
same explicit target window with binary PPM (lossless RGB, no alpha option,
strict P6/mode/size decode), exact raw-pixel timing bracket unchanged.
Visual failure no longer aborts the independent physical jumps or
Save/Reopen route: completed physical witness and per-phase scalar audits
are written even if any capture backend or bracket fails. Final native job
still fails if either airborne visual witness or the reopen frame is absent.
No game/clock/input change.

## Joint candidate after private 2641704, not a new stable build

The earlier isolated candidate was observed on both OS at `a3130f7dff9c9a3ae30ef4265ef3f7326e7b31c4`: Linux artifacts `17935134757`, Windows `17936347168`. In the two grounded physical Space and D+Space trials, the 24 tick receipts agree between OS in vertical direction; each reached 1.2522032261 blocks relative to its actual ground. The maximum free-trajectory error relative to the pinned independent donor formula was 1.75855e-7 blocks. All 52 genuine native-window PNGs rehashed; physical Save/Reopen passed on each OS. The measured horizontal distances differ (Linux 1.8563, Windows 0.4500 blocks) under OS-driven D presses, not a horizontal comparison with matched simulation ticks. No paired original Java runtime.

This separate candidate branch now opts its **integration-preview launcher only** into that powered jump. It keeps all menus and current original materials. The library default and the delivered A59 binary are unchanged. A new exact combined CI must require the actual two airborne PNG captures, independent clock/presentation and complete existing Play / movement / food / water / death / equipment / save-reopen / menu / dropped-item regressions, before treating the candidate as a playable replacement. A focused green run on an older tree does not substitute for the joint gate.
