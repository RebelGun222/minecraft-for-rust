# Updating the installed Windows client from GitHub

For the initial installation, extract the complete ZIP and run
`minecraft-rust.exe`. From the title screen choose **Enable GitHub Updates**.
There is no update network request before that opt-in. The client then
checks on launch and stages a newer verified build automatically in
`.rust-updates`; it restarts only after **Restart to Update** is clicked.
**Disable Auto-check** stops future checks. **Restore Previous Build** goes
back to the last selected build, or the bundled launcher binary if there was
none. Keep the original root EXE: it remains the stable launcher. Do not copy
executables out of the side-by-side update folders.

The updater accepts only a published `rust-win-<build-number>` release in
`RebelGun222/minecraft-for-rust` with a
`minecraft-rust-windows-x64.exe` asset. A fresh standalone ZIP (build 0) can
accept any valid release with a positive build number. Release JSON is read
from the repository's [GitHub Releases API](https://docs.github.com/en/rest/releases/releases).
Downloads are limited to HTTPS, bounded in size, and checked against the
GitHub-reported SHA-256 digest and Windows x64 GUI format. This trusts the
repository maintainers and GitHub; it is not Authenticode signing. No GitHub
credentials are needed. Drafts and source archives are ignored.

A verified executable goes alongside the old one; the updater doesn't replace
the stable launcher, touch Java saves, edit launcher profiles, or change
textures. If a candidate process exits or fails to present the title screen
within 30 seconds, the stable launcher rolls back to the previous selection.
This does not detect errors after the title screen opens. The CI rollback smoke
exercises the process handoff without network, a public release or a real
gameplay session.

## Publishing a candidate for users

The Windows CI build compiles a monotonic build number and produces the
standalone update EXE plus `UPDATE-TAG.txt`. From the audited Windows CI
artifact, publish the raw file using the exact tag in that text file,
targeting the tested port-branch commit. Keep the EXE filename unchanged.
A preview may be a GitHub prerelease; it still has to be published, not a
draft. Unrelated repository releases do not join the update channel.

CI only builds and verifies the artifacts. It does not publish releases or
tag commits on its own. No first release was created by this change.
