"""Compose verified 26.3 static stair occupancy; no dynamic shape, art, or fluid imports."""
import argparse
from itertools import product
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import RELEASE, build_catalog, packed, read_json, require, state_key

FACING = ("north", "east", "south", "west")
HALVES = ("bottom", "top")
CORNERS = {"straight": (0, 1), "inner_left": (0, 1, 3), "inner_right": (0, 1, 2),
           "outer_left": (0,), "outer_right": (1,)}
RING = ((0, 0), (1, 0), (1, 1), (0, 1))
CHANNELS = ("selection", "collision", "occlusion", "visual")
WET = ("false", "true")
TARGET = {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "world_version": RELEASE[2]}


def mask(facing, half, shape):
    f = FACING.index(facing)
    sides = sum(1 << ((f + p) % 4) for p in CORNERS[shape])
    return 0x0f | (sides << 4) if half == "bottom" else 0xf0 | sides


def occupancy(boxes, field):
    require(isinstance(boxes, list) and 1 <= len(boxes) <= 8, f"invalid {field} shape count")
    for box in boxes:
        require(isinstance(box, list) and len(box) == 6 and
                all(type(p) in (float, int) and p in (0., .5, 1.) for p in box) and
                all(a < b for a, b in zip(box[:3], box[3:])), f"non-lattice {field} box")
    bits = 0
    for y in range(2):
        for i, (x, z) in enumerate(RING):
            p = (0.25 + 0.5*x, 0.25 + 0.5*y, 0.25 + 0.5*z)
            if any(all(a < v < b for a, v, b in zip(box[:3], p, box[3:])) for box in boxes):
                bits |= 1 << (y*4+i)
    return bits


def build(catalog, expected_blocks=97):
    require(catalog["target"] == TARGET and not catalog["differences"],
            "wrong exact version or disputed catalog projection")
    domain = {"facing": FACING, "half": HALVES, "shape": CORNERS, "waterlogged": WET}
    blocks = set()
    for b in catalog["blocks"]:
        k, p = b["key"], b["properties"]
        if not (k.startswith("minecraft:") and k.endswith("_stairs")):
            continue
        require(k not in blocks and p.keys() == domain.keys() and
                all(isinstance(p[key], list) and len(p[key]) == len(v) and set(p[key]) == set(v)
                    for key,v in domain.items()), f"duplicate or unsupported stair block states: {k}")
        blocks.add(k)
    require(len(blocks) == expected_blocks, "wrong exact stair block count")
    poses, seen, profiles = {}, set(), catalog["state_geometry"]
    comparisons = 0
    for row in catalog["block_states"]:
        k = row["block"]
        if k not in blocks:
            continue
        p = row["properties"]
        require(p.keys() == domain.keys() and all(p[key] in v for key,v in domain.items()),
                f"unknown stair state: {row['key']}")
        full = state_key(k, p)
        require(full == row["key"] and full not in seen, f"duplicate/noncanonical stair state: {full}")
        seen.add(full)
        f,h,c = p["facing"], p["half"], p["shape"]
        expected = mask(f,h,c)
        shape = profiles[full]
        require(shape["interaction"] == [], f"unexpected interaction override: {full}")
        for field in CHANNELS:
            require(occupancy(shape[field],field) == expected, f"unexpected {field} occupancy: {full}")
            comparisons += 8
        poses[f,h,c] = expected
    require(len(seen) == len(blocks)*len(FACING)*len(HALVES)*len(CORNERS)*len(WET),
            "incomplete registered stair states")
    require(seen == {k for k in profiles if k.partition("[")[0] in blocks}, "unlisted stair state projection")
    require(not blocks or poses.keys() == set(product(FACING, HALVES, CORNERS)), "incomplete stair mask domain")
    return {"schema": "atomic_static_stair_masks_v1", "version": RELEASE[0], "blocks": len(blocks),
            "states": len(seen), "occupancy_checks": comparisons,
            "masks": [dict(facing=f,half=h,corner=c, mask=m) for (f,h,c),m in sorted(poses.items())]}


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
        source = packed(args.source_dir, read_json((tool / "java263_sources.json").read_bytes()))
        catalog = build_catalog(source, read_json((tool / "java263_art.json").read_bytes()),
                                read_json((assets / "catalog-v1.json").read_bytes()),
                                {p.stem for p in (assets / "tiles").glob("*.png")})
        vectors = build(catalog)
        payload = json.dumps(vectors, sort_keys=True, allow_nan=False, separators=(",", ":")) + "\n"
        with args.output.open("x", encoding="utf-8", newline="\n") as out:
            out.write(payload)
        print(f"{vectors['blocks']} stair block keys, {vectors['states']} states, "
              f"{len(vectors['masks'])} fundamental shapes, {vectors['occupancy_checks']} exact occupancy checks.")
        return 0
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"stair geometry rejected: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
