# Craft probe 26.4 — developer audit only

Copy this directory into tools/craft-probe264. It is not a runtime asset,
Cargo module, production integration test, or release dependency. Do not copy
fixtures.json, source archives, target directories, or the temporary exported
checkout. The fixture (5.4 MiB) is generated deterministically and lives only
in memory for smoke or in the disposable directory for the Rust probe.

## Run

Python 3.10+ and Git are required; full mode also needs the project's pinned
Rust toolchain and Cargo dependencies. From tools/craft-probe264:

    python run_probe.py --sources /path/to/pinned/facts --mcmeta /path/to/pinned/mcmeta --smoke

This verifies the selected Git tree's actual recipe registry, matcher and
source pins and independently generates the 14,760 case fixture in memory;
it does not compile or claim Rust execution. For the full matcher check:

    python run_probe.py --sources /path/to/pinned/facts --mcmeta /path/to/pinned/mcmeta

Outside the Git project pass --checkout /path/to/Atomic. The checkout defaults
to Git toplevel when installed in its tools directory. --revision defaults
to HEAD; pass a reviewed Git revision/tree explicitly to replay an older
release. The seven audited matcher/registry/recipe blob SHA-256 values must
match summary.json exactly, regardless of branch or commit ID. A new matcher
requires a deliberate review/update of the summary, never bypass the pins.

The full runner exports selected **committed** Git tree paths
atomic-client, third_party/rc-world and the compile-time source fixture
.github/live.ps1 (its script is never executed) into a fresh OS temp directory.
It rejects unsafe/special archive entries; adds only the test harness and
one cfg(test) module declaration to the temporary copy; writes the fixture
and expected/measured JSON only to that copy; then runs:

    cargo test --locked --lib raw_mcmeta_bounded_differential -- --nocapture

Cargo target is also temporary. Original checkout, dirty working files,
existing CI, releases and source archives are not edited. Temporary output
is cleaned up. The measured JSON must equal the pinned rust section of
summary.json, including zero known mismatches in the corrected candidate. The original 34-difference baseline is preserved byte-for-byte in `summary-before-padding.json` (SHA-256 `a0c800d253228d59442afa748f9fbe69958314a0f632580745a87920b7478e65`). Pass `--historical` to use its original tree and pins, or explicitly select an equivalent historical revision. Both variants use the exact same independent fixture SHA-256 and generator; no oracle or witness changes. Cargo may need locally
cached dependencies or the normal Cargo access to obtain them; set
CARGO_NET_OFFLINE=true if already cached. --smoke needs no Cargo.

## Pinned source facts for a cold setup

Local sources directory must contain these exact factual files (hashes are
in generator.py). Example POSIX setup commands, not run by the probe:

    mkdir -p "$SOURCES"
    curl -fL https://repo.maven.apache.org/maven2/net/minestom/data/26.4-rv1/data-26.4-rv1.jar -o "$SOURCES/atomic-minestom-data.jar"
    rev=3705082273ae2c6c46db30e988ea5bdc12ff88f4
    raw="https://raw.githubusercontent.com/go-mclib/data/$rev"
    curl -fL "$raw/recipes/recipes_gen.go" -o "$SOURCES/go-recipes.go"
    curl -fL "$raw/items/crafting_remainders_gen.go" -o "$SOURCES/go-remainders.go"

Go-mclib/data factual reference is MIT. Minestom data is an explicitly scoped
numeric registry source, not a game executable. Neither archive nor code is
executed by the oracle. The Go recipe hash pins the independently compared
recipe snapshot; the oracle itself does not import the Atomic extractor or
re-use its normalized rules. It parses raw mcmeta recipes, Minestom tags and
stack limits, and the Go numeric container-remainder relation.

Prepare only the exact mcmeta recipe subtree:

    git init "$MCMETA"
    git -C "$MCMETA" remote add origin https://github.com/misode/mcmeta.git
    git -C "$MCMETA" fetch --filter=blob:none --depth=1 origin 7161196877ca83314bf2ebf209f4def73fe0456f
    git -C "$MCMETA" sparse-checkout init --no-cone
    git -C "$MCMETA" sparse-checkout set /data/minecraft/recipe/
    git -C "$MCMETA" checkout --detach FETCH_HEAD

