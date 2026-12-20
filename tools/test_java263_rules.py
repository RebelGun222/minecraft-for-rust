import unittest
import java263_rules as rules


class RuleImportTest(unittest.TestCase):
    def test_shaped_recipe_positions_stations_and_alternatives(self):
        raw = {'type':'minecraft:crafting_shaped','pattern':['X ', ' S'],
               'key':{'X':'#minecraft:stone_tool_materials','S':['minecraft:stick','minecraft:bamboo']},
               'result':{'id':'minecraft:stone_pickaxe'}}
        r = rules.recipe(raw)
        self.assertEqual((r['kind'],r['station'],r['mirror']),('shaped','hand_or_workbench',True))
        self.assertEqual(r['shape'],[[['#minecraft:stone_tool_materials'],None],
                                     [None,['minecraft:stick','minecraft:bamboo']]])
        self.assertEqual(r['result'],{'item':'minecraft:stone_pickaxe','count':1})

    def test_unknown_output_components_cannot_disappear(self):
        with self.assertRaisesRegex(rules.Unsupported,'components'):
            rules.recipe({'type':'minecraft:crafting_shapeless','ingredients':['minecraft:coal'],
                'result':{'id':'minecraft:stone_pickaxe','components':{'minecraft:damage':4}}})

    def test_cooking_preserves_time_experience_and_station(self):
        r=rules.recipe({'type':'minecraft:blasting','ingredient':'minecraft:raw_iron',
            'result':{'id':'minecraft:iron_ingot'},'cookingtime':100,'experience':0.7})
        self.assertEqual((r['station'],r['ticks'],r['experience']),('blasting',100,0.7))

    def test_loot_pools_weights_conditions_and_functions(self):
        a={'type':'minecraft:fishing','pools':[{'rolls':1,'entries':[{'type':'minecraft:loot_table',
            'weight':85,'quality':-1,'value':'minecraft:gameplay/fishing/fish',
            'condition':{'type':'minecraft:entity_properties','entity':'this','predicate':{
            'minecraft:type_specific/fishing_hook':{'in_open_water':True}}}}]}]}
        p=rules.loot(a,{})['pools'][0]; e=p['entries'][0]
        self.assertEqual((e['kind'],e['weight'],e['quality']),('table',85,-1))
        self.assertEqual(e['conditions'],[{'op':'open_water','required':True}])

    def test_reference_cycle_unknown_and_unsupported_are_not_silently_removed(self):
        self.assertEqual(rules.expand_tags({'minecraft:tools':['minecraft:stick']}, {'minecraft:stick'}),
                         {'minecraft:tools':['minecraft:stick']})
        for tags in [{'minecraft:x':['#minecraft:x']},{'minecraft:x':['#minecraft:missing']}]:
            with self.assertRaisesRegex(rules.Unsupported,'tag'):
                rules.expand_tags(tags,{'minecraft:stick'})
        with self.assertRaisesRegex(rules.Unsupported,'enchant_with_levels'):
            rules.loot({'type':'minecraft:fishing','pools':[{'rolls':1,'entries':[{'type':'minecraft:item',
                'name':'minecraft:fishing_rod','modifier':{'type':'minecraft:enchant_with_levels','levels':30}}]}]}, {})


if __name__=='__main__':
    unittest.main()
