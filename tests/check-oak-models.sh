#!/usr/bin/env bash
# Run from the repository root with JDK 25+ and installed 26.4.1 launcher libraries/natives.
set -euo pipefail
: "${MC_JAR:?point to the installed 26.4.1.jar}"
: "${MC_LIBS_CP:?point to the installed launcher dependency classpath}"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
hash=$(sha256sum -- "$MC_JAR")
test "${hash%% *}" = 32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1
java --enable-native-access=ALL-UNNAMED -Dorg.lwjgl.system.allocator=system -cp "$MC_JAR:$MC_LIBS_CP" tests/ModelOracle.java "$MC_JAR" >"$dir/out"
sed -n 's/^.*MC_MODEL_STATE //p' "$dir/out" >"$dir/states"
sed -n 's/^.*MC_QUAD //p' "$dir/out" >"$dir/quads"
diff -u tests/fixtures/26.4.1-oak-model-states.txt "$dir/states"
MC_MODEL_QUADS="$dir/quads" cargo test --locked oak_model -- --ignored
java -cp "$MC_JAR:$MC_LIBS_CP" tests/CollisionOracle.java spruce >"$dir/spruce-collision"
java -cp "$MC_JAR:$MC_LIBS_CP" tests/TargetOracle.java spruce >"$dir/spruce-target"
sed -n 's/^.*MC_SHAPE //p' "$dir/spruce-collision" >"$dir/spruce-shapes"
sed -n 's/^.*MC_OUTLINE //p' "$dir/spruce-target" >"$dir/spruce-outlines"
sed -n 's/^.*MC_HIT //p' "$dir/spruce-collision" >"$dir/spruce-hits"
sed -n 's/^.*MC_TARGET //p' "$dir/spruce-target" >"$dir/spruce-targets"
diff -u tests/fixtures/26.4.1-spruce-block-shapes.txt "$dir/spruce-shapes"
diff -u "$dir/spruce-shapes" "$dir/spruce-outlines"
MC_SPRUCE_HITS="$dir/spruce-hits" MC_SPRUCE_RAYS="$dir/spruce-targets" cargo test --locked java_spruce_collision_and_target_contract -- --ignored
