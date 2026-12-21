"""Extract the version-26.3 stew output effect descriptors without simulating effects."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import zipfile

from java263_catalog import RELEASE, names, read_json, require
from java263_cooking_facts import SOURCE_SCHEMA
from java263_item_facts import identifier, number, read_pinned, reference, selector, strict_array
from java263_rules import SOURCE
from java263_transform_facts import exact_recipes, fields


STEW = "minecraft:suspicious_stew_effects"


def stew_facts(cases, items, tags, effects):
    rows = {}
    seen_effects = set()
    for recipe, raw in sorted(cases.items()):
        if not isinstance(raw, dict):
            continue
        result = raw.get("result")
        if not isinstance(result, dict):
            continue
        comps = result.get("components")
        if not isinstance(comps, dict) or STEW not in comps:
            continue
        identifier(recipe, "stew recipe")
        fields(raw, ("type", "ingredients", "result"), ("category", "group"))
        require(raw["type"] == "minecraft:crafting_shapeless", "unexpected stew station")
        fields(result, ("id", "components"), ("count",))
        fields(comps, (STEW,))
        ingredients = [selector(x, items, tags, "stew ingredient") for x in strict_array(raw["ingredients"], "ingredients", 9)]
        raw_effects = strict_array(comps[STEW], "stew effects", 16)
        require(ingredients and raw_effects, "empty stew ingredients or effects")
        outcome = []
        for record in raw_effects:
            fields(record, ("id", "duration"))
            effect = reference(record["id"], effects, "stew effect")
            ticks = number(record["duration"], "stew effect ticks", 1, 2**31 - 1, integer=True)
            outcome.append({"effect": effect, "ticks": ticks})
            seen_effects.add(effect)
        rows[recipe] = {
            "ingredients": ingredients, "station": "hand_or_workbench" if len(ingredients) <= 4 else "workbench",
            "result": {"item": reference(result["id"], items, "stew output"),
                       "count": number(result["count"], "result stack", 1, 99, integer=True) if "count" in result else None,
                       "effects": outcome}, "recipe_remainder": "no_reference",
            "status": "effect_descriptors_only_not_measured",
        }
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "rules": rows,
        "coverage": {"definitions": len(rows), "effect_keys": len(seen_effects),
                     "runtime_active": 0, "effect_behaviour_measured": 0},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--mcmeta", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "stew report cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())["inputs"]
        registry = lambda k, group: set(names(read_json(read_pinned(args.source_dir, manifest[k])), group))
        items = registry("item_keys", "item")
        recipes, tags = exact_recipes(args.mcmeta, registry("recipe_keys", "recipe"), items)
        out = stew_facts(recipes, items, tags, registry("effect_keys", "effect"))
        out["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "source_url": f"https://github.com/misode/mcmeta/tree/{SOURCE}", "source_commit": SOURCE,
            "source_group": "stew effect fields in data/minecraft/recipe", "official_schema": SOURCE_SCHEMA,
            "inputs": {k: manifest[k] for k in ("recipe_keys", "item_keys", "effect_keys")},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as exc:
        print(f"stew facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
