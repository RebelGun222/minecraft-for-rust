import unittest

from java263_catalog import CatalogError
from java263_item_facts import (
    Unsupported,
    normalize_consumable,
    normalize_equippable,
    normalize_modifiers,
    normalize_remainder,
)


class ItemFactTests(unittest.TestCase):
    context = {
        "items": {"minecraft:apple", "minecraft:bowl", "minecraft:iron_helmet"},
        "effects": {"minecraft:regeneration", "minecraft:blindness"},
        "effect_tags": {"minecraft:removable"},
        "sounds": {"minecraft:item.bottle.fill"},
        "entities": {"minecraft:player"},
        "entity_tags": {"minecraft:wearers"},
        "attributes": {"minecraft:armor"},
    }

    def test_consumption_preserves_record_order_and_omissions(self):
        value = normalize_consumable({
            "consume_seconds": 0.0, "has_consume_particles": False,
            "on_consume_effects": [
                {"type": "minecraft:apply_effects", "probability": 0.25, "effects": [
                    {"id": "minecraft:regeneration", "duration": 120, "show_icon": False},
                    {"id": "minecraft:blindness", "amplifier": 0},
                ]},
                {"type": "minecraft:remove_effects", "effects": "#minecraft:removable"},
                {"type": "minecraft:clear_all_effects"},
            ],
        }, self.context)
        self.assertEqual(value["seconds"], 0.0)
        self.assertFalse(value["particles"])
        self.assertIsNone(value["animation"])
        a, b, c = value["effects"]
        self.assertEqual(a["probability"], 0.25)
        self.assertEqual([x["effect"] for x in a["values"]], ["minecraft:regeneration", "minecraft:blindness"])
        self.assertIsNone(a["values"][0]["amplifier"])
        self.assertFalse(a["values"][0]["icon"])
        self.assertEqual(a["values"][1]["amplifier"], 0)
        self.assertIsNone(a["values"][1]["duration_ticks"])
        self.assertEqual(b["selector"], {"tag": "minecraft:removable"})
        self.assertEqual(c, {"kind": "clear_all_effects"})

    def test_unknown_shape_is_reported_as_unsupported_and_out_of_bound_is_invalid(self):
        with self.assertRaises(Unsupported):
            normalize_consumable({"on_consume_effects": [{"type": "minecraft:unknown_new_effect"}]}, self.context)
        with self.assertRaises(Unsupported):
            normalize_consumable({"on_consume_effects": [
                {"type": "another_namespace:clear_all_effects"},
            ]}, self.context)
        with self.assertRaises(Unsupported):
            normalize_consumable({"new_property": 1}, self.context)
        with self.assertRaises(CatalogError):
            normalize_consumable({"on_consume_effects": [
                {"type": "minecraft:apply_effects", "probability": 1.01, "effects": []}
            ]}, self.context)
        with self.assertRaises(CatalogError):
            normalize_consumable({"on_consume_effects": [
                {"type": "minecraft:apply_effects", "effects": [{"id": "minecraft:dangling"}]}
            ]}, self.context)

    def test_equipment_and_factual_remainder_do_not_invent_defaults(self):
        slot = normalize_equippable({
            "slot": "head", "swappable": False, "allowed_entities": "#minecraft:wearers",
        }, self.context)
        self.assertEqual(slot["slot"], "head")
        self.assertEqual(slot["wearers"], {"tag": "minecraft:wearers"})
        self.assertFalse(slot["swappable"])
        self.assertIsNone(slot["damage_on_hurt"])
        self.assertEqual(normalize_remainder({"id": "minecraft:bowl"}, self.context),
                         {"context": "consumption", "item": "minecraft:bowl", "count": None})
        with self.assertRaises(CatalogError):
            normalize_remainder({"id": "minecraft:missing_item"}, self.context)

    def test_attribute_modifiers_keep_sign_operation_order_and_slot_without_display(self):
        result = normalize_modifiers([
            {"id": "minecraft:penalty", "type": "minecraft:armor", "amount": -2, "operation": "add_value", "slot": "head"},
            {"id": "minecraft:bonus", "type": "minecraft:armor", "amount": 0.5,
             "operation": "add_multiplied_total", "slot": "any", "display": {"type": "hide"}},
        ], self.context)
        self.assertEqual([x["amount"] for x in result], [-2, 0.5])
        self.assertEqual(result[1]["operation"], "add_multiplied_total")
        self.assertEqual(result[1]["slot"], "any")
        self.assertTrue(result[1]["has_uninterpreted_display"])
        with self.assertRaises(CatalogError):
            normalize_modifiers([{"id": "minecraft:bug", "type": "minecraft:unknown_attribute", "amount": 1,
                                  "operation": "add_value", "slot": "head"}], self.context)

