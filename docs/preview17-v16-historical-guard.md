# Independent previous Preview #17 → candidate fresh v16 historical guard

This is a dev/CI-only **new local test**, not an updater, publication, or
stable-channel change. No extra production launch mode, artifact name or
user-world access. It depends on actual candidate `ATOMIC_V16_GUARD_DIR`
export from the current native gameplay suite (one post-excavation file,
previously reloaded twice), not a headless/synthetic substitution.

## Exact archived prior executable

Repository `RebelGun222/minecraft-for-rust`, ID 1502503760; workflow
`.github/workflows/atomic-integration.yml`, #17 run **51832202104**, source
commit `84632924c6750d13157ffa6acd511766f436a7da`, tree
`6b83f946430953084831edbbf932ec6fc471d255`. Local exact source tree is
`b8d95d1919fd01daf5eab9e2b5b1ca4dbb7931f5`.

The official run finished green on Windows (job 160243388015) and Ubuntu.
Exact artifact **17868325825** is pinned in `tools/preview17-baseline-pin.json`.
ZIP: 2,502,235 bytes, SHA-256
`2bb4fb727f2b44cde45d48168ec88919dfdf8ef09b62160da8d725f71d4b653a`.
PE: 7,995,904 bytes, SHA-256
`1e210c686f0dc6563afddcccf49ef2f17a8c328b061c37c577be3d2a69c5a8cf`.
Retention is bounded to 14 days; expiration/unavailability blocks this
historical gate. Never silently substitute another artifact.
No #16 failed-run artifact, guessed SHA, arbitrary URL, release fallback or
rebuilt executable is admitted. `preview17_baseline.py` deliberately reuses
the established known-origin bounded GitHub reader and exact one-file ZIP
verification, but additionally verifies run success and unique run-scoped
artifact before downloading. Only the exact pinned `Atomic-26.4-Preview.exe`
can be written to a new `history-17` file. No credential enters the game.

## CI integration snippet (review/activate separately, not applied)

In the separate tokenized retrieval step, before native gameplay:

```powershell
$historical17=Join-Path $env:RUNNER_TEMP 'history-17/Atomic-26.4-Preview.exe'
python -B tools/preview17_baseline.py --output $historical17
if ($LASTEXITCODE) {throw 'Exact successful official #17 required'}
```

Set retrieval step id `prior17`, Windows-only, `continue-on-error: true`,
so independent native scenarios still run. Set native step env
`ATOMIC_PRIOR17_RETRIEVAL: ${{ steps.prior17.outcome }}`.
Only this retrieval step receives `ATOMIC_CI_READ_TOKEN: ${{ github.token }}`.
In the existing Windows native step, after `live.ps1` has exported the actual
v16 writer (and before its unique export directory is cleaned), run a fresh
PowerShell process. Do not rely on an environment variable persisting between
unrelated Actions steps; the export pointer currently belongs to the native
step. The guard can run independently after the existing #12 guard as long
as the actual v16 export still exists. Do not suppress failures.

```powershell
try {
    if ($env:ATOMIC_PRIOR17_RETRIEVAL -cne 'success') {throw 'Exact archived #17 unavailable; rollback gate BLOCKED'}
    if (!$env:ATOMIC_V16_GUARD_DIR) {throw 'Actual candidate v16 export absent'}
    $historical17=Join-Path $env:RUNNER_TEMP 'history-17/Atomic-26.4-Preview.exe'
    pwsh -NoLogo -NoProfile -File ./.github/preview17-survival-v16-guard.ps1 `
      -HistoricalExe $historical17 -Candidate $env:ATOMIC_TEST_EXE `
      -ExpectedHash $env:EXPECTED_HASH -ExportDir $env:ATOMIC_V16_GUARD_DIR
    if ($LASTEXITCODE) {throw 'Actual archived #17 v16 refusal not verified'}
} catch { $failures.Add("Historical #17 Survival refusal: $($_.Exception.Message)"); Write-Warning $failures[-1] }
```

No existing `.github/live.ps1`, updater, stable or #12 historical guard is
modified by this new script. Retrieval metadata tests are synthetic and
cannot replace the actual official pin. Pure checks:

```sh
(cd tools && PYTHONDONTWRITEBYTECODE=1 python -m unittest -v test_preview17_baseline.py)
pwsh -NoProfile -File .github/test-preview17-survival-v16-guard.ps1
# Optional independent real headless writer files for dry predicate tests only:
pwsh -NoProfile -File .github/test-preview17-survival-v16-guard.ps1 \
  -V15HeadlessFixture /path/to/old-v15.json -V16HeadlessFixture /path/to/new-v16-headless-post-excavation.json
```

## What the actual native guard tests

1. Strict verified local PE and Mesa, zero-token/offline-loopback synthetic
   profile beneath a unique runner temp root. Stable controls (Atomic and
   `.minecraft` canaries and stable updater), old preview settings/default
   Creative save and empty preview update store are protected before launch.
2. The exact archived #17 binary creates its **own actual supported v15**
   through real Play → Solo → Survival → first F5. It is not a fake amended
   version field. Its geometry format and all companion counts are verified;
   exact same old executable reopens and F5 actually rewrites the identical
   bytes with a fresh mtime. The archived writer's actual old copy is retained
   in a protected separate witness and `survival.pre-v16.json` neighbor. The
   latter is test-only safety canary, not a fictional migration backup.
3. Source check at the exact old remote ref: `atomic-client/src/survival.rs`
   blob `1b9b41acd60efb23b2d1dcc8e824aa8ee4bc553a`, lines 82–98 and
   1404–1445, has `deny_unknown_fields` and **no** `stochastic_ore_rng` field;
   serde parse occurs before version gate. `survival_app.rs` blob
   `edfbb73eb4ee23dc09be471920a495e15467503d`, lines 987–1004 and 1588–1596,
   routes parse error to error screen rather than gameplay. `app.rs` blob
   `bd35ed22ed14e38487c11408f6b79dcbbafafca5`, lines 212–229, renders the real
   heading, error and Esc help. Expected v16 refusal is therefore the
   `unknown field stochastic_ore_rng` prefix, **not** unsupported version.
4. Independent negative control adds only the actual v16 RNG field to the
   exact prior writer's v15 JSON bytes (no change to other fields). Both the
   negative and actual v16 copy must show matching nonblank client heading,
   fixed initial error text band and Esc fingerprints, distinct from healthy
   frame. The detail prefix excludes only trailing variable serde column
   digits; repeated F5 on the same file also compares the full visible band.
   Native HWND screenshots are retained under the disposable runner root;
   if PrintWindow fails, capture only verified foreground client bounds or
   fail. No cloud OCR, external service, arbitrary desktop screenshot or
   inferred success from exit code. F5 does not dismiss rejection, actual
   Esc returns to Title, normal close reaches existing launcher ready marker.
5. Every protected local/roaming/stable/preview-update/old-v15 witness file's
   exact path, size, attributes, SHA and last-write timestamp stay unchanged
   through refusal/F5/Esc/exit; directory roster and attributes are retained
   (directory timestamps are not file witnesses). Reuse the proven #12 exact
   live named empty lock witness; after process exit hash the real lock bytes.
   The current v16 source export, original prior artifact, own executable
   copy and candidate PE are never modified. No deletion of actual user data.

Local verification only: Python negative tests and PowerShell pure contracts
verify exact pin and synthetic fetch/negative cases. Native Windows #17→v16 result
is **unverified until the actual pinned successful binary runs this guard**.
