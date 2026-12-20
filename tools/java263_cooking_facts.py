"""Extract factual Java 26.3 fuel station results offline, not recipes or simulation."""
import argparse
from io import BytesIO
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import zipfile

from java263_catalog import RELEASE, require, read_json
from java263_item_facts import identifier, number, read_pinned, registry_group
from java263_rules import SOURCE


STATIONS = {"smelting": "minecraft:furnace", "blasting": "minecraft:blast_furnace", "smoking": "minecraft:smoker"}
BREWING = "minecraft:brewing_stand"
SOURCE_SCHEMA = "https://feedback.minecraft.net/hc/en-us/articles/48913133328013-Minecraft-Java-Edition-26-3"
FAST = "minecraft:block/fast_cooking"
CONTEXTS = {*STATIONS.values(), BREWING}
I32 = (-(2**31), 2**31 - 1)


def bounded_integer(value, label):
    return number(value, label, *I32, integer=True)


def bounded_f32(value, label):
    value = number(value, label, -3.4e38, 3.4e38)
    return struct.unpack("<f", struct.pack("<f", value))[0]


def valid_keys(row, expected, label):
    # The source contains only these semantics; no unsupported keys are ignored.
    require(isinstance(row, dict) and set(row) == set(expected), f"invalid {label} fields")


