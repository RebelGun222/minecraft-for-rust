import unittest

from java263_catalog import CatalogError
from java263_cooking_facts import Resolver, resolve_fuels


def fixtures():
    div = {"type": "minecraft:div", "left": 171, "right": "minecraft:cooking/divisor"}
    st = {"type": "minecraft:match_block", "blocks": ["minecraft:blast_furnace", "minecraft:smoker"]}
    providers = {
        "int": {
            "minecraft:cooking/test_fuel": div,
            "minecraft:cooking/divisor": {"type": "minecraft:conditional", "condition": "minecraft:block/fast_cooking",
                                            "on_true": 2, "on_false": 1},
            "minecraft:brewing/default_uses": 7,
        },
        "float": {
            "minecraft:cooking/default_speed": {"type": "minecraft:conditional", "condition": "minecraft:block/fast_cooking",
                                                  "on_true": 2.0, "on_false": 1.0},
            "minecraft:brewing/base_speed": 1.0,
        },
    }
    return providers, {"minecraft:block/fast_cooking": st}


class CookingFactsTests(unittest.TestCase):
    def test_numeric_domains_distinct_and_exact_station_predicate(self):
        providers, predicates = fixtures()
        r = Resolver(providers, predicates)
        for block, ticks, speed in (("minecraft:furnace", 171, 1),
                                     ("minecraft:blast_furnace", 85, 2), ("minecraft:smoker", 85, 2)):
            self.assertEqual(r.get("int", "minecraft:cooking/test_fuel", block), ticks)
            self.assertEqual(r.get("float", "minecraft:cooking/default_speed", block), speed)
        with self.assertRaises(CatalogError):
            r.get("int", "minecraft:cooking/default_speed", "minecraft:furnace")
        with self.assertRaises(CatalogError):
            r.get("int", "minecraft:cooking/test_fuel", "minecraft:modded_furnace")
        with self.assertRaises(CatalogError):
            r.get("int", "minecraft:cooking/test_fuel", None)

    def test_integer_division_uses_truncation_not_floor(self):
        r = Resolver(*fixtures())
        self.assertEqual(r.get("int", {"type": "minecraft:div", "left": -19, "right": 6}, "minecraft:furnace"), -3)
        with self.assertRaises(CatalogError):
            r.get("int", {"type": "minecraft:div", "left": -(2**31), "right": -1}, "minecraft:furnace")

    def test_cycle_unknown_predicate_and_zero_divisor_fail_explicitly(self):
        providers, predicates = fixtures()
        providers["int"]["minecraft:cooking/cycle"] = "minecraft:cooking/cycle"
        r = Resolver(providers, predicates)
        for provider in ("minecraft:cooking/cycle",
                         {"type": "minecraft:div", "left": 2, "right": 0},
                         {"type": "minecraft:conditional", "condition": "minecraft:invented", "on_true": 1, "on_false": 2},
                         {"type": "minecraft:random_simulation_not_in_scope"}):
            with self.assertRaises(CatalogError):
                r.get("int", provider, "minecraft:furnace")
        with self.assertRaises(CatalogError):
            r.get("float", True, "minecraft:furnace")

    def test_fuels_keep_cooking_and_brewing_and_unverified_remainders_separate(self):
        r = Resolver(*fixtures())
        records = {
            "minecraft:test_coke": {"components": {
                "minecraft:cooking_fuel": {"burn_time": "minecraft:cooking/test_fuel", "speed_multiplier": "minecraft:cooking/default_speed"}
            }},
            "minecraft:test_powder": {"components": {
                "minecraft:brewing_fuel": {"uses": "minecraft:brewing/default_uses", "speed_multiplier": "minecraft:brewing/base_speed"}
            }},
            "minecraft:not_a_fuel": {"components": {"minecraft:use_remainder": {"id": "minecraft:bucket"}}},
        }
        out = resolve_fuels(records, r)
        a = out["cooking"]["minecraft:test_coke"]
        self.assertEqual(a["stations"]["smelting"], {"burn_ticks": 171, "speed_multiplier": 1.0})
        self.assertEqual(a["stations"]["smoking"], {"burn_ticks": 85, "speed_multiplier": 2.0})
        self.assertEqual(a["fuel_remainder"], {"status": "no_reference"})
        self.assertEqual(out["brewing"]["minecraft:test_powder"]["uses"], 7)
        self.assertNotIn("minecraft:not_a_fuel", out["cooking"])
        self.assertEqual(out["coverage"], {"cooking_fuels": 1, "cooking_station_pairs": 3, "brewing_fuels": 1,
                                           "fuel_remainders_verified": 0, "gameplay_measurements": 0})


if __name__ == "__main__":
    unittest.main()
