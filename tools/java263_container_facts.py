"""Normalize the pinned 26.3 container loot cohort offline, not block/entity/fishing."""
import argparse
from pathlib import Path
import json
import subprocess
import sys

from java263_catalog import RELEASE, names, read_json, require
from java263_cooking_facts import SOURCE_SCHEMA, git_object
from java263_item_facts import identifier, read_pinned
from java263_rules import SOURCE, Unsupported, entries, expand_tags, indexed, loot, need, verify_options


DIRECTORIES = ("chests", "barrels", "dispensers", "pots")


def normalise_containers(raw, items, tags, predicates, on_unavailable=None):
    require(isinstance(raw, dict) and len(raw) <= 1024, "unbounded container table cohort")
    accepted, directory, unsupported = {}, {}, {}
    for key, data in sorted(raw.items()):
        identifier(key, "container table")
        family = key.split(":", 1)[1].split("/", 1)[0]
        require(family in DIRECTORIES, "outside the supported container source groups")
        directory[key] = family
        try:
            tab = loot(data, predicates, on_unavailable)
            need(tab["context"] == "container", f"context is not container for {key}")
            for e in entries(tab):
                if e["kind"] == "item":
                    verify_options([e["item"]], items, tags)
                if e["kind"] == "tag":
                    verify_options(["#" + e["tag"]], items, tags)
            accepted[key] = tab
        except (ValueError, KeyError, TypeError) as exc:
            unsupported[key] = str(exc)

    closed = {}
    def visit(key, active):
        need(key not in active, f"container reference cycle at {key}")
        need(len(active) <= 48, f"container reference nesting limit at {key}")
        need(key in accepted, f"unavailable nested container table {key}")
        if key in closed:
            return
        tab = accepted[key]
        for e in entries(tab):
            if e["kind"] == "table":
                visit(e["table"], active | {key})
        closed[key] = tab
    for key in accepted:
        try:
            visit(key, set())
        except Unsupported as exc:
            unsupported[key] = str(exc)

    coverage = {f: {"definitions": sum(x == f for x in directory.values()),
                    "admitted": sum(directory[k] == f for k in closed)}
                for f in DIRECTORIES if f in directory.values()}
    pack = {"schema": 1, "target": RELEASE[0], "provenance": "local_container_reference",
            "items": sorted(items), "item_tags": tags, "enchantment_tags": {},
            "recipes": {}, "loot": dict(sorted(closed.items()))}
    ledger = {"schema_version": 1, "target": {"edition": "java", "version": RELEASE[0],
                                               "protocol": RELEASE[1], "data_version": RELEASE[2]},
              "definitions": len(directory), "admitted": len(closed), "by_directory": coverage,
              "unsupported": dict(sorted(unsupported.items())), "runtime_active": 0,
              "gameplay_measurements": 0}
    return pack, ledger


def exact_containers(root, items):
    require(git_object(root, "rev-parse", "HEAD").decode("ascii").strip() == SOURCE, "wrong mcmeta revision")
    require(not git_object(root, "status", "--porcelain", "--untracked-files=all").strip(), "modified source checkout")
    read = lambda p: read_json(git_object(root, "show", f"{SOURCE}:{p}"))
    ver = read("version.json")
    require((ver.get("id"), ver.get("protocol_version"), ver.get("data_version")) == RELEASE, "wrong reference version")
    tables = {}
    for folder in DIRECTORIES:
        directory = f"data/minecraft/loot_table/{folder}"
        files = git_object(root, "ls-tree", "-r", "--name-only", f"{SOURCE}:{directory}").decode("utf-8").splitlines()
        require(bool(files), f"missing container reference group {folder}")
        for path in files:
            require(path.endswith(".json"), "unknown container reference member")
            key = identifier(f"minecraft:{folder}/{path[:-5]}", "container table key")
            require(key not in tables, "duplicate container table identity")
            tables[key] = read(f"{directory}/{path}")
    predicates = indexed(root / "data/minecraft/predicate")
    raw_tags = indexed(root / "data/minecraft/tags/item")
    require(bool(raw_tags) and bool(predicates), "pinned checkout must expose predicates and item tags")
    tags = expand_tags({k: row["values"] for k, row in raw_tags.items()}, items)
    return tables, tags, predicates


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--mcmeta", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new directory outside Atomic")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "container facts cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())["inputs"]
        pin = manifest["item_keys"]
        items = set(names(read_json(read_pinned(args.source_dir, pin)), "item"))
        tables, tags, predicates = exact_containers(args.mcmeta, items)
        packet, coverage = normalise_containers(tables, items, tags, predicates)
        coverage["provenance"] = {"policy": "offline factual reference, no runtime, no raw source redistribution",
                                  "source_commit": SOURCE, "source_url": f"https://github.com/misode/mcmeta/tree/{SOURCE}",
                                  "official_schema": SOURCE_SCHEMA, "item_keys": pin}
        args.output.mkdir()
        for filename, obj in (("container-rules-26.3.json", packet), ("coverage.json", coverage)):
            with (args.output / filename).open("x", encoding="utf-8", newline="\n") as f:
                json.dump(obj, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
                f.write("\n")
        print(json.dumps({k: v for k, v in coverage.items() if k != "unsupported"}, sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as exc:
        print(f"container facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
