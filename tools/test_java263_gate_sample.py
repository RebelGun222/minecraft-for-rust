"""A single original synthetic recipe/loot case, not an imported datapack."""
import copy
import unittest

from java263_catalog import CatalogError
from java263_gate_sample import audit, GATE, LOOT, PLANK, STICK


def synthetic():
    recipe={"kind":"shaped","station":"workbench","shape":[
        [[STICK],[PLANK],[STICK]],[[STICK],[PLANK],[STICK]]],
        "mirror":True,"result":{"item":GATE,"count":1}}
    c={"op":"constant","value":1}
    z={"op":"constant","value":0}
    leaf={"kind":"item","weight":1,"quality":0,"item":GATE,"conditions":[],"functions":[]}
    pool={"rolls":c,"bonus_rolls":z,"conditions":[{"op":"survives_explosion"}],
          "functions":[],"entries":[leaf]}
    table={"context":"block","functions":[],"random_sequence":"minecraft:blocks/oak_fence_gate","pools":[pool]}
    src={"target":"26.3","schema":1,"items":[GATE,PLANK,STICK],"recipes":{GATE:recipe},"loot":{LOOT:table}}
    comp={PLANK:{"minecraft:max_stack_size":64},STICK:{"minecraft:max_stack_size":64}}
    return src,comp


class GateSampleTest(unittest.TestCase):
    def test_scoped_profile_uses_actual_positions_direct_drop_and_no_remainder(self):
        src,c=synthetic()
        data=audit(src,c)
        self.assertEqual({'item':GATE,'count':1},data['recipes'][GATE]['result'])
        self.assertEqual(src['recipes'][GATE]['shape'],data['recipes'][GATE]['shape'])
        self.assertEqual({},data['recipes'][GATE]['remainders'])
        self.assertEqual([{"op":"survives_explosion"}],data['loot'][LOOT]['pools'][0]['conditions'])
        self.assertIsNone(data['loot'][LOOT]['random_sequence'])
        self.assertNotIn('remainders',src['recipes'][GATE])

    def test_unknown_shape_output_or_component_fails_without_fallback(self):
        src,c=synthetic()
        for patch in [{'shape':[[[STICK],[STICK],[PLANK]],[[PLANK],[STICK],[STICK]]]},
                      {'result':{'item':GATE,'count':2}},
                      {'mirror':False}, {'station':'hand_or_workbench'},
                      {'remainders':{STICK:{'item':GATE,'count':1}}}]:
            bad=copy.deepcopy(src)
            bad['recipes'][GATE].update(patch)
            with self.assertRaises(CatalogError):
                audit(bad,c)
        c[STICK]['minecraft:use_remainder']={'id':PLANK}
        with self.assertRaises(CatalogError):
            audit(src,c)
        del c[STICK]
        with self.assertRaises(CatalogError):
            audit(src,c)

    def test_unknown_loot_conditions_or_wrong_reference_fail_closed(self):
        src,c=synthetic()
        for patch in [{'conditions':[]},{'functions':[{'op':'set_count'}]},
                      {'bonus_rolls':{'op':'constant','value':1}}]:
            bad=copy.deepcopy(src)
            bad['loot'][LOOT]['pools'][0].update(patch)
            with self.assertRaises(CatalogError):
                audit(bad,c)
        del src['loot'][LOOT]
        with self.assertRaises(CatalogError):
            audit(src,c)
