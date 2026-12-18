#!/usr/bin/env bash
# Run from the repository root with JDK 25+ and installed 26.4.1 launcher libraries.
set -euo pipefail
: "${MC_JAR:?point to the installed 26.4.1.jar}"
: "${MC_LIBS_CP:?point to the installed launcher dependency classpath}"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
hash=$(sha256sum -- "$MC_JAR")
test "${hash%% *}" = 32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1
java -cp "$MC_JAR:$MC_LIBS_CP" tests/TargetOracle.java >"$dir/out"
sed -n 's/^.*MC_OUTLINE //p' "$dir/out" >"$dir/outlines"
sed -n 's/^.*MC_TARGET //p' "$dir/out" >"$dir/targets"
diff -u tests/fixtures/26.4.1-block-shapes.txt "$dir/outlines"
diff -u tests/fixtures/26.4.1-block-targets.txt "$dir/targets"
cargo test --locked java_chunk_target_fixture
