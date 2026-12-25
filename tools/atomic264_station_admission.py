"""Read-only admission report: pinned 26.4 recipe/fuel data, no world changes."""
import collections
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "atomic-client" / "assets"
rules = json.loads((ASSETS / "recipe-rules-26.4.json").read_text())
fuels = json.loads((ASSETS / "fuels-26.4.json").read_text())
assert fuels["version"] == "26.4"
expected = {"smelting": (73, 163), "blasting": (25, 62), "smoking": (9, 9)}
report = {}
for station, counts in expected.items():
    by_input = collections.defaultdict(list)
    selected = {k: v for k, v in rules["recipes"].items() if v.get("station") == station}
    for key, row in selected.items():
        assert row["kind"] == "processing"
        for ingredient in row["ingredient"]:
            keys = rules["item_tags"][ingredient[1:]] if ingredient.startswith("#") else [ingredient]
            for item in keys:
                by_input[item].append(key)
    assert (len(selected), len(by_input)) == counts
    assert all(len(set(ids)) == 1 for ids in by_input.values())
    report[station] = {"recipe_count": len(selected), "distinct_inputs": len(by_input), "ambiguous": 0}
    if station == "smoking":
        report[station]["inputs"] = sorted(by_input)
report["station_recipes"] = {
    key: rules["recipes"][key]
    for key in ["minecraft:blast_furnace", "minecraft:smoker", "minecraft:smooth_stone", "minecraft:stone"]
}
report["fuel_keys"] = len(fuels["fuels"])
report["oak_planks_burn_and_speed"] = fuels["fuels"]["minecraft:oak_planks"]
print(json.dumps(report, indent=2))
