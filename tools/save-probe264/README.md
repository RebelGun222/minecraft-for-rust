# Atomic Java save inspection probe (not shipped)

A standalone, deliberately narrow proof-of-inspection. **No Java 26.4 generated
world has been tested.** This does not open or import a Minecraft game, modify
worlds, or claim save compatibility. The original 0.1.0 header-only command
is unchanged; a separate experimental 0.2.0 opt-in reads exactly one internal
synthetic chunk to validate the bounded block-state palette assumptions below.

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
  8192 bytes of header in default --authorized-copy mode, no payload bytes
  (not even compression marker).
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

## Experimental single payload (explicit opt-in only)

The new command accepts an absolute dedicated synthetic copy and an exact
vanilla dimension key plus signed **block** X/Z coordinates. The existing
Euclidean transform maps negative coordinates to the correct chunk, region,
local slot. It reads the copied level metadata and exactly one MCA header,
validates all allocation ranges/overlap, then seeks to the selected slot
only. If the slot is absent it is refused, not inferred as air.

* Record length includes one compression marker and excludes its own
  four-byte field. No read exceeds the selected whole-sector allocation;
  compressed payload cap is 255 sectors minus the record header. No
  neighboring record or sector padding is read. High-bit external flag and
  unknown compression (including LZ4/custom) are refused, without opening
  .mcc. Accepted synthetic scopes: internal gzip 1, zlib 2 and raw NBT 3.
* flate2 single-stream decoders are limited to 8 MiB + one detection byte,
  require exact encoded stream consumption and reject malformed/truncated
  streams or extra members. Existing strict NBT framing/depth/node/duplicate
  checks run before fastnbt. Chunk DataVersion must be 5136 and xPos/zPos
  must match the selected header slot.
* Only the source-confirmed modern sections / Y / block_states / palette / data
  shape is admitted. Missing sections or missing block_states, repeated Y,
  malformed palette fields or duplicate resolved states are refused. No
  inference of missing sections, air, lighting, biomes, generation,
  block entity/loot, conversion or private fields. At most 64 sections
  and 4096 palette entries per section; limits are deliberately restrictive.
* The same production registry264.rs and embedded registry-26.4.json are
  compiled into the dev probe, without linking the gameplay/GUI crate.
  Registry asset SHA-256:
  f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5.
  Each entry is a modern lowercase `id` with optional string `properties`,
  a compact string, or a single empty-name string wrapper. Explicit
  properties overlay the pinned registry's actual default state; every
  resolved state must forward-map and reverse-map through the 1,311 blocks /
  37,840 states. Unknown properties/values/custom IDs and legacy uppercase
  Name/Properties are refused, never replaced with air. Reports explicit
  and defaulted properties separately; IDs are evidence, not disk IDs.
* Single-member palette must omit packed data, and resolves exactly
  4096 cells. Multi-palette compact data must be NBT LongArray, with
  max(4, ceil(log2(palette length))) bits per value, values never spanning
  long words, exact word count, all indexes in range, and zero unused
  high bits (deliberate conservative refusal boundary, not a Java parity
  claim). Reports every palette state/count and SHA-256 of all 4096 resolved
  IDs encoded u16 big endian in linear x + 16*z + 256*y order, plus six
  sampled indexes. No new save format is written.
* Default --authorized-copy mode remains header-only and reports
  chunk_payloads_read: 0. The optional command reports 1, never scans
  other region payloads. Runtime source opens input files read-only, writes
  nothing; as above use a quiescent isolated disposable copy.

Manual independent synthetic fixture (NOT a real Java 26.4 world):

    sandbox="$(mktemp -d)"
    python3 tests/make_chunk_fixture.py "$sandbox/input"
    cargo build --locked --offline
    find "$sandbox/input" -type f -print0 | sort -z | xargs -0 sha256sum > "$sandbox/before.sha"
    target/debug/atomic62-save-probe --authorized-chunk "$sandbox/input" minecraft:overworld -1 -1 > "$sandbox/chunk.json"
    find "$sandbox/input" -type f -print0 | sort -z | xargs -0 sha256sum > "$sandbox/after.sha"
    diff -u "$sandbox/before.sha" "$sandbox/after.sha"

The independent fixture has selected region -1,-1, slot 1023, a zlib
record, one singleton stateful oak log section and one alternating
stone/grass_block section (8192 decoded cells total). Another occupied
header slot contains invalid bytes and must remain unread, an .mcc sentinel
is never opened. No Java installation/world or assets are used.

## Verified facts and limits

- Mojang [26.1 release, World Storage](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-1)
  documents the modern dimensions/players layout and relocated data.
