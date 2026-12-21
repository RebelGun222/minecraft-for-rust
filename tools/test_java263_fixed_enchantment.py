import copy
import unittest

from java263_catalog import CatalogError
from java263_fixed_enchantment import HOST, WIND, CONTEXT, SOURCE_TABLE, FIXTURE_TABLE, extract


def sample():
    mod={"op":"requires_system","system":"enchantment_application","operation":"set_enchantments",
         "parameters":{"enchantments":{WIND:{"op":"constant","value":1}}},"conditions":[]}
    entry={"kind":"item","item":HOST,"weight":3,"quality":0,"conditions":[],"functions":[mod]}
    pool={"conditions":[],"functions":[],"entries":[entry],"rolls":{"op":"constant","value":1}}
    reference={"schema":"atomic_loot_reference_v1","runtime_loadable":False,"version":CONTEXT,
              "domains":{"containers":{"tables":{SOURCE_TABLE:{"table":{"context":"container",
                      "functions":[],"pools":[pool]}}}}}}
    return reference,{WIND:{"max_level":3}},{HOST,"minecraft:enchanted_book"}


class FixedEnchantmentTest(unittest.TestCase):
    def test_exact_operation_without_claiming_real_weights_or_table(self):
        r=extract(*sample())
        self.assertEqual(list(r["loot"]),[FIXTURE_TABLE])
        self.assertNotIn(SOURCE_TABLE,r["loot"])
        pool=r["loot"][FIXTURE_TABLE]["pools"][0]
        self.assertEqual((pool["entries"][0]["weight"],pool["entries"][0]["quality"]),(1,0))
        action=pool["entries"][0]["functions"][0]
        self.assertEqual((action["op"],action["levels"],action["add"]),("set_fixed_enchantments",{WIND:1},False))

    def test_unknown_reference_and_new_conditions_fail_closed(self):
        for mutation,error in [
            (lambda e:e.update(item="minecraft:stick"),"host"),
            (lambda e:e["functions"][0]["parameters"].update(add=True),"literal"),
            (lambda e:e["functions"][0]["parameters"]["enchantments"][WIND].update(value=3),"literal"),
            (lambda e:e["functions"][0]["conditions"].append({"op":"random_chance"}),"condition"),
        ]:
            with self.subTest(error=error):
                r,d,i=sample()
                e=r["domains"]["containers"]["tables"][SOURCE_TABLE]["table"]["pools"][0]["entries"][0]
                mutation(e)
                with self.assertRaisesRegex(CatalogError,error): extract(r,d,i)
        r,d,i=sample()
        e=r["domains"]["containers"]["tables"][SOURCE_TABLE]["table"]["pools"][0]["entries"]
        e.append(copy.deepcopy(e[0]))
        with self.assertRaisesRegex(CatalogError,"one"):
            extract(r,d,i)