class Resolver:
    def __init__(self, providers, predicates):
        self.providers = providers
        self.predicates = predicates

    def get(self, domain, value, station):
        require(domain in ("int", "float"), "unknown provider domain")
        require(station in CONTEXTS, "fuel requires a supported block context")
        return self.evaluate(domain, value, station, frozenset(), 0)

    def evaluate(self, domain, value, station, active, depth):
        require(depth <= 32, "fuel provider exceeds nesting budget")
        next_depth = depth + 1
        if type(value) in (int, float):
            return bounded_integer(value, domain) if domain == "int" else bounded_f32(value, domain)
        if isinstance(value, str):
            identifier(value, "fuel provider")
            require(value in self.providers[domain], f"unknown {domain} provider {value}")
            require(value not in active, f"fuel provider cycle {value}")
            return self.evaluate(domain, self.providers[domain][value], station, active | {value}, next_depth)
        require(isinstance(value, dict), "invalid fuel provider")
        kind = value.get("type")
        if kind == "minecraft:conditional":
            valid_keys(value, ("type", "condition", "on_true", "on_false"), "fuel conditional")
            p = value["condition"]
            identifier(p, "fuel predicate")
            require(p in self.predicates, f"unknown fuel predicate {p}")
            condition = self.predicates[p]
            valid_keys(condition, ("type", "blocks"), "fuel predicate")
            blocks = condition["blocks"]
            require(condition["type"] == "minecraft:match_block" and isinstance(blocks, list)
                    and 0 < len(blocks) <= 64, "unsupported fuel predicate")
            for x in blocks:
                identifier(x, "predicate block")
            require(len(set(blocks)) == len(blocks), "duplicate fuel predicate block")
            branch = value["on_true" if station in blocks else "on_false"]
            return self.evaluate(domain, branch, station, active, next_depth)
        if kind == "minecraft:div":
            valid_keys(value, ("type", "left", "right"), "fuel division")
            a = self.evaluate(domain, value["left"], station, active, next_depth)
            b = self.evaluate(domain, value["right"], station, active, next_depth)
            require(b != 0, "fuel provider division by zero")
            if domain == "int":
                return bounded_integer((abs(a) // abs(b)) * (-1 if (a < 0) != (b < 0) else 1), "fuel quotient")
            return bounded_f32(a / b, "fuel quotient")
        require(False, f"unsupported fuel provider type {kind}")


def resolve_fuels(records, resolver):
    cook, brew = {}, {}
    for key, row in sorted(registry_group({"items": records}, "items").items()):
        fields = row["components"]
        require(isinstance(fields, dict), f"invalid components on {key}")
        if "minecraft:cooking_fuel" in fields:
            value = fields["minecraft:cooking_fuel"]
            valid_keys(value, ("burn_time", "speed_multiplier"), "cooking fuel")
            station_results = {}
            for station, block in STATIONS.items():
                ticks = resolver.get("int", value["burn_time"], block)
                speed = resolver.get("float", value["speed_multiplier"], block)
                require(ticks > 0 and speed > 0.0, f"invalid fuel ticks or speed on {key}/{station}")
                station_results[station] = {"burn_ticks": ticks, "speed_multiplier": speed}
            cook[key] = {"stations": station_results, "fuel_remainder": {"status": "no_reference"},
                         "status": "derived_from_exact_reference_not_measured"}
        if "minecraft:brewing_fuel" in fields:
            value = fields["minecraft:brewing_fuel"]
            valid_keys(value, ("uses", "speed_multiplier"), "brewing fuel")
            uses = resolver.get("int", value["uses"], BREWING)
            speed = resolver.get("float", value["speed_multiplier"], BREWING)
            require(uses > 0 and speed > 0.0, f"invalid brewing uses or speed on {key}")
            brew[key] = {"uses": uses, "speed_multiplier": speed, "fuel_remainder": {"status": "no_reference"},
                         "status": "derived_from_exact_reference_not_measured"}
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "cooking": cook, "brewing": brew,
        "coverage": {"cooking_fuels": len(cook), "cooking_station_pairs": len(cook) * len(STATIONS),
                     "brewing_fuels": len(brew), "fuel_remainders_verified": 0, "gameplay_measurements": 0},
    }


def git_object(root, *args):
    env = {**os.environ, "GIT_NO_LAZY_FETCH": "1", "GIT_OPTIONAL_LOCKS": "0"}
    out = subprocess.check_output(["git", "-C", str(root), *args], timeout=10, env=env)
    require(len(out) <= 256 * 1024, "reference object too large")
    return out


def read_recipe_source(root):
    require(git_object(root, "rev-parse", "HEAD").decode("ascii").strip() == SOURCE, "wrong mcmeta revision")
    read = lambda p: read_json(git_object(root, "show", f"{SOURCE}:{p}"))
    ver = read("version.json")
    require((ver.get("id"), ver.get("protocol_version"), ver.get("data_version")) == RELEASE,
            "wrong exact reference version")
    providers, members = {}, {}
    for domain in ("int", "float"):
        directory = f"data/minecraft/context_{domain}_provider"
        names = git_object(root, "ls-tree", "-r", "--name-only", f"{SOURCE}:{directory}").decode("utf-8").splitlines()
        members[domain] = [f"{directory}/{name}" for name in names if name.startswith(("cooking/", "brewing/"))
                           and name.endswith(".json")]
        require(0 < len(members[domain]) <= 64, f"unbounded {domain} provider set")
        providers[domain] = {}
        for file in members[domain]:
            name = identifier(f"minecraft:{file[len(directory)+1:-5]}", f"{domain} source provider")
            providers[domain][name] = read(file)
    member = "data/minecraft/predicate/block/fast_cooking.json"
    members["predicate"] = [member]
    return Resolver(providers, {FAST: read(member)}), members


def read_items(root, pin):
    src = read_pinned(root, pin)
    with zipfile.ZipFile(BytesIO(src)) as z:
        records = z.namelist()
        require(len(set(records)) == len(records), "duplicate archive names")
        def member(k):
            info = z.getinfo(f"net/minestom/data/{k}.json")
            require(not info.is_dir() and info.file_size < 24 * 1024 * 1024, f"invalid member length: {k}")
            return read_json(z.read(info))
        version = member("constants")
        require((version.get("name"), version.get("protocol"), version.get("world")) == RELEASE,
                "wrong item component target")
        return member("item")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True, help="directory with the pinned independent item artifact")
    parser.add_argument("--mcmeta", type=Path, required=True, help="local pinned 26.3-data git checkout")
    parser.add_argument("--output", type=Path, required=True, help="new report file outside Atomic repository")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "fuel facts cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())
        pin = manifest["inputs"]["minestom_data"]
        items = read_items(args.source_dir, pin)
        resolver, members = read_recipe_source(args.mcmeta)
        report = resolve_fuels(items, resolver)
        report["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "source_url": f"https://github.com/misode/mcmeta/tree/{SOURCE}", "source_commit": SOURCE,
            "source_members": members, "official_schema": SOURCE_SCHEMA,
            "minestom_data": {k: v for k, v in pin.items() if k != "members"},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(report, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(report["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as exc:
        print(f"fuel facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