The generator rejects the wrong HEAD, modified recipe subtree, incorrect
source digests or transformed fixture bytes. It never fetches any upstream
file itself or reads protected artwork or game code.

## Evidence and limits

- 1,206 admitted plain recipes (848 shaped + 358 shapeless). 17 separate
  component-bearing raw recipes remain unsupported.
- Independent layout oracle uses occupied bounding rectangle and horizontal
  reflection; shapeless oracle uses bitmask perfect matching, not the
  release recursive assignment. Tags, individual alternatives, all matching
  placements, missing/extra/wrong item, station boundaries and remainder
  stacks receive bounded representative tests.
- 14,760 distinct fixtures, 14,760 equal match lists, 10,935 exact successful
  plain transactions, including 4 overflow transactions. The runtime
  rejects all 17 exercised pending component-bearing IDs. No observed
  overlapping supported recipe identities in these probes.
- The historical 34 discrepancies across mace, spyglass, creaking_heart and four waxed chiseled copper recipes were fixed by normalizing the occupied rectangle of generated rules, preserving raw Go data comparison. Both old and corrected measurements are retained. The corrected ordinary mouse-controller replay exercises 46 legal placements, output extraction and duplicate denial with prepared stock. Native Windows candidate helper separately available; not a claim that Java or actual Windows was run here.
- Strong independent 26.4-oriented corroboration: MIT VoxelCraft revision `af4618ba05e64ba59d168053767733027af32488` actual datapack parser and matcher (`src/datapack/recipes.rs`) trim both pattern and input and allow reflection; `src/datapack/tests.rs::pack_recipes_parse_match_and_replace` tests padded asymmetric shift/mirror, and `tests/java_recipes/compare.rs::java_shaped` explicitly describes padded waxed-chiseled variants in its Java 26.4 comparative test suite. No official Java execution. The narrow `source_slice.py` compiles exact parser/matcher function slices with semantic item stand-ins, verifies all 46 placements, 92 wrong/missing variants and asymmetric shift/mirror. SHA-256 hashes of the source and MIT license are pinned in that script. To retrieve source only, in separate local clone:

      git clone --filter=blob:none --no-checkout --depth 1 --branch 1.12 https://github.com/BrendanH18/VoxelCraft.git "$DONOR"
      git -C "$DONOR" sparse-checkout set --no-cone /LICENSE-MIT /src/datapack/recipes.rs /src/datapack/tests.rs /tests/java_recipes.rs /tests/java_recipes/compare.rs
      git -C "$DONOR" checkout --detach af4618ba05e64ba59d168053767733027af32488
      python source_slice.py --donor "$DONOR" --mcmeta "$MCMETA"

  Source URL: https://github.com/BrendanH18/VoxelCraft/tree/af4618ba05e64ba59d168053767733027af32488 . No donor executable, build script, assets, reference fixtures or resource archives are used. The source slice proof is narrower than its upstream full comparison suite. `LICENSE-VOXELCRAFT-MIT` accompanies the source extraction. Vanilla Java 26.4 still has not been run, and all specialized/component-bearing mechanics remain outside the plain matcher.
- Independent corroborating algorithm reference (Apache-2.0) is
  https://pkg.go.dev/github.com/go-theft-craft/headless-minecraft@v0.0.0-20260819080254-962312e98a95/crafting .
  It documents occupied-grid trimming, mirror/translation, and nonmutating
  return values for earlier Java 26.1.2; its own scope omits remainders.
  No code was taken from it, and it cannot settle the seven raw-pattern
  padding discrepancies for Java 26.4.

This is not a proof over all possible grids, recipe acquisition in game,
specialized recipes, custom components, Java selection priority, or network
click parity. Ordinary Survival mouse remainder tests and their fix are
separate game tests in the package, not part of this dry matcher oracle.

### Current matcher receipt
The sole matcher-blob receipt changed with the added documentation and test-only
legacy loot comparison in `rules/mod.rs` (916b99ef). No fixture, expected result,
source SHA or byte-equality test changed. A complete audit rechecks all seven
matcher blobs and exports four controlled namespaces from that exact tree, including
compile-time numeric fixtures used by other unit modules. Historical mode still
uses the separately preserved original matcher receipt and expected results.
