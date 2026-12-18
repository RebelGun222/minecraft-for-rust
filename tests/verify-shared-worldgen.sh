#!/usr/bin/env bash
# Independent checks on unchanged worldgen resources and scalar behavior.
# Supply installed original clients, not the Horizon distribution.
set -euo pipefail
: "${MC_JAR:?point to installed 26.4.1.jar}"
: "${MC_PREVIOUS_JAR:?point to installed 26.3.jar}"
: "${MC_LIBS_CP:?point to the launcher dependency classpath}"
hash=$(sha256sum -- "$MC_JAR")
test "${hash%% *}" = 32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1
hash=$(sha256sum -- "$MC_PREVIOUS_JAR")
test "${hash%% *}" = 4508d006323f24fa02876310c192d739af56516eb259000ac50f0909a68c9a2d
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
javac -proc:none -cp "$MC_JAR:$MC_LIBS_CP" -d "$dir" tests/{NamedNoiseOracle,FlatPresetOracle,StructureSpreadOracle,ScalarDensityOracle,OldBlendedNoiseOracle,SmearedPerlinOracle,SimplexOracle,BiomeTemperatureOracle,WorldgenWrapperOracle,BlockPileOracle,BlockColumnOracle,SharedWorldgenOracle}.java
for version in old new; do
    if [[ "$version" = new ]]; then jar=$MC_JAR; else jar=$MC_PREVIOUS_JAR; fi
    java -cp "$dir:$jar:$MC_LIBS_CP" SharedWorldgenOracle "$jar" "$dir/$version"
done
cmp "$dir/old/flat-names" "$dir/new/flat-names"
cmp "$dir/old/structures" "$dir/new/structures"
cmp "$dir/old/density" "$dir/new/density"
for name in old-blend smeared-perlin simplex biome-temperature worldgen-wrapper block-pile block-column; do
    cmp "$dir/old/$name" "$dir/new/$name"
    printf 'Java %s: %s cases bit-exact across both versions\n' "$name" "$(wc -l < "$dir/new/$name")"
done
printf 'Java random-spread cases: %s equal across both versions\n' "$(wc -l < "$dir/new/structures")"
printf 'Java scalar density cases: %s bit-exact across both versions\n' "$(wc -l < "$dir/new/density")"
python3 - "$MC_PREVIOUS_JAR" "$MC_JAR" "$dir" <<'PY'
import collections
import json
import pathlib
import sys
import zipfile

prefix = 'data/minecraft/worldgen/'
def worldgen(path):
    with zipfile.ZipFile(path) as jar:
        return {
            p[len(prefix):]: json.dumps(json.loads(jar.read(p)), sort_keys=True, separators=(',', ':'))
            for p in jar.namelist() if p.startswith(prefix) and p.endswith('.json')
        }

a, b = [worldgen(p) for p in sys.argv[1:3]]
delta = collections.defaultdict(collections.Counter)
shared_noise = set()
for p in sorted(a.keys() | b.keys()):
    category, name = p.split('/', 1)
    state = 'new' if p not in a else 'removed' if p not in b else 'same' if a[p] == b[p] else 'changed'
    delta[category][state] += 1
    if category == 'noise' and state == 'same':
        shared_noise.add('minecraft:' + name.removesuffix('.json'))
keys = ('same', 'changed', 'new', 'removed')
totals = sum(delta.values(), collections.Counter())
assert tuple(totals[k] for k in keys) == (1064, 80, 51, 0), totals
for category, values in sorted(delta.items()):
    print(category, *(values[k] for k in keys))
assert len(shared_noise) == 64
d = pathlib.Path(sys.argv[3])
def cases(path):
    rows = (d / path).read_text().splitlines()
    chosen = {tuple(p[:-1]): p[-1] for line in rows if (p := line.split())[0] in shared_noise}
    assert len(chosen) == len(shared_noise) * 7 * 16
    return chosen
assert cases('old/noise') == cases('new/noise')
print('Java shared scalar noise:', len(cases('old/noise')), 'bit-exact samples')
print('Java flat presets:', len((d / 'new/flat').read_text().splitlines()) - 1, 'identical expanded columns')
PY
