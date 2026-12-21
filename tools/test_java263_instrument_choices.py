import copy
import unittest

from java263_catalog import CatalogError
from java263_instrument_choices import (
    CONTEXT, HORN, OUTPOST, REGULAR, SCREAMING, ALL, audit, expand, fragment,
)


def sample():
    regular = [f"minecraft:normal{i}_goat_horn" for i in range(4)]
    screaming = [f"minecraft:rare{i}_goat_horn" for i in range(4)]
    membership = {REGULAR: regular[::-1], SCREAMING:screaming,
                  ALL:["#"+REGULAR,"#"+SCREAMING]}
    f={"op":"requires_system","system":"instrument_selection","operation":"set_instrument",
       "conditions":[],"parameters":{"options":["#"+REGULAR]}}
    e={"kind":"item","item":HORN,"weight":1,"quality":0,"functions":[],"conditions":[]}
    rolls={"op":"uniform","min":{"op":"constant","value":0},"max":{"op":"constant","value":1}}
    pool={"rolls":rolls,"bonus_rolls":{"op":"constant","value":0},"conditions":[],"functions":[f],"entries":[e]}
    t={"context":"container","functions":[],"pools":[pool],"random_sequence":None}
    src={"schema":"atomic_loot_reference_v1","runtime_loadable":False,"version":CONTEXT,
         "domains":{"containers":{"tables":{OUTPOST:{"table":t}}}}}
    return src, membership, set(regular+screaming)


class ChoiceAuditTest(unittest.TestCase):
    def test_keeps_regular_order_and_does_not_invent_full_table_or_seed_contract(self):
        src,tags,ids=sample()
        actual=audit(src,tags,ids)
        self.assertEqual(actual["options"],tags[REGULAR])
        self.assertFalse(actual["runtime_loadable"])
        self.assertEqual((actual["regular_choices"],actual["screaming_choices"]),(4,4))
        self.assertEqual(actual["pool_rolls"]["max"]["value"],1)
        self.assertIsNone(actual["java_rng_sequence"])

    def test_wrapper_keeps_source_rolls_but_no_real_outpost_or_sound(self):
        src,tags,ids=sample(); observed=audit(src,tags,ids)
        wrapper=fragment(ids,observed)
        self.assertNotIn(OUTPOST,wrapper["loot"])
        pool=wrapper["loot"]["minecraft:atomic_reference/ordinary_horn"]["pools"][0]
        self.assertEqual(pool["rolls"],observed["pool_rolls"])
        self.assertEqual(pool["functions"][0]["options"],tags[REGULAR])
        self.assertNotIn("sound",pool["functions"][0])

    def test_protects_order_rejects_repeated_members_missing_tags_and_cycles(self):
        known={"minecraft:note_a","minecraft:note_b"}
        self.assertEqual(expand("t",{"t":["#q","minecraft:note_b"],"q":["minecraft:note_a"]},known),
                         ["minecraft:note_a","minecraft:note_b"])
        for bad in [{"t":["#q"]},{"t":["#t"]},{"t":["minecraft:note_a","minecraft:note_a"]},
                    {"t":["minecraft:unknown"]}]:
            with self.assertRaises(CatalogError):
                expand("t",bad,known)

    def test_scope_and_conditions_cannot_silently_change(self):
        for mutation,error in [
            (lambda p:p["entries"][0].update(item="minecraft:book"),"host"),
            (lambda p:p["functions"][0]["parameters"].update(options=["#"+SCREAMING]),"options"),
            (lambda p:p["conditions"].append({"op":"open_water"}),"condition"),
            (lambda p:p.update(rolls={"op":"uniform","max":{"op":"constant","value":2}}),"roll"),
        ]:
            with self.subTest(error=error):
                src,tags,ids=sample()
                p=src["domains"]["containers"]["tables"][OUTPOST]["table"]["pools"][0]
                mutation(p)
                with self.assertRaisesRegex(CatalogError,error):audit(src,tags,ids)
        src,tags,ids=sample();overlap=copy.deepcopy(tags);overlap[SCREAMING][0]=overlap[REGULAR][0]
        with self.assertRaises(CatalogError): audit(src,overlap,ids)
