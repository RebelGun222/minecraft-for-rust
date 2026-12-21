import unittest

from java263_catalog import CatalogError
from java263_brewing_facts import brewing_facts, select_brew


class BrewingFactsTests(unittest.TestCase):
    def fixtures(self):
        items = {"minecraft:test_potion", "minecraft:test_splash", "minecraft:test_powder", "minecraft:test_stone"}
        potions = {"minecraft:thin", "minecraft:thick", "minecraft:clouded"}
        cases = {
            "minecraft:brewing/to_splash": {
                "type": "minecraft:brewing",
                "input": {"item": "minecraft:test_potion", "potion_contents": {"potions": "minecraft:thin"}},
                "reagent": {"item": "minecraft:test_powder"},
                "output": {"id": "minecraft:test_splash", "components": {"minecraft:potion_contents": {"potion": "minecraft:clouded"}}},
            },
            "minecraft:brewing/to_thick": {
                "type": "minecraft:brewing",
                "input": {"item": "minecraft:test_potion", "potion_contents": {"potions": "minecraft:thick"}},
                "reagent": {"item": "minecraft:test_powder"},
                "output": {"id": "minecraft:test_potion", "components": {"minecraft:potion_contents": {"potion": "minecraft:thick"}}},
            },
        }
        return cases, items, potions

    def test_potion_id_cannot_be_substituted_by_same_bottle_or_wrong_reagent(self):
        result = brewing_facts(*self.fixtures())
        got = select_brew(result, "minecraft:test_potion", "minecraft:thin", "minecraft:test_powder")
        self.assertEqual(got["result"], {"item": "minecraft:test_splash", "potion": "minecraft:clouded"})
        diff = select_brew(result, "minecraft:test_potion", "minecraft:thick", "minecraft:test_powder")
        self.assertEqual(diff["result"], {"item": "minecraft:test_potion", "potion": "minecraft:thick"})
        self.assertIsNone(select_brew(result, "minecraft:test_potion", None, "minecraft:test_powder"))
        self.assertIsNone(select_brew(result, "minecraft:test_splash", "minecraft:thin", "minecraft:test_powder"))
        self.assertIsNone(select_brew(result, "minecraft:test_potion", "minecraft:thin", "minecraft:test_stone"))
        self.assertEqual(result["coverage"]["definitions"], 2)
        self.assertEqual(result["coverage"]["runtime_active"], 0)

    def test_ambiguous_match_and_unknown_references_or_components_are_never_silent(self):
        cases, i, p = self.fixtures()
        cases["minecraft:brewing/duplicate"] = cases["minecraft:brewing/to_splash"]
        with self.assertRaises(CatalogError):
            brewing_facts(cases, i, p)
        cases, i, p = self.fixtures()
        cases["minecraft:brewing/to_splash"]["input"]["potion_contents"]["potions"] = "minecraft:unknown"
        with self.assertRaises(CatalogError):
            brewing_facts(cases, i, p)
        cases, i, p = self.fixtures()
        cases["minecraft:brewing/to_splash"]["output"]["components"]["minecraft:arbitrary_data"] = True
        with self.assertRaises(CatalogError):
            brewing_facts(cases, i, p)


if __name__ == "__main__":
    unittest.main()
