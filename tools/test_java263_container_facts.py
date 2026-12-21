import unittest

from java263_container_facts import normalise_containers


class ContainerFactsTests(unittest.TestCase):
    def fixtures(self):
        chest = "minecraft:chests/test"
        barrel = "minecraft:barrels/branch"
        block = "minecraft:blocks/oracle"
        item = "minecraft:test_block"
        tables = {chest: {"type": "minecraft:chest", "pools": [{"rolls": 2, "entries": [
                {"type": "minecraft:loot_table", "value": barrel, "weight": 4},
                {"type": "minecraft:empty", "weight": 1},
            ]}]},
            barrel: {"type": "minecraft:chest", "pools": [{"rolls": 1, "entries": [
                {"type": "minecraft:item", "name": item, "modifier": [{"type": "minecraft:set_count", "count": 2}]},
            ]}]},
            "minecraft:pots/bad": {"type": "minecraft:chest", "pools": [{"rolls": 1, "entries": [
                {"type": "minecraft:loot_table", "value": block},
            ]}]},
        }
        return tables, {item}, {}, {}

    def test_domain_and_weights_remain_separate_from_directory_and_missing_reference(self):
        pack, ledger = normalise_containers(*self.fixtures())
        self.assertEqual(ledger["by_directory"]["chests"]["definitions"], 1)
        self.assertEqual(ledger["by_directory"]["pots"]["admitted"], 0)
        self.assertIn("nested", ledger["unsupported"]["minecraft:pots/bad"])
        first = pack["loot"]["minecraft:chests/test"]
        self.assertEqual(first["context"], "container")
        self.assertEqual([x["weight"] for x in first["pools"][0]["entries"]], [4, 1])
        self.assertEqual(first["pools"][0]["entries"][0]["table"], "minecraft:barrels/branch")
        self.assertEqual(ledger["runtime_active"], 0)

    def test_cycles_and_cross_context_fail_by_table_without_false_empty_success(self):
        tables, items, tags, preds = self.fixtures()
        tables["minecraft:barrels/branch"]["pools"][0]["entries"] = [
            {"type": "minecraft:loot_table", "value": "minecraft:chests/test"}]
        tables["minecraft:chests/wrong"] = {"type": "minecraft:block", "pools": []}
        pack, ledger = normalise_containers(tables, items, tags, preds)
        self.assertFalse(pack["loot"])
        self.assertIn("cycle", ledger["unsupported"]["minecraft:chests/test"])
        self.assertIn("context", ledger["unsupported"]["minecraft:chests/wrong"])


if __name__ == "__main__":
    unittest.main()
