# Miniquad 0.4.8: reproducible registry source + narrow platform patches

- Registry package `miniquad-0.4.8.crate`, SHA-256
  `2fb3e758e46dbc45716a8a49ca9edc54b15bcca826277e80b1f690708f67f9e3`
  (both project lockfiles previously identified this exact package).
- Upstream VCS metadata: `cc6f8d1f5056eef6c4abb34b2bec376e0e262a9d`.
- Source: crates.io cached exact version; Cargo package license `MIT OR Apache-2.0`.
  Both original LICENSE files included. The upstream snapshot commit has 70
  byte-preserved files (all compile sources, Java/JS platform integration,
  manifests, lockfile, build script, required README and licenses/VCS metadata).
  Project-independent GitHub workflows, examples and release/demo artifacts
  are not included. `src/default_icon.rs` is an upstream required Rust module.
- Upstream snapshot: `46a3132b680519451f3d447214ac046dfd474287`. The subsequent
  original Win32 patch is reviewable independently from it. That patch made no
  change to raw `WM_INPUT`, WM_MOUSEMOVE, WM_BUTTON delivery, keyboard, simulation,
  renderer, or Linux/other platform backends. The later, independent Ctrl+A
  text normalization below is the only added X11 change.
- Source pin in **both** standalone Cargo workspaces uses the same local
  relative path patch. The lock entries retain version and dependencies,
  eliminating only registry source/checksum because the Git tree now pins
  the package.

## Why patch the native owner

Miniquad's original Windows `ClipCursor` used the full client and unconditionally
reapplied on WM_MOVE/WM_SIZE. Macroquad 0.4.14 Stage::update enqueues grab
every frame (including false while ungrabbed). A second application-side
clip owner thus competes every frame and can undo focus loss. The Win32
backend alone now owns its exact installed rectangle, checks the native
window's active/foreground, GUI thread/process, keyboard focus/child, and
system modal/minimized status. It releases only an exact matching remembered
clip; noncaptured/never-owned windows (launcher/title) make no clip changes.
No cursor warp, synthetic input, global/window subclass hook or focus forcing.
Explicit ordinary Survival/Creative only opt into an interior client inset
of 32px, intersected with the monitor working area and checked against own
native HWND at its corners/centre. Practice retains the prior full
dimensions with safer ownership/release. A changed foreign rectangle is never
overwritten. Win32 offers no atomic ownership token for its desktop-wide clip;
matching the recorded rectangle is the ownership evidence available here.
The steady path validates own foreground + actual clip each frame, recomputes
geometry and hit test on invalidation by native size/move/focus/modal events,
mode change, or at most every 250ms. No performance claim without native timing.
Cleanup on focus loss, minimize, WM_CLOSE/WM_DESTROY/WM_NCDESTROY, modal entry,
normal uncapture, and before native window teardown. GetClipCursor failure
retains our receipt for retry, never guesses another app's clip.

## Verification

`python -B .github/atomic-seeded-window.py EXE evidence/edge --loop capture-edge`
is a separate Windows-only, new ordinary seed42 profile with no driver
captured-pointer recenter fallback. It must actually reach all four inset
edges through relative OS movement; raw yaw must continue when X is clamped;
default L/R pressed/released must reach the game at each edge. It also tests
the driver's own temporary task-switch window, pause, ordinary mining and
placement from earned dirt, save/reopen, Save & Quit and Quit Game, with full
unconfined virtual desktop clip after pause/exit. Full armor/food routes can
disable their older diagnostic recovery with `ATOMIC_POINTER_VERIFY_ONLY=1`.
Native Windows execution is the acceptance gate, not inferred from local tests.


## Narrow X11 Ctrl+A text normalization

X11's existing character path derives Unicode from the keysym returned by
`XLookupString`; it can emit an ordinary "a" when the key event carries Ctrl.
Win32 `WM_CHAR` instead emits U+0001 for Ctrl+A. The later patch normalizes
**only** KeyCode::A with Ctrl and without Alt/Super to that same U+0001 text
token before Macroquad's unmodified char queue discards modifiers. The key
event, all other characters/shortcuts, release/mouse events and renderer
are unchanged. Atomic's real text editor interprets the token in event order
as Select All and does not insert it; genuine adjacent text is retained.
An isolated unit checks the actual callback helper. Native Windows/Linux
ordinary menu editing remains the acceptance gate.
