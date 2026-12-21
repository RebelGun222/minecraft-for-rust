"""Prove the source-only 26.3 static slab vectors without importing game code."""
import argparse
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import build_catalog, packed, read_json, require, state_key

FIELDS = ("selection", "collision", "occlusion", "visual")
MODES = {"bottom": (0., .5), "top": (.5, 1.), "double": (0., 1.)}
WATER = {"false", "true"}
TARGET = {"version": "26.3", "edition": "java", "protocol": 777, "world_version": 5023}


def build(catalog, expected_count=101):
    require(catalog["target"] == TARGET and not catalog["differences"],
            "wrong version or disputed catalog projection")
    names = set()
    for block in catalog["blocks"]:
        k, p = block["key"], block["properties"]
        if not (k.startswith("minecraft:") and k.endswith("_slab")):
            continue
        require(k not in names and p.keys() == {"type", "waterlogged"}
                and set(p["type"]) == MODES.keys() and set(p["waterlogged"]) == WATER,
                f"duplicate or unsupported slab block properties: {k}")
        names.add(k)
    require(len(names) == expected_count, "wrong static slab block count")
    source = catalog["state_geometry"]
    confirmed = {}
    seen = set()
    for row in catalog["block_states"]:
        k = row["block"]
        if k not in names:
            continue
        p = row["properties"]
        require(p.keys() == {"type", "waterlogged"} and p["type"] in MODES
                and p["waterlogged"] in WATER, f"invalid state options: {row['key']}")
        n = state_key(k, p)
        require(n == row["key"], f"non-canonical state identity: {row['key']}")
        require(n not in seen, f"duplicate slab state: {n}")
        seen.add(n)
        require(n in source, f"missing geometry in {n}")
        stage = source[n]
        low, high = MODES[p["type"]]
        expected = [[0., low, 0., 1., high, 1.]]
        shape = {}
        for f in FIELDS:
            got = stage[f]
            require(got == expected, f"unexpected {f} shape: {n}")
            shape[f] = [got[0][:3], got[0][3:]]
        require(stage["interaction"] == [], f"unexpected interaction override: {n}")
        confirmed[n] = dict(block=k, kind=p["type"], waterlogged=p["waterlogged"] == "true", **shape)
    require(len(seen) == len(names) * len(MODES) * len(WATER), "incomplete slab state vectors")
    related_source = {k for k in source if k.partition("[")[0] in names}
    require(seen == related_source, "unexpected unlisted slab geometry state")
    return {"schema": "atomic_slab_static_reference_v1", "version": TARGET["version"],
            "blocks": len(names), "states": [confirmed[k] for k in sorted(confirmed)]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path, help="new test vector outside repository")
    args = parser.parse_args()
    tool = Path(__file__).resolve().parent
    root = tool.parent
    assets = root / "atomic-client/assets"
    try:
        require(not args.output.resolve().is_relative_to(root), "test vector must remain outside project")
        official = packed(args.source_dir, read_json((tool / "java263_sources.json").read_bytes()))
        catalog = build_catalog(official, read_json((tool / "java263_art.json").read_bytes()),
                                read_json((assets / "catalog-v1.json").read_bytes()),
                                {p.stem for p in (assets / "tiles").glob("*.png")})
        vectors = build(catalog)
        payload = json.dumps(vectors, sort_keys=True, allow_nan=False, separators=(",", ":")) + "\n"
        with args.output.open("x", encoding="utf-8", newline="\n") as out:
            out.write(payload)
        print(f"{vectors['blocks']} slab block keys; {len(vectors['states'])} states; "
              "4 exact static boxes per state; no contextual gameplay assertion")
        return 0
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"slab geometry rejected: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