- Mojang [26.3 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3)
  documents `version_history` and the move from uppercase Name/Properties
  to lowercase id/properties, including compact default state IDs.
- Mojang [26.4 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4)
  documents pack 104.0/datapack 129.0, **not** a complete disk schema.
  The pinned Minestom 26.4-rv1 data constants used by the Atomic project list
  world data version 5136 (archive SHA-256
  e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb).
  No Java archive is included or needed here.
- The [PaperMC RegionFile specification](https://github.com/PaperMC/SectorTool/blob/master/SPECIFICATION.MD)
  describes sector framing. Native 26.4 layout must still be measured against
  a legitimate, independently generated disposable fixture.
- Independent exact-version source audit:
  [Go data 37050822 storage writer](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/storage/chunk_nbt.go)
  ([MIT license](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/LICENSE.md),
  [version constants](https://github.com/go-mclib/data/blob/3705082273ae2c6c46db30e988ea5bdc12ff88f4/version_gen.go))
  identifies 26.4 / protocol 778 / DataVersion 5136, writes integer chunk
  coordinates, sections with byte Y, lowercase id/properties, a packed
  LongArray with at least four bits per index and no crossing of word boundaries.
  Singleton palettes omit data. Raw git blob IDs for writer, version, license
  respectively: 7bc0d27a17ffbd6bc27c89fa08b9dce56ff65d9c,
  f936ebd3bf52c0ea87ca695f5153792f257bb344,
  ca631e349c4dc5e9d7869f1eb2e1d6154e67f4fa.
  Its writer can emit light-only sections without block_states; this narrow
  probe refuses them rather than guessing absent states. Go uses uppercase
  Status; the probe does not interpret status.
- Independent [Minestom 2026.12.08a-26.4 release](https://github.com/Minestom/Minestom/releases/tag/2026.12.08a-26.4),
  [Apache-2.0 AnvilLoader source](https://github.com/Minestom/Minestom/blob/2026.12.08a-26.4/src/main/java/net/minestom/server/instance/anvil/AnvilLoader.java),
  [license](https://github.com/Minestom/Minestom/blob/2026.12.08a-26.4/LICENSE):
  confirms block_states, palette/data, signed byte Y, lowercase id/properties,
  default-property omission, compact packing and namespace dimensions path.
  It writes lowercase status and reads compact strings and heterogeneous NBT
  list wrappers; legacy fields are separately recognized by that reader,
  but deliberately rejected here for exact 5136. The writer stores the
  configured instance level compound as gzip level.dat when nonempty; it does
  not itself construct Vanilla's Data envelope. Our Data.DataVersion guard
  remains unchanged; no full level.dat parity claim. Its loadInstance also
  creates level.dat_old: do not invoke it on originals.
- These are pinned, independently licensed **source traces**, not independently
  executed writer outputs. No explicitly licensed, anonymous, exact-5136
  public fixture was located in the reviewed sources. Neither writer was
  built or run; full dependencies may include third-party game resources,
  which were not fetched. The independent manual fixtures are source-informed
  synthetic NBT, not Minestom/Go output or a Java golden vector.
- Not implemented: external .mcc resolution, native Java 26.4 chunk-schema
  validation, LZ4/custom compression, height/light/biome/player/POI/entity
  semantics, unknown datapack conversion, world import/export or native
  round-trip saves. Synthetic byte inspection is not byte parity with
  real independently generated Java 26.4 data.

## Sources and licenses

Direct dependencies, verified from downloaded crate manifests. All exact
registry versions/checksums are locked in Cargo.lock.

| Package | Version | Declared license | Source |
|---|---:|---|---|
| fastnbt | 2.6.3 | MIT OR Apache-2.0 | https://github.com/owengage/fastnbt |
| cesu8 | 1.1.0 | Apache-2.0/MIT | https://crates.io/crates/cesu8 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs |
| serde (already locked; now direct) | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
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

## Experimental payload local evidence

- cargo test --locked --offline: 16 unit tests and 2 actual CLI integration
  tests passed on cloud Linux (including all old header-only tests).
- New tests cover gzip/zlib/raw, valid singleton, 2/16/17/33-entry compact
  packing and signed-word/final-word boundaries, state/property mismatch,
  malformed NBT/record lengths, unknown/external compression, truncated or
  extra compressed streams, checksum corruption, decompression budget,
  absent slot, overlapping allocations and unchanged input bytes/mtime.
- Independent hand-encoded CLI fixture checks oak log axis x (ID 139),
  stone (ID 1) and grass_block snowy false (ID 9), full section digests,
  unchanged source files and deterministic output. Neither independent
  synthetic encoding is a native Java reference sample.
