# RU menu translation provenance — Java Edition 26.4 final

This **developer-only, opt-in** audit compares actual Atomic UI evidence to
specific official language keys. It is not game code, a resource pack, a
redistribution of Mojang assets, or a dependency of the game's startup/build/CI.
It does not establish screen placement, enabled conditions, English wording,
pixel equivalence, implementation completeness, or actual Java runtime parity.

## Immutable public source chain

Discovery was through Mojang's public
[version manifest](https://piston-meta.mojang.com/mc/game/version_manifest_v2.json).
The entry is `26.4`, type `release`, release time
`2026-12-08T09:55:40Z`, not 26.4.1. The verifier does not request the mutable
manifest again. The three exact pinned objects are:

| Object | SHA-1 | bytes | source |
|---|---|---:|---|
| Version JSON, 26.4 | `939140a66838424aa7b3e2e2457bdfba2577f29c` | 47,942 (measured) | [Mojang version JSON](https://piston-meta.mojang.com/v1/packages/939140a66838424aa7b3e2e2457bdfba2577f29c/26.4.json) |
| Asset index, id 36 | `0ce67b61b37acccf33b9851b92095c2b8343f9a9` | 626,816 (official metadata) | [Mojang index](https://piston-meta.mojang.com/v1/packages/0ce67b61b37acccf33b9851b92095c2b8343f9a9/36.json) |
| `minecraft/lang/ru_ru.json` | `6daa46d0e8f5cbaa19d34002cb291ffc48a2a220` | 788,847 (official index) | [Mojang object](https://resources.download.minecraft.net/6d/6daa46d0e8f5cbaa19d34002cb291ffc48a2a220) |

All three lengths and digests are checked **before** their respective JSON
objects are trusted; version id/type, declared index URL/id/hash/size, and only
the exact RU object record are checked independently. SHA-1 is the publisher's
content address, not a claim of modern digital-signature security. The original
version metadata SHA came from the manifest; its byte length was measured.
Only those three hardcoded HTTPS URLs are allowlisted; redirects, alternate
encodings, oversized/truncated responses, unknown source pins, bad digests and
wrong dependency pointers fail closed. No account, authentication, Minecraft
installation, JAR, graphics, audio or other asset is requested. The JSON content
is read transiently and no dictionary/cache is created or written.

The mapping [locale-keys264.tsv](locale-keys264.tsv) deliberately contains only
semantic control ID, observable field, and official translation key. It does not
contain the official translated dictionary or copied assets. It is a bounded
sample of known mappings against the product API as of `321f4b4`, not a count
of every game UI control. It may be refined explicitly as stable semantic IDs
are added. The scope excludes dynamic world names, info/status text, combined
label/value formatting and unknown key/field relationships.

## Run

Python 3.10+ (standard library only). No implicit network call:

```sh
# Developer explicitly authorizes the three bounded public GETs; verifies the
# source chain and that all mapped language keys exist. No UI match claimed.
python tools/menu-locale264/verify.py --online

# List only our semantic mapping and keys, no network or official values.
python tools/menu-locale264/verify.py --list-keys

# Compare real post-present Atomic RU frame receipts from a native run.
python tools/menu-locale264/verify.py --online --receipts path/to/native-events.log
# Or the saved screenshot-bound receipt list from the native harness:
python tools/menu-locale264/verify.py --online --receipt-json path/to/menu-outcomes.json

# Optional externally approved existing cache; no network or cache writes.
# Must contain 26.4.json, 36.json, ru_ru.json with the exact pinned bytes.
# Do not place it in the repository or distribute it.
python tools/menu-locale264/verify.py --offline-dir /external/qa/cache --receipt-json path/to/menu-receipts.json

# Optional directly observed RU labels/tooltips (e.g. verified screenshot
# transcription), UTF-8 TSV with header id<TAB>field<TAB>value.
python tools/menu-locale264/verify.py --online --observed-tsv path/to/actual-observations.tsv

# Optional custom mapping, only when the semantic correspondence is reviewed:
python tools/menu-locale264/verify.py --list-keys --map path/to/reviewed-map.tsv
python -m unittest discover -s tools/menu-locale264 -p 'test_*.py' -v
```

For native observation, only RU frames are read. The independent mapping field
is either **label** (visible button text) or **tooltip** (actual hovered icon
tooltip). A receipt without an explicit tooltip field does not prove tooltip
text; an icon's label/narration value is never substituted. In particular,
the title and pause Friends and accessibility/language icons are not translated
by pretending their button labels are their tooltips. A separately observed
tooltip may be supplied in TSV. This is receipt-based text checking, not OCR;
review the corresponding raw PNG when validating on-screen appearance. Values
are compared exactly, including punctuation and Unicode; no normalization,
fallback or string guessing. All observed variants of one mapped field must
agree. Unseen controls are counted as unobserved, not passed. A regular
comparison accepts partial coverage only if at least one value was witnessed;
use `--require-complete` when the evidence should cover every mapped field.

The compact JSON output reports mapped count, verified source keys, matched,
mismatched, missing source keys and unobserved fields. Mismatch entries include
only semantic ID, field, key and reason, not the official/observed payload or
raw frame content. Exit 0 means source-key validation (source-only mode) or all
observed mapped values matched; exit 1 means a missing key, mismatch, no actual
observations, or incomplete evidence under `--require-complete`. Exit 2 means
misuse or invalid source/input. No claim about geometry or unsupported functions
follows from a language-key match.

## Independent geometry/behavior evidence

- [26.4 final release notes (8-Dec-2026)](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4), UI / Friends / Other Players sections: icon order change, multiplayer-only availability, keyboard navigation and changed icon names.
- [26.3 final (15-Sep-2026)](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3), World Options section: general/multiplayer categories, former LAN position.
- [26.2 final (16-Jun-2026)](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2), Friends list title/pause and opt-in; [Mojang correction on P2P](https://www.minecraft.net/en-us/article/friends-list-for-java-edition).
- [1.19.4 release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-19-4), create-world Game/World/More tabs: historical reference, not 26.4 exact layout proof.
- Horizon **third-party donor** pinned to
  [fdbb47cf967baeb810516332a19c79716f27cc39 title layout](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/preset_buttons.rs#L31-L231)
  and [pause layout](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/game/interface/screens.rs#L137-L288).
  This is the donor's modeled geometry. Its Friends action is not Mojang's service.
  No original 26.4 full-menu capture or original Java execution is claimed here.

## Validation

Offline tests use only synthetic hashed JSON/TSV/receipt bytes; they exercise
exact byte size and digest rejection for each object, rejecting incorrect
dependency pointers even with valid hashes, external cache reading with the
online reader disabled, non-allowlisted URL and redirect rejection, duplicate
mapping rejection, exact Unicode punctuation edits, real tooltip-field versus
label separation, filtering EN data, and reading saved native frame-list
receipts. The synthetic inputs are not a game acceptance witness.

Measured validation on the separate candidate, 2026-12-26:

* Offline suite: 6/6 passed (0.008 s on the test machine).
* Explicit live source-only CLI: all 3 public objects verified, 49/49 mapped
  source keys exist. This is not a test of labels in a running game.
* Independent replay of the historical, real Windows F084 native
  `survival-2-menu-receipts.json`: 19/49 matched, 18/49 mismatched,
  12/49 unobserved, 0 missing source keys. This is old product evidence,
  not current candidate evidence or a claim that all current menus differ.
  All icon tooltips without explicit observations remained unobserved.
  This proves the checker can flag historical real discrepancies instead
  of passing merely because the key exists.
