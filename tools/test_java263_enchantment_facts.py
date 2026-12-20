import unittest

from java263_catalog import CatalogError
from java263_enchantment_facts import enchantment_facts
from java263_item_facts import Unsupported


class EnchantmentTests(unittest.TestCase):
    def fixture(self):
        return {
            "version": {"name": "26.3", "protocol": 777, "world": 5023},
            "item_keys": ["test_pickaxe", "test_book"], "enchantment_keys": ["notch", "test_luck"],
            "items": {"minecraft:test_pickaxe": {}, "minecraft:test_book": {}},
            "item_tags": {"minecraft:primary": {"values": ["minecraft:test_pickaxe"]},
                          "minecraft:enchanted": {"values": ["#minecraft:primary", "minecraft:test_book"]}},
            "enchantment_tags": {"minecraft:opposed": {"values": ["minecraft:test_luck"]}},
            "enchantments": {
                "minecraft:notch": {
                    "anvil_cost": 2, "description": {"translate": "discard.this.prose"},
                    "max_level": 3, "weight": 4,
                    "max_cost": {"base": 50, "per_level_above_first": 0},
                    "min_cost": {"base": 12, "per_level_above_first": 20},
                    "slots": ["mainhand", "offhand"], "supported_items": "#minecraft:enchanted",
                    "primary_items": "#minecraft:primary", "exclusive_set": "#minecraft:opposed",
                    "effects": {"minecraft:damage": [{"do_not_export_payload": True}]},
                },
                "minecraft:test_luck": {
                    "anvil_cost": 1, "description": {"translate": "test.synthetic"}, "max_level": 1, "weight": 1,
                    "min_cost": {"base": 0, "per_level_above_first": 0}, "max_cost": {"base": 2, "per_level_above_first": 0},
                    "slots": ["any"], "supported_items": "minecraft:test_book",
                },
            },
        }

    def test_explicit_ranges_and_distinct_selectors_never_rewrite_the_reference(self):
        out = enchantment_facts(self.fixture())
        r = out["enchantments"]["minecraft:notch"]
        self.assertEqual(r["min_cost"], {"base": 12, "per_level_above_first": 20})
        self.assertEqual(r["cost_intervals"][1], {"level": 2, "min": 32, "max": 50, "empty": False})
        self.assertEqual(r["cost_intervals"][2], {"level": 3, "min": 52, "max": 50, "empty": True})
        self.assertEqual(r["supported_items"], {"tag": "minecraft:enchanted"})
        self.assertEqual(r["primary_items"], {"tag": "minecraft:primary"})
        self.assertEqual(r["exclusive_set"], {"tag": "minecraft:opposed"})
        self.assertEqual(r["effect_types_only"], ["minecraft:damage"])
        self.assertNotIn("effects", r)
        self.assertIsNone(out["enchantments"]["minecraft:test_luck"]["primary_items"])
        self.assertEqual(out["coverage"]["inverted_explicit_ranges"], 1)
        self.assertEqual(out["coverage"]["effects_simulated"], 0)

    def test_dangling_selector_duplicate_slot_and_new_record_field_fail_explicitly(self):
        bad = self.fixture()
        bad["enchantments"]["minecraft:notch"]["exclusive_set"] = "#minecraft:does_not_exist"
        with self.assertRaises(CatalogError):
            enchantment_facts(bad)
        bad = self.fixture()
        bad["enchantments"]["minecraft:notch"]["slots"] = ["mainhand", "mainhand"]
        with self.assertRaises(CatalogError):
            enchantment_facts(bad)
        bad = self.fixture()
        bad["enchantments"]["minecraft:notch"]["private_instruction"] = True
        with self.assertRaises(Unsupported):
            enchantment_facts(bad)


if __name__ == "__main__":
    unittest.main()
