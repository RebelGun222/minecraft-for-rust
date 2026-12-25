# Atomic dedicated published-preview upgrade probe

A standalone **post-publication** Windows PowerShell 7 check. It changes no
repository, release, account, installed profile, registry setting, network
routing or updater configuration. Do not run the live probe until the exact
candidate has already been published with the user's/root's approval.
This is separate from the branch CI local staged-selection test: it does not
seed the updater store, stage a binary, supply a mock feed, copy the candidate
EXE or change any proxy/host. The real historical launcher must fetch the
published release itself.

## Dry verification (safe before approval/publication)

    pwsh -NoProfile -File ./Test-PublishedPreviewUpdate.ps1 -DrySelfTest

Pure synthetic **metadata only** tests check exact tag/asset/channel/digest,
unsigned size, canonical tag, precedence of newer eligible offers, duplicate
tag rejection, and malformed-feed boundaries. No network, OS GUI or remote
action is involved. PowerShell parser plus this contract test were run
locally. These are not evidence of a published release or a Windows run.

## Actual post-publication invocation

Use exact release metadata from the already-tested CI artifact, never a
locally rebuilt substitute:

    pwsh -NoProfile -File ./Test-PublishedPreviewUpdate.ps1 -ApprovedForPublishedTest -Tag 'atomic-integration-26.4-win-<N>' -ExpectedSha256 '<64 lowercase hex characters from CI>' -ExpectedSize <verified exact number of bytes> -HistoricalExe 'C:\path\to\historical\Atomic-26.4-Preview.exe'

Optional argument -MesaArchive 'C:\path\mesa.7z' accepts ONLY the already-pinned
runner Mesa archive SHA-256
c84f03ab5732298821e9d72c9d459f5301a1f1a98ce9a195f0e5fabfc8056d08
and extracts only the three known DLLs into the UUID-scoped starter directory.
No Mesa DLL is copied into the real update store, even after download. Thus
on hosted virtual-GPU runners the downloaded candidate may still lack an
adequate native OpenGL backend; the probe reports failure/non-pass in that
case, never seeds its store or alters Windows DLL search to make it work.
For manual execution, a Windows machine with supported native graphics is
preferred; omit Mesa when it is unnecessary. No driver is installed.

By default the public prerelease must have been published within 24 hours;
change deliberately with -MaxAgeHours (maximum 168). The isolated root,
under RUNNER_TEMP or the ordinary temporary directory, is retained with
result.json, anonymous metadata JSON, original production stderr and the
candidate downloaded by the actual launcher.

## Gates

- The original historical #5 is pinned to 6,068,224 bytes and SHA-256
  e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef.
- Anonymous read-only GitHub exact-tag endpoint must show non-draft,
  published dedicated prerelease, correct asset name/state/browser URL and
  CI digest/size. Freshness checked against UTC. Anonymous first-page
  ?per_page=30 feed must select the target according to the historical
  #5 production offer algorithm. A newer eligible build is a separate
  superseded non-pass result. If the requested tag itself is absent, mark
  BLOCKED even if another eligible tag is visible.
- Before running #5 the production store must not exist. Only #5 is copied.
  Real startup polling, actual GitHub Releases download, production pointer
  and digest-verified PE activation must produce the new matching title from
  the exact expected executable path. The historical starter exits and
  its supervisor must finish with a live candidate. This probe does not
  provide readiness tokens or manipulate the selection file.
- Real Home Play must create a distinct process from the downloaded binary,
  reach Title, respond to a genuine mouse click to Solo and Esc back to
  Title, then close normally. The downloaded bytes and selection are
  rechecked, and synthetic roaming/local stable/Minecraft guard trees and
  preview save/profile must remain unchanged.
- Only fixture-scoped processes are stopped on cleanup. No release is ever
  removed, created, modified, or uploaded by this script.

## Outcomes / exit status

| Exit | Result | Meaning |
| --- | --- | --- |
| 0 | PASS | Real downloaded candidate matched CI SHA/size, native title and responsive Play succeeded |
| 3 | BLOCKED_* | Absent release, not recent, not an admissible release or unobservable anonymous feed |
| 4 | SUPERSEDED_* | A more recent eligible release already wins or is observed during the test; no action on it |
| 1 | FAIL_* / FAIL | Metadata mismatch, native failure, unexpected selection/bytes or synthetic guard change |

An invocation without explicit approval is refused before any network
request; validation errors also fail. All non-pass statuses must remain
non-pass in CI/manual reporting. No live invocation or publication was
performed while preparing this script.
