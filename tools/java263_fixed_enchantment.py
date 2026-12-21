"""Extract the one audited fixed 26.3 enchantment action into a private synthetic test wrapper."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import read_json, require
from java263_enchantment_facts import enchantment_facts, exact_sources
from java263_loot_reference import requirements

HOST = "minecraft:book"
WIND = "minecraft:wind_burst"
SOURCE_TABLE = "minecraft:chests/trial_chambers/reward_ominous_rare"
FIXTURE_TABLE = "minecraft:atomic_reference/wind_burst_i"
CONTEXT = {"name":"26.3", "edition":"java", "protocol":777, "data_version":5023}
REFERENCE_SHA = "8eca6e33cfe176c58aa5716c6087297451b949f6feb3c4662ec194268b9018b1"


def extract(source, definitions, items):
    require(source.get("schema") == "atomic_loot_reference_v1"
            and source.get("runtime_loadable") is False
            and source.get("version") == CONTEXT, "wrong structural rule reference version")
    contents = source["domains"]["containers"]["tables"][SOURCE_TABLE]["table"]
    require(contents["context"] == "container" and not contents["functions"] and
            len(contents["pools"]) == 1, "fixed enchantment context changed")
    pool = contents["pools"][0]
    matches = [
        e for e in pool["entries"]
        if any(f.get("operation") == "set_enchantments" for f in e["functions"])
    ]
    global_matches = sum(
        m.get("operation") == "set_enchantments"
        for group in source["domains"].values() for row in group["tables"].values()
        for m in requirements(row["table"])
    )
    require(len(matches) == global_matches == 1, "expected exactly one fixed enchantment")
    entry = matches[0]
    require(entry["kind"] == "item" and entry["item"] == HOST and
            {HOST, "minecraft:enchanted_book"} <= items, "unexpected fixed enchantment host")
    require(len(entry["functions"]) == 1 and not entry["conditions"] and not pool["conditions"]
            and not pool["functions"], "unexpected modifier or parent condition for the selected action")
    action = entry["functions"][0]
    require(action["system"] == "enchantment_application" and not action["conditions"],
            "unexpected fixed enchantment condition")
    require(action["parameters"] == {"enchantments":{WIND:{"op":"constant","value":1}}},
            "fixed action is not the selected one-level literal")
    require(WIND in definitions and definitions[WIND]["max_level"] == 3, "missing pinned effect range")
    # This wrapper intentionally has no original table ID, pool weights, RNG or unrelated entries.
    fixed = {"op":"set_fixed_enchantments","levels":{WIND:1},"add":False,"conditions":[]}
    example = {"kind":"item","item":HOST,"quality":0,"weight":1,"conditions":[],"functions":[fixed]}
    test_pool = {"rolls":{"op":"constant","value":1},"bonus_rolls":{"op":"constant","value":0},
                 "conditions":[],"functions":[],"entries":[example]}
    table = {"context":"container","functions":[],"random_sequence":None,"pools":[test_pool]}
    return {"schema":1,"target":"26.3","provenance":"Atomic synthetic wrapper around a fixed 26.3 metadata action, not original table/odds",
            "items":[HOST,"minecraft:enchanted_book"],"item_tags":{},"enchantment_tags":{},
            "enchantment_limits":{WIND:definitions[WIND]["max_level"]},"recipes":{},"loot":{FIXTURE_TABLE:table}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    tool = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool.parent), "keep the reference fragment outside the project")
        require(args.reference.is_file() and args.reference.stat().st_size <= 16*1024*1024,
                "reference must be a bounded local file")
        data = args.reference.read_bytes()
        require(hashlib.sha256(data).hexdigest() == REFERENCE_SHA, "unexpected structural reference fingerprint")
        raw = exact_sources(args.source_dir, read_json((tool/"java263_sources.json").read_bytes()))
        defs = enchantment_facts(raw)["enchantments"]
        packet = extract(read_json(data), defs, set(raw["items"]))
        with args.output.open("x", encoding="utf-8", newline="\n") as out:
            json.dump(packet, out, sort_keys=True, allow_nan=False, separators=(",",":"))
            out.write("\n")
        print("Verified 1 fixed action in a synthetic one-book wrapper; original table is not executable.")
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"fixed enchantment reference rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
