import unittest

from java263_catalog import CatalogError
from java263_stew_facts import stew_facts


class StewFactTests(unittest.TestCase):
    def fixture(self):
        items = {"minecraft:test_bowl", "minecraft:test_shroom", "minecraft:test_herb", "minecraft:test_stew"}
        tags = {"minecraft:fungi"}
        effects = {"minecraft:test_echo", "minecraft:test_fog"}
        cases = {"minecraft:stew_demo": {"type": "minecraft:crafting_shapeless", "group": "synthetic",
             "ingredients": ["minecraft:test_bowl", "minecraft:test_shroom", "#minecraft:fungi", "minecraft:test_herb"],
             "result": {"id": "minecraft:test_stew", "components": {"minecraft:suspicious_stew_effects": [
                 {"id": "minecraft:test_echo", "duration": 12}, {"id": "minecraft:test_fog", "duration": 201},
             ]}}}}
        return cases, items, tags, effects

    def test_preserve_sequence_and_duration_type_without_simulating_steep(self):
        report = stew_facts(*self.fixture())
        stew = report["rules"]["minecraft:stew_demo"]
        self.assertEqual(stew["result"]["effects"], [{"effect": "minecraft:test_echo", "ticks": 12},
                                                     {"effect": "minecraft:test_fog", "ticks": 201}])
        self.assertEqual(stew["ingredients"][2], {"tag": "minecraft:fungi"})
        self.assertIsNone(stew["result"]["count"])
        self.assertEqual(stew["recipe_remainder"], "no_reference")
        self.assertEqual(report["coverage"]["runtime_active"], 0)

    def test_unknown_effect_missing_duration_and_other_payload_fail_explicitly(self):
        for mode in ("unknown", "duration", "other"):
            rules, items, tags, effects = self.fixture()
            components = rules["minecraft:stew_demo"]["result"]["components"]
            row = components["minecraft:suspicious_stew_effects"][0]
            if mode == "unknown":
                row["id"] = "minecraft:wrong"
            elif mode == "duration":
                del row["duration"]
            else:
                components["minecraft:other"] = []
            with self.assertRaises(CatalogError):
                stew_facts(rules, items, tags, effects)


if __name__ == "__main__":
    unittest.main()
