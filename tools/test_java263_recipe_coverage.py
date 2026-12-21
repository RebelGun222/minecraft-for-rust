import unittest

from java263_catalog import CatalogError
from java263_recipe_coverage import compare_recipe_coverage
from java263_rules import SOURCE


class CoverageTests(unittest.TestCase):
    def fixtures(self):
        names = {"minecraft:basic", "minecraft:brew", "minecraft:trim", "minecraft:unmodeled"}
        rules = {"schema": 1, "target": "26.3", "provenance": "local_reference", "recipes": {"minecraft:basic": {}}}
        base = {"totals": {"recipes": 4}, "rejected": {"recipe": {
            "minecraft:brew": "recipe serializer brewing",
            "minecraft:trim": "recipe serializer smithing_trim",
            "minecraft:unmodeled": "special serializer",
        }}, "recipes_with_remainders": 0}
        target = {"edition": "java", "version": "26.3", "protocol": 777, "data_version": 5023}
        extra = {g: {"schema_version": 1, "target": target.copy(), "provenance": {"source_commit": SOURCE}, "rules": r}
                 for g, r in (
                     ("brewing", {"minecraft:brew": {}}), ("transform", {"minecraft:trim": {}}), ("stew", {}),
                 )}
        return names, rules, base, extra

    def test_exact_disjoint_union_preserves_explicit_omissions(self):
        out = compare_recipe_coverage(*self.fixtures())
        self.assertEqual(out["unique_structured"], 3)
        self.assertEqual(out["known_registry"], 4)
        self.assertEqual(out["unmodeled"], {"minecraft:unmodeled": "special serializer"})
        self.assertEqual(out["runtime"], "not_measured_by_offline_union")

    def test_shifting_version_missing_key_or_double_count_is_rejected(self):
        for kind in ("version", "partition", "double"):
            names, rules, base, extra = self.fixtures()
            if kind == "version":
                extra["transform"]["target"]["version"] = "26.4"
            elif kind == "partition":
                base["rejected"]["recipe"].pop("minecraft:unmodeled")
            else:
                extra["stew"]["rules"]["minecraft:trim"] = {}
            with self.assertRaises(CatalogError):
                compare_recipe_coverage(names, rules, base, extra)


if __name__ == "__main__":
    unittest.main()
