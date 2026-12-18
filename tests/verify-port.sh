#!/usr/bin/env bash
# One entry point for the Java parity suite. Run from the repository root.
set -euo pipefail
refresh=0
case "${1:-}" in
    "") ;;
    --refresh-model-registry) refresh=1 ;;
    *) echo "usage: $0 [--refresh-model-registry]" >&2; exit 2 ;;
esac
profile_flags=()
case "${MC_PARITY_PROFILE:-debug}" in
    debug) target_profile=debug ;;
    release) target_profile=release; profile_flags+=(--release) ;;
    *) echo 'MC_PARITY_PROFILE must be debug or release' >&2; exit 2 ;;
esac
: "${MC_JAR:?point to installed 26.4.1.jar}"
: "${MC_LIBS_CP:?point to the launcher dependency classpath, including platform LWJGL natives}"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
hash=$(sha256sum -- "$MC_JAR")
test "${hash%% *}" = 32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1
mkdir "$dir/classes"
javac -proc:none -cp "$MC_JAR:$MC_LIBS_CP" -d "$dir/classes" \
    tests/{Parity,CollisionOracle,TargetOracle,ModelOracle,WeightedOracle,PortOracle,SaveOracle,BiomeOracle,LeafTintOracle,WorldgenOracle,NamedNoiseOracle,FlatPresetOracle,StructureSpreadOracle,ScalarDensityOracle,OldBlendedNoiseOracle,SmearedPerlinOracle,FinalDensityOracle,BulkDensityOracle,LongSetOracle,SimplexOracle,BiomeTemperatureOracle,WorldgenWrapperOracle,BlockPileOracle,BlockColumnOracle,UpscaleOracle}.java
java --enable-native-access=ALL-UNNAMED -Dorg.lwjgl.system.allocator=system \
    -cp "$dir/classes:$MC_JAR:$MC_LIBS_CP" PortOracle "$MC_JAR" "$dir" >"$dir/out" || { tail -60 "$dir/out"; exit 1; }
export MC_SAVE_FIXTURE="$dir/save" MC_BIOME_COLORS="$dir/colors" MC_BIOME_ZOOM="$dir/zoom"
export MC_LEAF_TINTS="$dir/leaf-tints" MC_WORLDGEN_FIXTURE="$dir/worldgen"
export MC_NAMED_NOISE="$dir/named-noise" MC_FLAT_PRESETS="$dir/flat-presets"
export MC_STRUCTURE_SPREAD_FIXTURE="$dir/structure-spread" MC_SCALAR_DENSITY="$dir/scalar-density"
export MC_OLD_BLEND_FIXTURE="$dir/old-blend" MC_SMEARED_PERLIN_FIXTURE="$dir/smeared-perlin"
export MC_FINAL_DENSITY_FIXTURE="$dir/final-density" MC_SURFACE_DENSITY_FIXTURE="$dir/surface-density"
export MC_COLUMN_DENSITY_FIXTURE="$dir/column-density" MC_LONG_SET_FIXTURE="$dir/long-set"
export MC_SIMPLEX_ORACLE="$dir/simplex" MC_BIOME_TEMP_ORACLE="$dir/biome-temperature"
export MC_WORLDGEN_WRAPPER_ORACLE="$dir/worldgen-wrapper" MC_BLOCK_PILE_ORACLE="$dir/block-pile"
export MC_BLOCK_COLUMN_ORACLE="$dir/block-column"
export MC_DENSITY_UPSCALE_FIXTURE="$dir/upscale"
cmp tests/fixtures/26.4.1-save-states.txt "$MC_SAVE_FIXTURE/registry.txt"
cmp tests/fixtures/26.4.1-overworld-base-columns.txt "$MC_WORLDGEN_FIXTURE/base-columns.txt"
awk -v path="$dir" '
  /MC_SUITE [a-z_]+/{
     match($0,/MC_SUITE [a-z_]+/); part=substr($0,RSTART+9,RLENGTH-9); next
  }
  part=="position" && /^-?[0-9]+ / {print > (path "/positions"); next}
  part!="" && match($0,/MC_(SHAPE|HIT|OUTLINE|TARGET|MODEL_STATE|QUAD|VARIANT|RANDOM) /) {
     name=substr($0,RSTART+3,RLENGTH-4)
     print substr($0,RSTART+RLENGTH) > (path "/" part "_" name)
  }
  END { if (part!="done") exit 1 }
' "$dir/out"
cmp tests/fixtures/26.4.1-block-shapes.txt "$dir/collision_SHAPE"
cmp tests/fixtures/26.4.1-block-hits.txt "$dir/collision_HIT"
cmp tests/fixtures/26.4.1-block-shapes.txt "$dir/targeting_OUTLINE"
cmp tests/fixtures/26.4.1-block-targets.txt "$dir/targeting_TARGET"
cmp tests/fixtures/26.4.1-spruce-block-shapes.txt "$dir/spruce_collision_SHAPE"
cmp "$dir/spruce_collision_SHAPE" "$dir/spruce_targeting_OUTLINE"
model_registry=tests/fixtures/26.4.1-oak-model-states.txt
if (( refresh )); then
    # Explicit opt-in; hold a recoverable original while the complete suite runs.
    cmp -s "$model_registry" "$dir/models_MODEL_STATE" || {
        cp "$model_registry" "$dir/original-registry"
        trap 'if [[ -f "$dir/original-registry" ]]; then cp "$dir/original-registry" "$model_registry"; fi; rm -rf "$dir"' EXIT
        cp "$dir/models_MODEL_STATE" "$model_registry"
    }
else
    cmp "$model_registry" "$dir/models_MODEL_STATE"
fi
export MC_VECTORS="$dir/positions" MC_MODEL_QUADS="$dir/models_QUAD"
export MC_SPRUCE_HITS="$dir/spruce_collision_HIT" MC_SPRUCE_RAYS="$dir/spruce_targeting_TARGET"
export MC_WEIGHTED_POS="$dir/weighted_VARIANT" MC_WEIGHTED_RNG="$dir/weighted_RANDOM"
flags=(--include-ignored --skip updater::tests::test_child_process)
if [[ -z "${MC_OAK_PREVIEW:-}" ]]; then flags+=(--skip oak_native_mesh_capture); fi
cargo test --locked "${profile_flags[@]}" --all-targets -- "${flags[@]}"
if [[ "${MC_PORT_PEER:-0}" == 1 ]]; then
    # This optional live smoke uses X11 and a Java server fixture on loopback.
    javac -proc:none -cp "$MC_JAR:$MC_LIBS_CP" -d "$dir/classes" tests/Peer.java
    cargo build --locked "${profile_flags[@]}"
    java -cp "$dir/classes:$MC_JAR:$MC_LIBS_CP" Peer "${CARGO_TARGET_DIR:-target}/$target_profile/minecraft-rust"
fi

rm -f "$dir/original-registry"
