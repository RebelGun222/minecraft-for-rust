"""Normalize structural enchantment facts from pinned Java 26.3 inputs offline."""
import argparse
from collections import Counter
import json
from io import BytesIO
from pathlib import Path
import sys
import zipfile

from java263_catalog import RELEASE, names, read_json, require, tag_graph
from java263_item_facts import (
    MODIFIER_SLOTS, checked_keys, enum, identifier, number, read_pinned, registry_group, selector, strict_array,
)


MEMBERS = {
    "version": "constants.json", "items": "item.json", "enchantments": "enchantment.json",
    "item_tags": "tags/item.json", "enchantment_tags": "tags/enchantment.json",
}


def cost(value, field):
    checked_keys(value, ("base", "per_level_above_first"), field)
    return {k: number(value.get(k), f"{field} {k}", 0, 2**31 - 1, integer=True)
            for k in ("base", "per_level_above_first")}


def enchantment_facts(source):
    ver = source["version"]
    require((ver.get("name"), ver.get("protocol"), ver.get("world")) == RELEASE,
            "enchantment facts require exactly Java 26.3 / 777 / 5023")
    items, ench = registry_group(source, "items"), registry_group(source, "enchantments")
    require(set(names(source["item_keys"], "item")) == set(items), "item key comparison disagrees")
    require(set(names(source["enchantment_keys"], "enchantment")) == set(ench), "enchantment key comparison disagrees")
    item_tags = tag_graph(source["item_tags"], set(items))
    enchantment_tags = tag_graph(source["enchantment_tags"], set(ench))
    rows = {}
    counts = Counter({"primary_item_selectors": 0, "exclusive_selectors": 0, "inverted_explicit_ranges": 0,
                      "with_effect_type": 0, "effects_simulated": 0, "gameplay_measurements": 0})
    type_counts = Counter()
    fields = ("anvil_cost", "description", "effects", "max_cost", "max_level", "min_cost", "slots",
              "supported_items", "weight", "exclusive_set", "primary_items")
    for key, raw in sorted(ench.items()):
        checked_keys(raw, fields, "enchantment")
        high = number(raw.get("max_level"), "enchantment max level", 1, 255, integer=True)
        weight = number(raw.get("weight"), "enchantment weight", 1, 1024, integer=True)
        anvil = number(raw.get("anvil_cost"), "enchantment anvil cost", 0, 2**31 - 1, integer=True)
        lo, hi = cost(raw.get("min_cost"), "min_cost"), cost(raw.get("max_cost"), "max_cost")
        slots = [enum(s, MODIFIER_SLOTS, "enchantment slot") for s in strict_array(raw.get("slots"), "slots", len(MODIFIER_SLOTS))]
        require(slots and len(slots) == len(set(slots)), "missing or duplicate enchantment slots")
        supported = selector(raw.get("supported_items"), items, item_tags, "supported items")
        primary = selector(raw["primary_items"], items, item_tags, "primary items") if "primary_items" in raw else None
        excluded = selector(raw["exclusive_set"], ench, enchantment_tags, "exclusive enchantments") if "exclusive_set" in raw else None
        effects = raw.get("effects", {})
        require(isinstance(effects, dict) and len(effects) <= 256, "invalid enchantment effect index")
        type_keys = sorted(identifier(k, "enchantment effect") for k in effects)
        type_counts.update(type_keys)
        counts["with_effect_type"] += bool(type_keys)
        counts["primary_item_selectors"] += primary is not None
        counts["exclusive_selectors"] += excluded is not None
        ranges = []
        for i in range(high):
            a = lo["base"] + i * lo["per_level_above_first"]
            b = hi["base"] + i * hi["per_level_above_first"]
            require(max(a, b) <= 2**31 - 1, "computed enchantment cost range is out of bounds")
            counts["inverted_explicit_ranges"] += a > b
            ranges.append({"level": i + 1, "min": a, "max": b, "empty": a > b})
        rows[key] = {"status": "static_reference_not_measured", "max_level": high, "weight": weight,
                     "anvil_cost": anvil, "min_cost": lo, "max_cost": hi, "cost_intervals": ranges, "slots": slots,
                     "supported_items": supported, "primary_items": primary, "exclusive_set": excluded,
                     "effect_types_only": type_keys}
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "enchantments": rows,
        "effect_type_counts": dict(sorted(type_counts.items())),
        "coverage": {"enchantments": len(rows), "item_tags": len(item_tags), "enchantment_tags": len(enchantment_tags),
                     "effect_types": len(type_counts), **counts},
    }


def exact_sources(source_dir, manifest):
    inputs = manifest["inputs"]
    out = {k: read_json(read_pinned(source_dir, inputs[k])) for k in ("item_keys", "enchantment_keys")}
    with zipfile.ZipFile(BytesIO(read_pinned(source_dir, inputs["minestom_data"]))) as z:
        records = z.namelist()
        require(len(set(records)) == len(records), "duplicate archive names")
        for field, member in MEMBERS.items():
            info = z.getinfo(f"net/minestom/data/{member}")
            require(not info.is_dir() and info.file_size < 24 * 1024 * 1024, f"invalid member length: {member}")
            out[field] = read_json(z.read(info))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new report file outside the repository")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "fact report cannot be written inside the repository")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())
        out = enchantment_facts(exact_sources(args.source_dir, manifest))
        out["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "inputs": {k: {field: v for field, v in manifest["inputs"][k].items() if field != "members"}
                       for k in ("minestom_data", "item_keys", "enchantment_keys")},
            "members": {k: f"net/minestom/data/{v}" for k, v in sorted(MEMBERS.items())},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, ensure_ascii=False, sort_keys=True, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"enchantment facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
