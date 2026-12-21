"""Normalize exact 26.3 potion input/reagent/result identities, without brewing simulation."""
import argparse
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import zipfile

from java263_catalog import RELEASE, names, read_json, require
from java263_cooking_facts import SOURCE_SCHEMA, git_object, valid_keys
from java263_item_facts import identifier, read_pinned, reference, registry_group
from java263_rules import SOURCE


def identity(bottle, potion, reagent):
    # The separator is invalid in source identifiers; these are distinct fields.
    return "|".join((bottle, potion, reagent))


def brewing_facts(cases, items, potions):
    rows, index = {}, {}
    bottles, results = Counter(), Counter()
    require(len(cases) <= 4096, "unbounded brewing recipe group")
    for recipe, raw in sorted(cases.items()):
        identifier(recipe, "brewing recipe")
        require(recipe.startswith("minecraft:brewing/"), "non-brewing recipe key")
        valid_keys(raw, ("type", "input", "reagent", "output"), "brewing recipe")
        require(raw["type"] == "minecraft:brewing", f"wrong station type for {recipe}")
        inp, reagent, out = raw["input"], raw["reagent"], raw["output"]
        valid_keys(inp, ("item", "potion_contents"), "brewing input")
        valid_keys(inp["potion_contents"], ("potions",), "brewing potion filter")
        valid_keys(reagent, ("item",), "brewing reagent")
        valid_keys(out, ("id", "components"), "brewing output")
        valid_keys(out["components"], ("minecraft:potion_contents",), "brewing output components")
        content = out["components"]["minecraft:potion_contents"]
        valid_keys(content, ("potion",), "brewing output potion")
        item = reference(inp["item"], items, "input bottle")
        pid = reference(inp["potion_contents"]["potions"], potions, "input potion")
        catalyst = reference(reagent["item"], items, "reagent")
        output = reference(out["id"], items, "output bottle")
        outcome = reference(content["potion"], potions, "output potion")
        key = identity(item, pid, catalyst)
        require(key not in index, f"overlapping brewing recipe selection at {recipe}")
        index[key] = recipe
        rows[recipe] = {"input": {"item": item, "potion": pid}, "reagent": catalyst,
                        "result": {"item": output, "potion": outcome},
                        "status": "exact_typed_reference_not_measured"}
        bottles[item] += 1
        results[output] += 1
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "station": "minecraft:brewing_stand", "rules": rows, "by_input": index,
        "coverage": {"definitions": len(rows), "input_bottle_groups": dict(bottles),
                     "output_bottle_groups": dict(results), "runtime_active": 0,
                     "custom_potion_effects_interpreted": 0, "gameplay_measurements": 0},
    }


def select_brew(report, bottle, potion, reagent):
    if potion is None:
        return None
    for value in (bottle, potion, reagent):
        identifier(value, "brew selection")
    recipe = report["by_input"].get(identity(bottle, potion, reagent))
    return report["rules"][recipe] if recipe is not None else None


def read_potions(path, pin):
    src = read_pinned(path, pin)
    with zipfile.ZipFile(BytesIO(src)) as z:
        records = z.namelist()
        require(len(set(records)) == len(records), "duplicate archive names")
        def member(k):
            info = z.getinfo(f"net/minestom/data/{k}.json")
            require(not info.is_dir() and info.file_size < 24 * 1024 * 1024, f"invalid brewing registry: {k}")
            return read_json(z.read(info))
        version = member("constants")
        require((version.get("name"), version.get("protocol"), version.get("world")) == RELEASE,
                "wrong potion registry target")
        return set(registry_group({"potion": member("potion")}, "potion"))


def read_cases(root, expected):
    require(git_object(root, "rev-parse", "HEAD").decode("ascii").strip() == SOURCE, "wrong mcmeta revision")
    read = lambda p: read_json(git_object(root, "show", f"{SOURCE}:{p}"))
    ver = read("version.json")
    require((ver.get("id"), ver.get("protocol_version"), ver.get("data_version")) == RELEASE, "wrong reference version")
    directory = "data/minecraft/recipe"
    own = []
    for path in git_object(root, "ls-tree", "-r", "--name-only", f"{SOURCE}:{directory}/brewing").decode("utf-8").splitlines():
        require(path.endswith(".json"), "unrecognized brewing member")
        own.append(identifier("minecraft:brewing/" + path[:-5], "brewing member"))
    require(len(set(own)) == len(own) and set(own) == expected, "brewing source coverage differs from pinned registry")
    return {key: read(f"{directory}/{key.split(':', 1)[1]}.json") for key in sorted(own)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True, help="directory with the pinned independent item artifact")
    parser.add_argument("--mcmeta", type=Path, required=True, help="local pinned 26.3-data git checkout")
    parser.add_argument("--output", type=Path, required=True, help="new report file outside Atomic repository")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "brewing report cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())["inputs"]
        pin = manifest["minestom_data"]
        items = set(names(read_json(read_pinned(args.source_dir, manifest["item_keys"])), "item"))
        brewing_ids = {k for k in names(read_json(read_pinned(args.source_dir, manifest["recipe_keys"])), "recipe")
                       if k.startswith("minecraft:brewing/")}
        require(bool(brewing_ids), "pinned recipe group is empty")
        out = brewing_facts(read_cases(args.mcmeta, brewing_ids), items, read_potions(args.source_dir, pin))
        out["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "source_url": f"https://github.com/misode/mcmeta/tree/{SOURCE}", "source_commit": SOURCE,
            "source_group": "data/minecraft/recipe/brewing", "official_schema": SOURCE_SCHEMA,
            "inputs": {k: {field: v for field, v in manifest[k].items() if field != "members"}
                       for k in ("minestom_data", "item_keys", "recipe_keys")},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as exc:
        print(f"brewing facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
