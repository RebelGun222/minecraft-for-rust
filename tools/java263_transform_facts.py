"""Extract typed transmute, smithing, trim and imbue declarations from pinned Java 26.3."""
import argparse
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import zipfile

from java263_catalog import RELEASE, names, read_json, require, tag_graph
from java263_cooking_facts import SOURCE_SCHEMA, git_object
from java263_item_facts import boolean, identifier, number, read_pinned, reference, registry_group, selector
from java263_rules import SOURCE, indexed


KINDS = {"crafting_transmute", "smithing_transform", "smithing_trim", "crafting_imbue"}


def fields(row, required, optional=()):
    require(isinstance(row, dict) and set(required) <= row.keys()
            and row.keys() <= set(required) | set(optional), "unexpected transform fields")


def output(data, items, *, same_allowed=False):
    fields(data, (), ("id", "count"))
    item = data.get("id")
    require("id" in data or same_allowed, "explicit transform result item required")
    result = {"item_policy": "keep_input" if "id" not in data else "replace_id_and_defer_components",
              "count": number(data["count"], "result count", 1, 99, integer=True) if "count" in data else None}
    if "id" in data:
        result["item"] = reference(item, items, "result item")
    return result


def transform_facts(cases, items, tags, trims):
    rows = {}
    counts = Counter()
    require(len(cases) <= 8192, "unbounded recipe cohort")
    for key, raw in sorted(cases.items()):
        identifier(key, "recipe")
        require(isinstance(raw, dict), "wrong recipe type")
        ty = identifier(raw.get("type"), "recipe type").split(":", 1)[1]
        if ty not in KINDS:
            continue
        def slot(field):
            return selector(raw.get(field), items, tags, field)
        if ty == "crafting_transmute":
            fields(raw, ("type", "input", "material", "result"), ("category", "group", "material_count", "add_material_count_to_result"))
            limit = raw.get("material_count")
            if limit is not None:
                fields(limit, ("min", "max"))
                lo = number(limit["min"], "material count minimum", 1, 8, integer=True)
                hi = number(limit["max"], "material count maximum", lo, 8, integer=True)
                limit = {"min": lo, "max": hi}
            scale = boolean(raw["add_material_count_to_result"], "add material to result") if "add_material_count_to_result" in raw else None
            row = {"station": "crafting", "slots": {"input": slot("input"), "material": slot("material")},
                   "material_count": limit, "add_material_count_to_result": scale, "output": output(raw["result"], items, same_allowed=True)}
        elif ty in ("smithing_transform", "smithing_trim"):
            final = "result" if ty == "smithing_transform" else "pattern"
            fields(raw, ("type", "template", "base", "addition", final))
            row = {"station": "smithing", "slots": {n: slot(n) for n in ("template", "base", "addition")}}
            if ty == "smithing_transform":
                row["output"] = output(raw["result"], items)
            else:
                row["pattern"] = reference(raw["pattern"], trims, "trim pattern")
        else:
            fields(raw, ("type", "source", "material", "result"))
            row = {"station": "crafting", "slots": {"source": slot("source"), "material": slot("material")},
                   "output": output(raw["result"], items)}
        rows[key] = {"kind": ty, "status": "structure_only_stack_payload_not_interpreted", **row}
        counts[ty] += 1
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "rules": rows,
        "coverage": {"definitions": len(rows), "groups": dict(sorted(counts.items())),
                     "custom_stacks_simulated": 0, "gameplay_measurements": 0},
    }


def read_trim_registry(root, pin):
    src = read_pinned(root, pin)
    with zipfile.ZipFile(BytesIO(src)) as z:
        records = z.namelist()
        require(len(set(records)) == len(records), "duplicate archive names")
        def member(k):
            info = z.getinfo(f"net/minestom/data/{k}.json")
            require(not info.is_dir() and info.file_size < 24 * 1024 * 1024, f"invalid transform registry: {k}")
            return read_json(z.read(info))
        version = member("constants")
        require((version.get("name"), version.get("protocol"), version.get("world")) == RELEASE,
                "wrong transform registry target")
        return set(registry_group({"trim": member("trim_pattern")}, "trim"))


def exact_recipes(root, expected, items):
    require(git_object(root, "rev-parse", "HEAD").decode("ascii").strip() == SOURCE, "wrong mcmeta revision")
    require(not git_object(root, "status", "--porcelain", "--untracked-files=all").strip(), "modified source checkout")
    ver = read_json((root / "version.json").read_bytes())
    require((ver.get("id"), ver.get("protocol_version"), ver.get("data_version")) == RELEASE, "wrong reference version")
    r = root / "data/minecraft"
    recipes = indexed(r / "recipe")
    require(set(recipes) == expected, "source recipe coverage differs from pinned registry")
    tags = tag_graph(indexed(r / "tags/item"), items)
    return recipes, set(tags)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--mcmeta", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "transform report cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())["inputs"]
        pin = manifest["minestom_data"]
        items = set(names(read_json(read_pinned(args.source_dir, manifest["item_keys"])), "item"))
        expected = set(names(read_json(read_pinned(args.source_dir, manifest["recipe_keys"])), "recipe"))
        recipes, tags = exact_recipes(args.mcmeta, expected, items)
        out = transform_facts(recipes, items, tags, read_trim_registry(args.source_dir, pin))
        out["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "source_url": f"https://github.com/misode/mcmeta/tree/{SOURCE}", "source_commit": SOURCE,
            "source_cohort": "data/minecraft/recipe", "official_schema": SOURCE_SCHEMA,
            "inputs": {k: {field: v for field, v in manifest[k].items() if field != "members"}
                       for k in ("minestom_data", "item_keys", "recipe_keys")},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as exc:
        print(f"transform facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
