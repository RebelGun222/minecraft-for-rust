# Atomic: automatic local texture pack, never redistributed

The user places `Faithful 32x - 26.3.zip` in the game's own
`%LOCALAPPDATA%/Atomic/standalone/resourcepacks` once. The existing Atomic game
process (not launcher) looks for it with no click and reads an allowlist of
block and item PNGs for features it already renders. No network, foreign
.minecraft paths, JAR, Java world or model imports, sound, font, GUI, extraction
or redistribution. The archive is treated as data only. Using the local
folder is not a grant to distribute it; the upstream license continues to apply.

## Approach

Use a maintained ZIP library with only Store/Deflate and a bounded,
read-only central-directory preflight; do not write an extractor or walk a
ZIP filesystem. Use separate nearest-filtered textures per face/icon as in
809. An atlas rewrite is unnecessary and risks bleeding or reprocessing
our original pixels. Split rendering keys from Material and inventory IDs,
so saved data and rules stay byte-compatible.

Windows common rename suffixes ` (number)` are eligible only if the name
otherwise matches the exact expected package; prefer the exact canonical
name and show what actually loaded. Do not select unrelated ZIP. A damaged
canonical package is visibly rejected, without silently opening another or
preventing play. If one admissible texture is missing or malformed, keep
other valid textures and use the explicit original fallback for that key.
Validate regular files and directory, known image filenames, duplicate
expected entries, byte/dimension/count bounds, and valid pack descriptor.
Never extract a path from the archive.

Artwork resolution for each concrete visual key:
1. exact optional own Atomic PNG or the corresponding original embedded own PNG;
2. the corresponding read-only local-pack PNG;
3. that face's original Atomic placeholder (mesh/cube/vector fallback for items).
Placeholder aliases in 809 are not exact art. Preserve the existing
`resources/ground.png` behavior and six tracked tiles. Keep local texture RGBA
and source resolution; draw lighting normally. No change to existing world
creation, FOV, menu visuals, IDs, player rules or launcher.
