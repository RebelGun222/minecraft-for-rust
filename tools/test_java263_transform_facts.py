import unittest

from java263_catalog import CatalogError
from java263_transform_facts import transform_facts


class TransformTests(unittest.TestCase):
    def fixtures(self):
        items = {"minecraft:demo_map", "minecraft:copy_paper", "minecraft:demo_base", "minecraft:demo_catalyst",
                 "minecraft:demo_upgrade", "minecraft:demo_template", "minecraft:demo_trim", "minecraft:demo_capsule"}
        tags = {"minecraft:demo_bases"}
        trims = {"minecraft:demo_coil"}
        cases = {
            "minecraft:copy": {"type": "minecraft:crafting_transmute", "group": "synthetic",
                "input": "minecraft:demo_map", "material": "minecraft:copy_paper",
                "material_count": {"min": 1, "max": 8}, "add_material_count_to_result": True, "result": {}},
            "minecraft:upgrade": {"type": "minecraft:smithing_transform", "template": "minecraft:demo_template",
                "base": "#minecraft:demo_bases", "addition": "minecraft:demo_catalyst",
                "result": {"id": "minecraft:demo_upgrade"}},
            "minecraft:trim": {"type": "minecraft:smithing_trim", "template": "minecraft:demo_template",
                "base": "#minecraft:demo_bases", "addition": "minecraft:demo_trim", "pattern": "minecraft:demo_coil"},
            "minecraft:imbue": {"type": "minecraft:crafting_imbue", "material": "minecraft:copy_paper",
                "source": "minecraft:demo_capsule", "result": {"id": "minecraft:demo_upgrade", "count": 8}},
        }
        return cases, items, tags, trims

    def test_map_cloning_is_not_a_zero_item_or_one_stack_recipe(self):
        report = transform_facts(*self.fixtures())
        row = report["rules"]["minecraft:copy"]
        self.assertEqual(row["material_count"], {"min": 1, "max": 8})
        self.assertTrue(row["add_material_count_to_result"])
        self.assertEqual(row["output"], {"item_policy": "keep_input", "count": None})
        self.assertEqual(report["coverage"]["custom_stacks_simulated"], 0)

    def test_station_slot_roles_and_result_policies_are_distinct(self):
        report = transform_facts(*self.fixtures())
        rule = report["rules"]["minecraft:upgrade"]
        self.assertEqual(rule["station"], "smithing")
        self.assertEqual(rule["slots"]["base"], {"tag": "minecraft:demo_bases"})
        self.assertEqual(rule["slots"]["template"], {"values": ["minecraft:demo_template"]})
        self.assertEqual(report["rules"]["minecraft:trim"]["pattern"], "minecraft:demo_coil")
        self.assertNotIn("output", report["rules"]["minecraft:trim"])
        self.assertEqual(report["rules"]["minecraft:imbue"]["output"]["count"], 8)

    def test_unknown_reference_inverted_range_or_payload_is_rejected(self):
        cases, i, t, p = self.fixtures()
        cases["minecraft:trim"]["pattern"] = "minecraft:bogus"
        with self.assertRaises(CatalogError):
            transform_facts(cases, i, t, p)
        cases, i, t, p = self.fixtures()
        cases["minecraft:copy"]["material_count"] = {"min": 7, "max": 1}
        with self.assertRaises(CatalogError):
            transform_facts(cases, i, t, p)
        cases, i, t, p = self.fixtures()
        cases["minecraft:upgrade"]["result"]["components"] = {"minecraft:unknown": True}
        with self.assertRaises(CatalogError):
            transform_facts(cases, i, t, p)


if __name__ == "__main__":
    unittest.main()
