# Food route: one acknowledged real placement request at a time

Driver-only follow-up to physics commit `935b633e87bb17280f07260b0ab8c7959147c762`.
No Rust/game physics, workflow, waypoint, reach, damage, inventory rules, food
rules, existing attempt bounds or scenario success predicates are relaxed.

## Actual failure and isolation

The first local Linux run of the fixed physics candidate reached genuinely
acquired ingredients, crafted stew, and four earned pillar placements, then
failed the **existing strict placement gate** at y20 before the fall. Exact full
native event log SHA-256
`0d391ca02da2cc3c526fbee6fc4afc684463643c23d21516d356a6d8faf513c5`,
zero-based lines 1336–1344. Three **separately consumed** game pointer entries:

1. Expected Planks `[3,19,12]`→`[3,20,12]`, `changed=false`.
2. Same expected anchor/destination, `changed=true`; motion placed and actual
   sight y21, new support ray `[3,20,12]`→`[3,21,12]`.
3. A later real RMB edge at that **different** target, `changed=false`.

The third contact is not accepted, even when non-mutating. The native world
clock logged six or seven frames per ~1s near the failure, and all three
pointer receipts collapsed press+release in an individual processed frame.
The old driver slept .08s, released, slept .09s and immediately rechecked
written transactions; it could issue a later press while the previous
transaction was still waiting for the slow render/input frame. The source
ordinary Survival placement is triggered by `binds.pressed(Use)`, not automatic
repeat on a held button; a true `place_against` also synchronously debits the
selected stack by one. These facts and the three consumed press edges locate
the extra **real driver request**, not an automatic extra block mutation.

An unchanged isolated stock-driver repeat on the *same* binary finished the
entire ordinary Linux scenario: nine earned pillars, real y17 HP14, actual
food17→20/saturation0→7.2, 4 bowls, HP20 saved/reopened, first-person animation
pixel witnesses. Its full log SHA-256
`8b00312a3e2772dcb92e255965f28c58c09c6c7957010ffd41d771ce3173fd29`
(the negative
log above remains retained). Native trace at contact: x2.5933, z12.4941,
y17.2775135→17, vertical speed −20.365696→0, grounded true, HP14. This is
independent actual evidence for the physics fix, **not** permission to replace
the first driver failure with a lucky retry.

## Coordination proof

The food driver alone now enables the already-existing post-present
`ATOMIC_TEST_HOTBAR` diagnostic in its disposable ordinary process. For each
physical table/pillar request:

- Verify current actual selected item/count and same expected target ray.
- Hold one real RMB request until the game explicitly observes a **separate
  held-down press** (`right_pressed=true`, `right_released=false`,
  `right_down=true`, active captured `Use`, selected slot and exact target)
  and emits one exact placement transaction. A truncated or pending line
  permits no additional physical request.
- A positive placement promptly releases Jump, then the driver physically
  releases RMB and requires a separate actual game release edge. False results
  still require that release before a retry. No extra target or action may be
  present in either interval. The actual hotbar is published after `next_frame`
  before the next loop's separately sampled release edge; this is a
  post-present fence for any placement-caused inventory update.
- Require the actual presented count to decrement exactly one on success or
  remain unchanged on rejection. A delayed old snapshot can precede the real
  debit, never appear after it; unexpected intermediate counts, other items,
  other selected slots, duplicate transaction/press or wrong target fail.
- Every rejected attempt requires a fresh same-target ray before another
  request, preserving the existing five jump attempts, six bounded requests
  within a jump and five-second actual receipt bounds. The normal supported
  center proof still requires the same four actual stable support rays at each
  newly placed layer. The final ordinary saved/reopened world must additionally
  contain exactly the nine expected Planks material cells `[3,17..25,12]`,
  all present in the block list, and no remaining Planks in inventory.

No game input has been injected through an API. All clicks, release, Jump, aim,
walking, crafting, eating, save and reopen use the unchanged native OS-input
entry and existing physical helpers.

## Verification

Receipt parser contract RED 0/4 → GREEN 4/4; includes delayed/truncated pending
line, exact native old race and unexpected foreign target (even false), duplicate
press/transaction, distinct release, unexpected intermediate count/reversion and
negative/positive count deltas. `test-atomic-food-waypoint.py` stayed green.
The existing survival-loop CI food job now runs both pure contract scripts
fail-closed before its unchanged native route and enables the existing
read-only fall slice trace. No native timeout or success predicate is changed.
Verify the actual archived old log if supplied:

```sh
python -B .github/test-atomic-food-placement.py --native-log /path/to/captured-full-events.log
python -B .github/test-atomic-food-waypoint.py
```

The complete coordinated ordinary Linux seed2792 test used the exact unchanged
physics binary SHA-256
`cfb627c2eba83c64f958b8928d23a37ed98b6c02b74f715bba0fb1bf13e22cf0`,
llvmpipe on an isolated private Xvfb native display, actual Play and Singleplayer.
No driver criteria were weakened and the full end-to-end scenario completed:

- 15 actual physical requests, 10 positive (table and exactly nine pillar
  blocks), 5 non-mutating rejects, all with separate consumed press and release.
  Each success debited exactly one in the actual presented inventory. The
  formerly failing y20 had two rejected same-target requests 6→6, then one
  positive 6→5; no unexpected target or duplicate succeeded or was discarded.
- Actual pillar fall contact x2.3730109,z12.4821987, y17.7351379→17.0, speed
  −19.820501→0 blocks/s, grounded true, HP14. Trace contains genuine acceleration,
  not the former stationary speed resets. Render frames during this actual
  drop had fractional physical slices (headless exact 0.1/0.2 proof is separate).
- Food17→20, saturation0→7.2, no immediate fabricated health change from eat;
  later actual regeneration to HP20 and 4 bowls after two ordinary reopens.
  Actual before/mid/after food pose crop differences 13,861 / 13,861 pixels.
- Exact persisted nine-cell pillar independently checked; no remaining Planks.
  Actual receipt JSONL SHA-256
  `d67135c0e389dbfb71b32099f2fa1e2507162c361ce5150a2fb2cb6179566feb`,
  outcomes JSON SHA-256
  `8ff528eac4838fea83dad9b85e01a5ce06debd55fd1790d6f8b569397abff01c`,
  complete native event log SHA-256
  `23570ff37086e7b779eab3a8f5a085b3d7412a74d2539768edd2b27e7f791e87`.

This is actual Linux software-rendered native evidence, not Windows execution,
user-GPU or Java-runtime equivalence. Independent Windows CI must still run
this exact coordinated driver; do not hide a different actual failure.
