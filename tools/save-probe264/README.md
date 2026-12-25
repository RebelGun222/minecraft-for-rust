# Atomic Java save inspection probe 0.1.0 (not shipped)

A standalone, deliberately narrow proof-of-inspection. **No Java 26.4 generated
world has been tested.** This does not open or import a Minecraft game, modify
worlds, infer palettes, or claim save compatibility.

## Scope and guardrails

- Accepts only an explicit absolute, dedicated, already-closed synthetic or
  authorized *byte-copy* directory, via `--authorized-copy`. Do not use any
  genuine player world or the original save path. Do not mount an original
  player world for this probe. The argument acknowledges this operational
  constraint; software cannot establish ownership/provenance from a path alone.
- Strictly reads `level.dat` (single gzip member, size bounds, exact named NBT
  framing, canonical Java CESU-8, max depth/nodes/array-list sizes, no duplicate
  names or trailing bytes). Requires integer `Data.DataVersion = 5136`;
  optional `Version.Id` / `Version.Name` cannot contradict it. Reports known
  field presence and unknown-field counts, not private NBT values or UUIDs.
  `version_history` and `singleplayer_uuid` shape/semantics are not inferred.
- Scans only `dimensions/minecraft/{overworld,the_nether,the_end}/region`.
  Requires the modern dimensions namespace; missing region dirs reported
  distinctly from empty headers. Each canonical `r.X.Z.mca` supplies exactly
  8192 bytes of header, no payload bytes (not even compression marker).
  Fail closed on bad file length, header/zero allocation, out-of-range or
  overlapping sector ranges, malformed/overflow filename, linked files,
  or bounded region count. One reported entry is an occupied header slot,
  not proof that its payload is valid or that a block is present.
- Unknown tags are never reserialized. Unknown/custom dimensions, entities,
  POI, player files, secondary data files, and `.mcc` payloads are **not read**.
  Other regular files within the scanned region directory are counted as skipped.
- No repair, write, conversion, migration, lock, game launching or world
  generation APIs. JSON only on stdout, errors on stderr. No launcher or
  game dependencies were changed.
- Refuses symlink/reparse paths; Unix hardlinked input files are rejected.
  Still require an isolated, quiescent byte-copy and an OS read-only mount/ACL
  (no concurrent untrusted renames, no hardlinks, no directory reparse points).
  On a writable ordinary filesystem reads may update atime; use read-only or
  noatime if atime immutability matters. File identity metadata checks are
  **not** a race-free sandbox against a concurrently malicious writer.
  Windows reparse branches are code-reviewed but not executed on Windows.

Fixed small-proof budgets: 8 MiB compressed level, 16 MiB decoded NBT,
64 nested levels, 200,000 tag/list nodes, 1,000,000 array/list length,
64 region files total. The limits are intentional refusal boundaries, not
Minecraft's theoretical maxima.

## Reproduce, offline after original dependency fetch

Rust Cargo lock includes exact versions and registry checksums.

```sh
cargo test --locked --offline
cargo build --locked --offline
cargo run --locked --offline -- --locate -513 512
```

All test fixtures are synthetic and use temporary directories outside any game
world. The independent subprocess test hand-encodes NBT rather than using
fastnbt's serializer.

For a separate manual CLI fixture (Linux shell):

```sh
sandbox="$(mktemp -d)"
python3 tests/make_fixture.py "$sandbox/input"
find "$sandbox/input" -type f -print0 | sort -z | xargs -0 sha256sum > "$sandbox/before.sha"
target/debug/atomic62-save-probe --authorized-copy "$sandbox/input" > "$sandbox/report.json"
find "$sandbox/input" -type f -print0 | sort -z | xargs -0 sha256sum > "$sandbox/after.sha"
diff -u "$sandbox/before.sha" "$sandbox/after.sha"
cat "$sandbox/report.json"
```

The Python helper generates a new directory only. It is an independent fixture
writer, not part of the read-only inspector. The fixture's MCA payload contains
deliberately invalid sentinel bytes; the proof is header inspection only.

To inspect another expressly authorized synthetic *copy* after following the
isolation rules, replace only the absolute input path. Never redirect JSON into
the input directory. On Windows, invoke the compiled `.exe` with the same
arguments and a fully qualified disposable directory. This is not a shipped
Atomic feature.

Fresh development environments without the pinned crate cache must first run
`cargo fetch --locked` from the official Rust package registry, then test/build
offline. No Minecraft assets or Java binaries are required for these tests.

## Verified facts and limits

- Mojang [26.1 release, World Storage](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-1)
  documents the modern dimensions/players layout and relocated data.
- Mojang [26.3 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3)
  documents `version_history` and generic block-state codec changes.
- Mojang [26.4 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4)
  documents pack 104.0/datapack 129.0, **not** a complete disk schema.
  The pinned Minestom 26.4-rv1 data constants used by the Atomic project list
  world data version 5136 (archive SHA-256
  e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb).
  No Java archive is included or needed here.
- The [PaperMC RegionFile specification](https://github.com/PaperMC/SectorTool/blob/master/SPECIFICATION.MD)
  describes sector framing. Native 26.4 layout must still be measured against
  a legitimate, independently generated disposable fixture.
- Not implemented: chunk compression/decompression, external .mcc resolution,
  actual region chunk NBT/section palette/height/light, player/POI/entity
  semantics, unknown datapack conversion, world import/export, round-trip saves.

## Sources and licenses

Direct dependencies, verified from downloaded crate manifests. All exact
registry versions/checksums are locked in Cargo.lock.

| Package | Version | Declared license | Source |
|---|---:|---|---|
| fastnbt | 2.6.3 | MIT OR Apache-2.0 | https://github.com/owengage/fastnbt |
| cesu8 | 1.1.0 | Apache-2.0/MIT | https://crates.io/crates/cesu8 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| tempfile (test only) | 3.27.0 | MIT OR Apache-2.0 | https://github.com/Stebalien/tempfile |

The inspection source is original; no Mojang code/assets or third-party
world data was copied. This private proof is not packaged or distributed.
A separate transitive dependency/license review is required before shipping.

## Local evidence (2026-12-25)

- `cargo test --locked --offline`: 10 unit tests + 1 CLI integration test,
  all passing on the cloud Linux executor.
- Independent Python fixture run: actual CLI executed twice; reports were
  byte-identical and a complete before/after SHA-256 manifest of the
  synthetic input files matched. Region -1,-1 / slot 1023 resolved to absolute
  chunk -1,-1, and its deliberately invalid payload remained uninspected.
- An optional syscall-tracing attempt was blocked by the executor's ptrace
  permission. Therefore no syscall-level claim is made; file immutability is
  verified by before/after content hashes (unit tests also compare file
  sizes/mtime) and the bounded read-only implementation.
- No native Java 26.4 fixture or Windows runtime was available/used.
