"""Compare separate offline 26.3 recipe cohorts without counting them as playable."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

from java263_catalog import RELEASE, names, read_json, require
from java263_item_facts import identifier, read_pinned
from java263_rules import SOURCE


EXTRA = ("brewing", "transform", "stew")
TARGET = {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]}


def recipe_index(rows):
    require(isinstance(rows, dict) and len(rows) <= 8192, "invalid recipe index")
    return {identifier(k, "recipe index") for k in rows}


def compare_recipe_coverage(expected, base, base_report, extra):
    require(base.get("schema") == 1 and base.get("target") == RELEASE[0]
            and base.get("provenance") == "local_reference", "wrong base recipe packet")
    require(base_report["totals"]["recipes"] == len(expected), "wrong base recipe coverage denominator")
    start = recipe_index(base["recipes"])
    rejected = base_report["rejected"].get("recipe", {})
    rest = recipe_index(rejected)
    require(not start & rest and start | rest == expected, "base recipe partitions disagree with the official key set")
    require(set(extra) == set(EXTRA), "missing or unknown independent recipe cohort")
    totals = {"basic_grid_and_processors": len(start)}
    only_explicit_basic_remainders = sum("remainders" in row for row in base["recipes"].values())
    require(only_explicit_basic_remainders == base_report["recipes_with_remainders"],
            "base remainder count disagrees")
    known = set(start)
    for cohort in EXTRA:
        report = extra[cohort]
        require(report.get("schema_version") == 1 and report.get("target") == TARGET
                and report["provenance"]["source_commit"] == SOURCE, f"wrong source/version for {cohort}")
        rows = recipe_index(report["rules"])
        require(rows <= rest and not rows & known, f"new/duplicate recipe ID in {cohort}")
        known.update(rows)
        totals[cohort] = len(rows)
    return {
        "schema_version": 1,
        "target": TARGET,
        "known_registry": len(expected),
        "unique_structured": len(known),
        "cohorts": totals,
        "base_recipes_with_explicit_remainders": only_explicit_basic_remainders,
        "unmodeled": {k: rejected[k] for k in sorted(expected - known)},
        "runtime": "not_measured_by_offline_union",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True, help="directory with the pinned registry key files")
    parser.add_argument("--basic", type=Path, required=True, help="local result directory of java263_rules")
    for group in EXTRA:
        parser.add_argument("--" + group, type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "coverage output cannot be written inside Atomic")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())["inputs"]
        pin = manifest["recipe_keys"]
        keys = set(names(read_json(read_pinned(args.source_dir, pin)), "recipe"))
        files = {"base_rules": args.basic / "rules-26.3.json", "base_coverage": args.basic / "coverage.json",
                 **{g: getattr(args, g) for g in EXTRA}}
        inputs = {}
        hashes = {}
        for role, file in files.items():
            require(file.stat().st_size <= 16 * 1024 * 1024, f"unbounded report size: {role}")
            with file.open("rb") as f:
                raw = f.read(16 * 1024 * 1024 + 1)
            require(len(raw) <= 16 * 1024 * 1024, f"report changed size: {role}")
            inputs[role] = read_json(raw)
            hashes[role] = hashlib.sha256(raw).hexdigest()
        out = compare_recipe_coverage(keys, inputs.pop("base_rules"), inputs.pop("base_coverage"), inputs)
        out["provenance"] = {"registry": pin, "local_report_sha256": hashes, "recipe_source_commit": SOURCE}
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps({k: v for k, v in out.items() if k != "unmodeled"}, sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError) as exc:
        print(f"recipe coverage rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
