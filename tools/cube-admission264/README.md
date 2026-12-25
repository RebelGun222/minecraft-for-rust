# Atomic 26.4 Creative mechanical admission, dev-only

Ship only these four files in a developer/audit directory:
cube_admission.py, test_cube_admission.py, cube-admission-34.json, README.md.
The 1.2 MB detailed cube-admission-report.json is optional local evidence;
do not include it in runtime assets, distribution, or the compact review.
No source archive, upstream artwork, or generated game assets are shipped.

## Run on a 99-entry checkout, with a historical baseline

Python 3.10+ and Git suffice. --checkout defaults to its Git toplevel
when installed in tools/cube-admission264; outside Git pass it explicitly.
--sources and --mcmeta are required local fact directories.

    python cube_admission.py --checkout ../atomic62-creative99 --baseline-checkout ../atomic-integration62 --sources .. --mcmeta ../atomic62-recipe-reference --compact-only --check --verify-masonry

The audit must regenerate all the old registry, shapes and loot facts and
compare the compact snapshot byte-for-byte. The optional masonry check
compares 34 factual rows of the **current** 99-entry catalog, including exact
block/state/item IDs, family, hardness, blast resistance. Independent labels
and swatch color structure are checked but not claimed to be Java artwork.

The baseline argument is a Git repository/worktree **or bare repository**
containing the exact historical tree 04b2d1bd8b7aaf414e1d4019b69634cc3a6926a3.
This is the published 65-entry checkpoint's tree, not the local-only commit
identifier. The audit independently requires git cat-file -t to report tree
and reads three historical blobs with git show TREE:path; their hashes are
checked, especially shared_cubes.rs (exact old 65-entry code, SHA-256
1761653036ea91a9c1bd07639b954135cca7174790217224d10c57e6424c98ed).
The current checkout can already have 99 entries. No historical checkout or
worktree edits are necessary. A bare repository holding only the pinned tree
and its reachable blobs also works; no commit is needed in the audit itself.

For a cold project clone, fetch the exact published commit and verify its
tree **before** running the audit (example POSIX commands):

    published=5d047bf286114ff2c57989d71928a33aae059151
    tree=04b2d1bd8b7aaf414e1d4019b69634cc3a6926a3
    git -C "$CHECKOUT" fetch origin "$published"
    test "$(git -C "$CHECKOUT" rev-parse "$published^{tree}")" = "$tree"
    test "$(git -C "$CHECKOUT" cat-file -t "$tree")" = tree

Then pass --baseline-checkout "$CHECKOUT" (or the separate repository holding
the verified tree). If the published commit or tree cannot be obtained,
stop; never bypass the pins or substitute a new file.

Test the actual 99-tree from this folder (POSIX shell; use equivalent
environment variables on Windows):

    ATOMIC_CUBE_CHECKOUT=../atomic62-creative99 ATOMIC_CUBE_BASELINE=../atomic-integration62 ATOMIC_CUBE_SOURCES=.. ATOMIC_CUBE_MCMETA=../atomic62-recipe-reference ATOMIC_CUBE_VERIFY_MASONRY=1 PYTHONDONTWRITEBYTECODE=1 python -m unittest -v test_cube_admission.py

Without external source environment variables, pure unit tests still run;
source integration tests are explicitly skipped.
Without the optional full report, the compact snapshot still verifies its
historical SHA and the regeneration. To explicitly write a new compact report
instead of comparing it, omit --check. Without --compact-only the script
also writes or compares the full detailed report. Generated writes are forbidden in
either checkout. Read-only --check may compare against the committed dev snapshot.

## Cold source setup

Prepare the five factual source files in one source directory. Use the fixed
upstream revisions and download only these paths, not game artwork or a
Minecraft executable. Example POSIX commands (not run by the audit):

    mkdir -p "$SOURCES"
    curl -fL https://repo.maven.apache.org/maven2/net/minestom/data/26.4-rv1/data-26.4-rv1.jar -o "$SOURCES/atomic-minestom-data.jar"
    rev=3705082273ae2c6c46db30e988ea5bdc12ff88f4
    raw="https://raw.githubusercontent.com/go-mclib/data/$rev"
    curl -fL "$raw/items/items_gen.go" -o "$SOURCES/go-items.go"
    curl -fL "$raw/items/crafting_remainders_gen.go" -o "$SOURCES/go-remainders.go"
    curl -fL "$raw/blocks/shapes_gen.go" -o "$SOURCES/go-shapes.go"
    curl -fL "$raw/blocks/block_hardness_gen.go" -o "$SOURCES/go-hardness.go"

Prepare only the pinned mcmeta loot subtree:

    git init "$MCMETA"
    git -C "$MCMETA" remote add origin https://github.com/misode/mcmeta.git
    git -C "$MCMETA" fetch --filter=blob:none --depth=1 origin 7161196877ca83314bf2ebf209f4def73fe0456f
    git -C "$MCMETA" sparse-checkout init --no-cone
    git -C "$MCMETA" sparse-checkout set /data/minecraft/loot_table/
    git -C "$MCMETA" checkout --detach FETCH_HEAD

Then point the audit at these local directories and the code checkout:

    python cube_admission.py --checkout "$CHECKOUT" --baseline-checkout "$CHECKOUT" --sources "$SOURCES" --mcmeta "$MCMETA" --compact-only --check --verify-masonry

The audit itself does not fetch files, execute Java or Go, or write project
files. The SHA-256 values of these five sources, all three independent
extractor scripts and all audited assets are in the compact snapshot and
hardcoded pins. Changes fail closed and require deliberate re-review.

## Reading the result

- 1,311 block IDs/default states agree, 1,686 item IDs agree, and all 37,840
  states are addressed. Existing 65 shared + 14 legacy catalog identities are
  excluded.
- 126 of remaining 1,232 pass the sequential mechanical filter. 34 are in the
  deliberately narrow family review (ordinary stone/brick variants); the
  other 92 remain mechanically plausible but not scope-approved.
- Every candidate has one state, outline and collision full AABB in **two**
  source tables, occlusion and camera full AABB and interaction empty in
  **one** source table, matching plain item stack 64, structural self-one loot,
  verified wooden pickaxe eligibility and no observed special predicate/tag
  in this bounded check.
- Null flag values are omitted by the Minestom source, not a second
  independently verified negative. Camera geometry is not a render mesh or
  face texture map. The historical audit has **0/34 exact Java visual mappings**
  and **0/34 new in-game gameplay verifications**. Actual later game tests are
  separate evidence; the audit does not claim their success. Original neutral
  or independently designed swatches must be visibly identified as placeholders.

The compact report's full_report_sha256 is
47893157cb0af34612830451aa411b31d91299188494d8bce81e26969f3e32ae.
That historical full report records first reasons for every rejected block in
sequential order. The compact snapshot contains 34 exact IDs only, common
evidence and counts. Numeric registry IDs are evidence, not saved identities.
