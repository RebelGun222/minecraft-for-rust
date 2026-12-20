import unittest

from java263_catalog import CatalogError
from java263_mining_facts import mining_facts


class MiningFactTests(unittest.TestCase):
    def fixture(self):
        names = ("amber_ore", "soil", "chalk")
        return {
            "blocks": [{"key": "minecraft:" + name} for name in names],
            "block_tags": {
                "minecraft:soft": ["minecraft:chalk"],
                "minecraft:stone": ["minecraft:amber_ore", "#minecraft:soft"],
                "minecraft:not_for_tool": ["minecraft:amber_ore"],
            },
            "items": [{"key": "minecraft:test_pickaxe"}],
            "block_parameters": {
                "minecraft:amber_ore": {"requires_tool_flag": True, "allowed_harvest_tool_hints": ["minecraft:test_pickaxe"]},
                "minecraft:soil": {"requires_tool_flag": False, "allowed_harvest_tool_hints": ["minecraft:test_pickaxe"]},
                "minecraft:chalk": {"requires_tool_flag": False, "allowed_harvest_tool_hints": []},
            },
            "tools": {
                "minecraft:test_pickaxe": {
                    "rules": [
                        {"selector": "#minecraft:not_for_tool", "correct_for_drops": False, "speed": None},
                        {"selector": "#minecraft:stone", "correct_for_drops": True, "speed": 3.25},
                        {"selector": "minecraft:amber_ore", "correct_for_drops": True, "speed": 6},
                        {"selector": "minecraft:chalk", "correct_for_drops": None, "speed": 2},
                    ],
                    "default_mining_speed": None, "damage_per_block": 0,
                },
            },
        }

    def test_explicit_speed_and_drop_pick_independent_ordered_fields(self):
        report = mining_facts(self.fixture())
        tool = report["tools"]["minecraft:test_pickaxe"]
        ore = tool["matched_blocks"]["minecraft:amber_ore"]
        self.assertEqual(ore["matched_rules"], [0, 1, 2])
        self.assertEqual(ore["speed"], {"value": 3.25, "rule": 1})
        self.assertEqual(ore["correct_for_drops"], {"value": False, "rule": 0})
        chalk = tool["matched_blocks"]["minecraft:chalk"]
        self.assertEqual(chalk["speed"], {"value": 3.25, "rule": 1})
        self.assertTrue(chalk["correct_for_drops"]["value"])
        self.assertNotIn("minecraft:soil", tool["matched_blocks"])
        self.assertIsNone(tool["default_mining_speed"])
        self.assertEqual(tool["damage_per_block"], 0)

    def test_positive_hints_compare_only_explicit_drop_rule_not_speed_or_tool_flag(self):
        report = mining_facts(self.fixture())
        self.assertEqual(report["coverage"]["positive_hints"], {"agrees": 0, "conflicts": 1, "no_explicit_rule": 1})
        self.assertEqual(report["coverage"]["matched_pairs"], 2)
        self.assertEqual(report["coverage"]["all_tool_block_pairs"], 3)
        self.assertEqual(report["coverage"]["gameplay_measurements"], 0)
        self.assertEqual(report["conflicts"][0]["block"], "minecraft:amber_ore")
        self.assertEqual(report["conflicts"][0]["rule"], 0)

    def test_unknown_reference_and_cycles_fail_without_assume_no_drop(self):
        bad = self.fixture()
        bad["tools"]["minecraft:test_pickaxe"]["rules"][0]["selector"] = "#minecraft:unknown"
        with self.assertRaises(CatalogError):
            mining_facts(bad)
        bad = self.fixture()
        bad["block_tags"]["minecraft:soft"].append("#minecraft:stone")
        with self.assertRaises(CatalogError):
            mining_facts(bad)
        bad = self.fixture()
        bad["tools"]["minecraft:test_pickaxe"]["rules"][0]["speed"] = True
        with self.assertRaises(CatalogError):
            mining_facts(bad)


if __name__ == "__main__":
    unittest.main()
