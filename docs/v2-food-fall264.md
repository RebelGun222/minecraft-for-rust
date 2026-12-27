# V2 ordinary unpowered fall: physical-frame partition regression

Isolated patch based on `18c2aea`, no gameplay driver, workflow, timeouts,
collision geometry, movement constants, V1 save or legacy movement changes.
This addresses an Atomic runtime regression, **not** a claim about Java's
unpowered fall physics or exact fall timing.

## Recorded case and deterministic reproduction

Windows `Survival-food-Windows` CI artifact ID `17994826548`, SHA-256
`54ceabe8168ec506b892cd639e893ad313ab0d3cc865a4b68b9d970ec41f327e`
(run `52153028040`, exact artifact digest independently checked). The ordinary
physical route earned mushroom, four logs, crafted food and nine planks; the
nine planks formed a pillar at x3, y17..25, z12. The recorded player stepped off
y26 toward the real neighboring x2/y17/z12 support. At fixed x=2.3509,
z=12.4758 the observed y sequence included 25.7950→25.5350→25.2750, long stretches
of −0.26 per sight sample, and finally 18.5598 before the real waypoint gate
failed. Sight intervals are not exact rendered frame durations.

`movement::v2_food_fall264_contract::unpowered_v2_drop_nine_matches_legacy_sweep_for_equal_physical_time`
uses the actual seed2792 V2 terrain and natural landing pose (2.3509,17,12.4758),
represents only the documented adjacent pillar geometry with ordinary headless
placements, then starts at y26 with zero vertical velocity. The native route,
not that controlled headless fixture, proves the blocks were genuinely earned.
It compares the real `Survival::advance_vitals_player_actions` entry at frame
partitions .05×2, .1×1 and .2×1 with the old ordinary vitals API at .05×2 for
12 equal **physical** 0.1-second intervals. The last route retains the existing
unpowered per-render-frame 0.1s simulation cap, so wall time is not claimed
equal for .2s render frames.

### RED, before any gameplay edit

A controlled high flat platform and then the exact recorded natural column
both failed. At two actual 50ms direct old ticks, vertical speed was
−2.400000334 blocks/s. A third synthetic tail had duration
`1.490116113833651e-9` seconds, requested displacement
`-3.576279170580674e-9` blocks, unchanged feet y25.869998932 and output
speed **0**. This direct witness runs the existing old `Player::tick_ordinary`;
its output is not fabricated. Source chain:

1. `vitals264.rs::advance_player_actions` clamped a frame to a **f32** value,
   then converted it to f64 and subtracted the unequal f64 literal 0.05 twice
   (or once for exactly 0.05f32).
2. The ordinary no-Jump V2 action path delegates to old `tick_ordinary`.
3. `geometry/resolve.rs::clip_axis_parts` clips requested motion below its
   existing `EPS=1e-7` to zero. `movement.rs::tick_inner` then legitimately
   resets speed on an unequal resolved displacement, even in open air.
4. The extra synthetic step therefore erased genuine acceleration whenever
   a 0.05/0.10f32 frame had the mismatched numerical tail. Two old broken
   .1-cap updates each descend ≈0.13, consistent with many recorded −0.26
   sight transitions; the archived trace does not establish the exact wall FPS.

Exact initial and landing facts from the RED test:

| Physical sample | Old direct y/speed/HP | V2 broken .1/.2-capped y/speed/HP |
|---|---|---|
| first 0.1s | 25.8700 / −2.4 / 20 | 25.8700 / 0 / 20 |
| after 0.9s | 17 / 0 / 14, grounded | 24.8300 / 0 / 20, airborne |
| after 1.2s | 17 / 0 / 14 | 24.439987 / 0 / 20, airborne |

The V2 .05×2 path was also broken (after 1.2s y25.160004, speed0, HP20).
The old food headless replay used the old direct vitals API rather than the
V2 action adapter, explaining why that earlier test could pass.

## Surgical fix and trace

`v2_physical_slices` computes full slices from precisely the existing
0.05**f32** time quantum. When an integer multiple rounds back to the exact
actual f32 frame duration, that many whole existing sweeps are used; an
artificial representation tail is not given to the collision loop. A genuine
fractional f32 duration, even a one-ULP distinguishable remainder, is retained.
There is no broad epsilon cap, arbitrary dropped movement, or new gravity.
The .1 physical cap for unpowered motion, actual shorter slices, first input
edge consumption, action clock and vital observer are preserved. V1 still
returns directly to its exact previous path before reaching this change.

Optional native diagnostic (`ATOMIC_TEST_FALL_SLICES=1`) is emitted only for
unpowered V2 vertical movement/contact. It never changes controls or physics:

```
Atomic stream fall slice: {frame_dt,physical_dt,slice_index,slice_dt,before,after,velocity_in,velocity_out,grounded_before,grounded_after,health}
```

Time fields are seconds; feet coordinates and displacement are in blocks;
vertical speeds are current Atomic blocks/s, not donor Java tick units.
No archive, screenshot or user save is embedded in the repository.

### GREEN (candidate release, headless real movement)

The exact natural-column RED test and the two additional controlled real V2
comparisons passed (**3/3**): natural seed42 water and air, and the archived
pillar's solid side/floor collision at .2s frame time (retaining .1s physical
cap) plus zero-time grounded contact. Across the original archived column the
three V2 partitions match the old physical baseline exactly in position,
vertical speed, actual health and grounded state at every sample. All reach
y17, HP14, non-flying, after 0.9s of simulated physical movement.

Example actual final two-slice trace with render dt=0.2s, physical dt=0.1s:

| Slice | dt | y in → out | speed in → out | Ground/HP after |
|---|---|---|---|---|
| 0 | 0.05f32 | 18.240002 → 17.245001 | −19.2 → −20.4 | airborne / 20 |
| 1 | 0.05f32 | 17.245001 → 17.0 | −20.4 → 0 | grounded / 14 |

`survival::vitals264::v2_physical_slice_count_preserves_rounded_full_ticks_and_real_remainders`
passed: rounded multiples 0..40 yield their exact number of full sweeps with
no synthetic tail, and tested genuinely fractional inputs reconstruct their
actual f32 duration (including a real one-ULP remainder). This fixes the
synthetic extra steps, not a new universal tolerance for all geometry.

Independent parse of the green diagnostic found 54 stationary archived-column
rows (18 each for .05/.1/.2-capped render partitions), every actual slice
exactly `0.05000000074505806` seconds; all three real y17 contacts had HP14 and
velocity −20.400005→0. Full candidate release lib suite **461 passed, 0 failed,
1 ignored** (257.69s, `RUST_TEST_THREADS=2`), including all old controls-flight
and dry-jump tests, the previous natural food/seed2792 replay, air, legacy save
and collision regressions. Feature-off full and additional real native Linux
food acceptance are separate runs; Windows must be rerun on the integrated
candidate, without modifying the driver or its timeout.

Native command on an isolated disposable test desktop:

```sh
ATOMIC_TEST_FALL_SLICES=1 python -B .github/atomic-seeded-window.py /absolute/path/to/Atomic ./empty-food-evidence --loop food
```