class FactSetTests(unittest.TestCase):
    def source(self):
        return {
            "version": {"name": "26.3", "protocol": 777, "world": 5023},
            "item_keys": ["apple", "bowl"], "effect_keys": ["regeneration"],
            "items": {
                "minecraft:apple": {"components": {
                    "minecraft:consumable": {"consume_seconds": 1.0, "on_consume_effects": [
                        {"type": "minecraft:apply_effects", "effects": [{"id": "minecraft:regeneration"}]}
                    ]},
                    "minecraft:use_remainder": {"id": "minecraft:bowl"},
                    "minecraft:attribute_modifiers": [],
                }},
                "minecraft:bowl": {"components": {
                    "minecraft:consumable": {"uninterpreted_field": True},
                    "minecraft:attribute_modifiers": [],
                }},
            },
            "effects": {"minecraft:regeneration": {"id": 0, "instantaneous": False}},
            "attributes": {"minecraft:armor": {"id": 0, "minValue": 0, "defaultValue": 0, "maxValue": 30, "clientSync": True}},
            "entities": {"minecraft:player": {}}, "damage": {"minecraft:generic": {}},
            "sounds": {"minecraft:entity.player.burp": {}},
            "item_tags": {"minecraft:food": {"values": ["minecraft:apple"]}},
            "entity_tags": {"minecraft:bipeds": {"values": ["minecraft:player"]}},
            "damage_tags": {"minecraft:physical": {"values": ["minecraft:generic"]}},
        }

    def test_partial_normalization_keeps_counts_and_unsafe_assumptions_separate(self):
        from java263_item_facts import build_facts
        db = build_facts(self.source())
        self.assertEqual(db["target"]["version"], "26.3")
        self.assertEqual(db["coverage"]["items"], 2)
        self.assertEqual(db["coverage"]["components"]["consumable"],
                         {"seen": 2, "normalized": 1, "unsupported": 1})
        self.assertEqual(db["coverage"]["components"]["attribute_modifiers"],
                         {"seen": 2, "normalized": 2, "unsupported": 0})
        self.assertEqual(db["coverage"]["nonempty_modifiers"], 0)
        self.assertEqual(db["items"]["minecraft:apple"]["use_remainder"]["value"]["context"], "consumption")
        self.assertNotIn("value", db["items"]["minecraft:bowl"]["consumable"])
        self.assertFalse(db["effects"]["minecraft:regeneration"]["instantaneous"])
        self.assertEqual(db["coverage"]["gameplay_measurements"], 0)

    def test_wrong_version_and_unknown_tag_links_never_build(self):
        from java263_item_facts import build_facts
        wrong = self.source()
        wrong["version"]["world"] = 5024
        with self.assertRaises(CatalogError):
            build_facts(wrong)
        bad = self.source()
        bad["item_tags"]["minecraft:food"]["values"] = ["#minecraft:food"]
        with self.assertRaises(CatalogError):
            build_facts(bad)


if __name__ == "__main__":
    unittest.main()
