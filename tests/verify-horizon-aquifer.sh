#!/usr/bin/env bash
# Optional development comparison. No external sources are added to the game.
set -euo pipefail
: "${MC_JAR:?point to the installed original 26.4.1.jar used only as a test oracle}"
: "${MC_LIBS_CP:?point to the original Java dependency classpath}"
: "${HORIZON_AQUIFER_DIR:?point to crates/horizon-world/src/worldgen in Horizon 55f0a907}"
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
export MC_JAR=$(realpath -- "$MC_JAR")
horizon=$(realpath -- "$HORIZON_AQUIFER_DIR")
check_file_hash() {
    local actual
    actual=$(sha256sum -- "$2")
    if [[ "${actual%% *}" != "$1" ]]; then
        printf 'Unexpected SHA-256 for %s\n' "$2" >&2
        exit 1
    fi
}
check_file_hash 32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1 "$MC_JAR"
check_file_hash 57afbb36c4c920953749afa71c8945b52bb65427a75a9b062cbc3ca8650fe978 "$horizon/aquifer.rs"
check_file_hash fcd2cc3a520c1527c88f095a3b5d38487e7ebb1ccecc5f757f93d04a069add4f "$horizon/aquifer/config.rs"
check_file_hash 88c7e6963706486b8bbbf40aad0dbd9b10053435c3615d9c39b0f68a6c243494 "$horizon/aquifer/noise_based.rs"

dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
cd "$root"
cp -R Cargo.toml Cargo.lock src tests vendor "$dir/"
mkdir "$dir/classes"
javac -proc:none -cp "$MC_JAR:$MC_LIBS_CP" -d "$dir/classes" tests/{WorldgenOracle,BulkDensityOracle}.java
java -cp "$dir/classes:$MC_JAR:$MC_LIBS_CP" WorldgenOracle "$dir/worldgen"
cmp tests/fixtures/26.4.1-overworld-base-columns.txt "$dir/worldgen/base-columns.txt"
java -cp "$dir/classes:$MC_JAR:$MC_LIBS_CP" BulkDensityOracle "$dir/worldgen/base-columns.txt" "$dir/column-density"
export MC_COLUMN_DENSITY_FIXTURE="$dir/column-density"

# Compile only the pinned aquifer in a throwaway test checkout. Namespaces,
# visibility and fixture registry are adapted; computation bodies are unmodified.
python3 - "$horizon" "$dir" <<'PY'
from pathlib import Path
import sys
upstream, checkout = map(Path, sys.argv[1:3])
dest = checkout / "src/horizon_aquifer_probe"
(dest / "aquifer").mkdir(parents=True)
(dest / "mod.rs").write_text((checkout / "tests/support/horizon_aquifer_compat.rs").read_text())
api = (upstream / "aquifer.rs").read_text()
api = api.replace("mod config;\n", "")
api = api.replace("use crate::registry::BlockStateId;", "use super::registry::BlockStateId;")
api = api.replace("pub use config::{AquiferConfig, AquiferField, AquiferSamplers};",
                  "use super::{AquiferField,AquiferSamplers};")
api = api.replace("AquiferBlockStates, AquiferError, NoiseBasedAquifer", "AquiferBlockStates, NoiseBasedAquifer")
(dest / "aquifer.rs").write_text(api)
impl = (upstream / "aquifer/noise_based.rs").read_text().split("#[cfg(test)]\nmod tests")[0]
impl = impl.replace("use crate::registry::{BlockRegistry, BlockStateId};",
                    "use super::super::registry::{BlockRegistry, BlockStateId};")
impl = impl.replace("use horizon_core::{", "use super::super::{")
impl = impl.replace("density::{SampleError, SamplerContext}", "sampler::{SampleError, SamplerContext}")
impl = impl.replace("pub(in crate::worldgen) fn for_terrain", "pub(super) fn for_terrain")
(dest / "aquifer/noise_based.rs").write_text(impl)
with (checkout / "src/density.rs").open("a") as out:
    out.write('\n#[cfg(test)]\n#[path="horizon_aquifer_probe/mod.rs"]\nmod horizon_aquifer_probe;\n')
with (checkout / "src/worldgen.rs").open("a") as out:
    out.write("\n#[cfg(test)]\npub(crate) mod mod_density_functions {\n"
              "    pub fn mod_density_function_types()->[();0]{[]}\n}\n")
PY
cd "$dir"
for input in java rust; do
    MC_HORIZON_DENSITY_INPUT=$input cargo test --locked --release \
        density::horizon_aquifer_probe::verify_external_horizon_aquifer_columns \
        -- --exact --ignored --nocapture
done
