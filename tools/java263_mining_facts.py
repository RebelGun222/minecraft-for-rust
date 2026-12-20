"""Resolve declared mining rules from pinned Java 26.3 registry inputs, not game time or loot."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import KEY, RELEASE, build_catalog, flag, integer, numeric, packed, read_json, require, tag_graph


SCHEMA_REFERENCE = "https://feedback.minecraft.net/hc/en-us/articles/26136167989005-Minecraft-Java-Edition-1-20-5-Armored-Paws"


def keys(rows, group):
    ids = set()
    for row in rows:
        key = row["key"]
        require(isinstance(key, str) and KEY.fullmatch(key) and key not in ids, f"invalid {group} ID {key}")
        ids.add(key)
    return ids


def mining_facts(catalog):
    block_ids, item_ids = keys(catalog["blocks"], "block"), keys(catalog["items"], "item")
    tags = tag_graph({k: {"values": v} for k, v in catalog["block_tags"].items()}, block_ids)
    expanded = {}

    def expand(tag):
        require(tag in tags, f"unknown rule tag {tag}")
        if tag not in expanded:
            values = set()
            for item in tags[tag]:
                values.update(expand(item[1:]) if item.startswith("#") else (item,))
            expanded[tag] = values
        return expanded[tag]

    for tag in tags:
        expand(tag)
    refs = catalog["block_parameters"]
    require(set(refs) == block_ids, "missing or unknown block parameters")
    tools = {}
    counts = Counter({"matched_pairs": 0, "explicit_speed_pairs": 0, "explicit_true_drop_pairs": 0,
                      "explicit_false_drop_pairs": 0, "declared_rules": 0, "empty_selector_rules": 0})
    for tool, desc in sorted(catalog["tools"].items()):
        require(tool in item_ids, f"unknown tool {tool}")
        actual = {}
        norm = []
        for ordinal, rule in enumerate(desc["rules"]):
            selector = rule["selector"]
            require(isinstance(selector, str), f"invalid selector on {tool} rule {ordinal}")
            if selector.startswith("#"):
                members = expand(selector[1:])
            else:
                require(selector in block_ids, f"unknown rule block {selector}")
                members = {selector}
            speed, correct = rule["speed"], rule["correct_for_drops"]
            if speed is not None:
                speed = numeric(speed, f"{tool} mining speed")
            if correct is not None:
                correct = flag(correct, f"{tool} drop eligibility")
            norm.append({"selector": selector, "members": len(members), "speed": speed, "correct_for_drops": correct})
            counts["declared_rules"] += 1
            counts["empty_selector_rules"] += not members
            for block in sorted(members):
                row = actual.setdefault(block, {"matched_rules": [], "speed": None, "correct_for_drops": None})
                row["matched_rules"].append(ordinal)
                if row["speed"] is None and speed is not None:
                    row["speed"] = {"rule": ordinal, "value": speed}
                if row["correct_for_drops"] is None and correct is not None:
                    row["correct_for_drops"] = {"rule": ordinal, "value": correct}
        for row in actual.values():
            counts["matched_pairs"] += 1
            counts["explicit_speed_pairs"] += row["speed"] is not None
            if row["correct_for_drops"] is not None:
                counts["explicit_true_drop_pairs" if row["correct_for_drops"]["value"] else "explicit_false_drop_pairs"] += 1
        default_speed, wear = desc["default_mining_speed"], desc["damage_per_block"]
        tools[tool] = {
            "status": "documented_order_and_static_reference_not_measured",
            "matched_blocks": actual, "rules": norm,
            "default_mining_speed": numeric(default_speed, f"{tool} default speed") if default_speed is not None else None,
            "damage_per_block": integer(wear, f"{tool} damage per block") if wear is not None else None,
        }

    hints = Counter({"agrees": 0, "conflicts": 0, "no_explicit_rule": 0})
    conflicts = []
    for block, desc in sorted(refs.items()):
        flag(desc["requires_tool_flag"], f"{block} requires tool")
        allowed = desc["allowed_harvest_tool_hints"]
        require(len(allowed) == len(set(allowed)), f"duplicate harvesting hint on {block}")
        for tool in sorted(allowed):
            require(tool in item_ids, f"unknown harvesting hint tool {tool}")
            explicit = tools.get(tool, {}).get("matched_blocks", {}).get(block, {}).get("correct_for_drops")
            if explicit is None:
                hints["no_explicit_rule"] += 1
            elif explicit["value"]:
                hints["agrees"] += 1
            else:
                hints["conflicts"] += 1
                conflicts.append({"block": block, "tool": tool, "rule": explicit["rule"],
                                  "component_correct_for_drops": False, "prismarine_positive_hint": True})
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "tools": tools,
        "requires_tool": {k: row["requires_tool_flag"] for k, row in sorted(refs.items())},
        "conflicts": conflicts,
        "coverage": {**counts, "tools": len(tools), "blocks": len(block_ids),
                     "block_tags": len(tags), "all_tool_block_pairs": len(tools) * len(block_ids),
                     "positive_hints": dict(hints), "gameplay_measurements": 0},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new report file outside the repository")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    root = tool_dir.parent
    try:
        require(not args.output.resolve().is_relative_to(root), "report cannot be written inside the repository")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())
        assets = root / "atomic-client/assets"
        catalog = build_catalog(packed(args.source_dir, manifest), read_json((tool_dir / "java263_art.json").read_bytes()),
                                read_json((assets / "catalog-v1.json").read_bytes()), {p.stem for p in (assets / "tiles").glob("*.png")})
        out = mining_facts(catalog)
        out["provenance"] = {"policy": "offline factual reference, not simulation, no source redistribution",
                             "field_schema": SCHEMA_REFERENCE,
                             "field_schema_documented_release": "1.20.5",
                             "exact_target_data_inputs": manifest["inputs"],
                             "registry_discrepancies": catalog["differences"]}
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"mining facts rejected: {exc}", file=sys.stderr)
        return 2
    return 3 if out["conflicts"] or out["provenance"]["registry_discrepancies"] else 0


if __name__ == "__main__":
    sys.exit(main())
