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

    def test_entity_vehicle_and_baby_are_a_conjunction(self):
        raw={'type':'minecraft:entity_properties','entity':'this','predicate':{
            'minecraft:flags':{'is_baby':True},
            'minecraft:vehicle':{'minecraft:entity_type':'#minecraft:test_rideable'}}}
        p=rules.condition(raw,{})
        self.assertEqual(p['op'],'all_of')
        self.assertEqual(p['terms'],[
            {'op':'known_baby','role':'this','required':True},
            {'op':'vehicle_type','role':'this','types':['#minecraft:test_rideable']}])
        raw['predicate']['minecraft:vehicle']['minecraft:unsupported']=42
        with self.assertRaisesRegex(rules.Unsupported,'unsupported fields'):
            rules.condition(raw,{})

    def test_raider_and_sheep_require_typed_data(self):
        raw={'type':'minecraft:entity_properties','entity':'this','predicate':{
            'minecraft:type_specific/raider':{'is_captain':True}}}
        self.assertEqual(rules.condition(raw,{}),{'op':'raid_captain','role':'this','required':True})
        raw['predicate']={'minecraft:type_specific/sheep':{'sheared':False},
                          'minecraft:components':{'minecraft:sheep/color':'red'}}
        self.assertEqual(rules.condition(raw,{}),{'op':'sheep_state','role':'this','sheared':False,'color':'red'})
        raw['predicate']['minecraft:components']['minecraft:sheep/color']='made_up'
        with self.assertRaisesRegex(rules.Unsupported,'color'):
            rules.condition(raw,{})

    def test_ominous_bottle_retains_its_typed_provider(self):
        raw={'type':'minecraft:set_ominous_bottle_amplifier','amplifier':{
            'type':'minecraft:uniform','min':0,'max':4}}
        out=rules.modifier(raw,{})
        self.assertEqual(out['op'],'set_ominous_bottle_amplifier')
        self.assertEqual(out['amplifier'],{'op':'uniform','min':{'op':'constant','value':0},
                         'max':{'op':'constant','value':4}})
        raw['unexpected']=True
        with self.assertRaisesRegex(rules.Unsupported,'unsupported fields'):
            rules.modifier(raw,{})

    def test_damage_predicate_preserves_tag_and_direct_source_distinction(self):
        raw={'type':'minecraft:damage_source_properties','predicate':{
            'tags':[{'id':'#minecraft:test_projectile','expected':True}],
            'direct_entity':{'minecraft:entity_type':'minecraft:test_projectile'},
            'source_entity':{'minecraft:entity_type':'minecraft:frog',
                'minecraft:components':{'minecraft:frog/variant':'minecraft:cold'}}}}
        out=rules.condition(raw,{})
        self.assertEqual(out['op'],'damage_source')
        self.assertEqual(out['tags'],{'minecraft:test_projectile':True})
        self.assertEqual(out['direct']['types'],['minecraft:test_projectile'])
        self.assertEqual(out['source']['frog_variant'],'minecraft:cold')
        self.assertNotIn('frog_variant',out['direct'])
        raw['predicate']['source_entity']['minecraft:components']['minecraft:frog/variant']='minecraft:alien'
        with self.assertRaisesRegex(rules.Unsupported,'frog'):
            rules.condition(raw,{})

    def test_cube_size_is_a_checked_inclusive_interval(self):
        raw={'type':'minecraft:entity_properties','entity':'this','predicate':{
            'minecraft:type_specific/cube_mob':{'size':{'min':2,'max':6}}}}
        self.assertEqual(rules.condition(raw,{}),{'op':'cube_size','role':'this','bounds':{'min':2,'max':6}})
        raw['predicate']['minecraft:type_specific/cube_mob']['size']={'min':2.5}
        with self.assertRaisesRegex(rules.Unsupported,'cube size'):
            rules.condition(raw,{})

    def test_shared_fish_is_proven_static_not_a_blanket_context_bridge(self):
        key='minecraft:gameplay/fishing/fish'
        child=rules.loot({'type':'minecraft:fishing','pools':[{'rolls':1,'entries':[{
            'type':'minecraft:item','name':'minecraft:cod','weight':3}]}]}, {})
        self.assertTrue(rules.shared_static_fish('entity',key,child))
        self.assertFalse(rules.shared_static_fish('block',key,child))
        self.assertFalse(rules.shared_static_fish('entity','minecraft:gameplay/fishing/other',child))
        child['pools'][0]['entries'][0]['conditions']=[{'op':'open_water','required':True}]
        self.assertFalse(rules.shared_static_fish('entity',key,child))

    def test_copy_block_name_only_preserves_the_exact_supported_source_and_include(self):
        raw={'type':'minecraft:copy_components','source':'block_entity','include':['minecraft:custom_name']}
        self.assertEqual(rules.modifier(raw,{}),{'op':'copy_block_name','conditions':[]})
        for include in (None, [], ['minecraft:custom_name','minecraft:container'], ['minecraft:profile']):
            broken=raw.copy()
            if include is None: del broken['include']
            else: broken['include']=include
            with self.assertRaises((rules.Unsupported, KeyError)):
                rules.modifier(broken,{})
        with self.assertRaises(rules.Unsupported):
            rules.modifier(dict(raw,source='killer_entity'),{})

    def test_statue_pose_copy_is_not_an_unrestricted_block_state_copy(self):
        raw={'type':'minecraft:copy_state','block':'minecraft:waxed_weathered_copper_golem_statue',
             'properties':['copper_golem_pose']}
        self.assertEqual(rules.modifier(raw,{}),{'op':'copy_statue_pose','conditions':[],
            'block':'minecraft:waxed_weathered_copper_golem_statue'})
        for change in ({'properties':['facing']},{'block':'minecraft:stone'}):
            with self.assertRaises(rules.Unsupported):
                rules.modifier(dict(raw,**change),{})

    def test_only_audited_nearby_plant_condition_inherits_no_default_neighbor(self):
        raw={'type':'minecraft:location_check','offsetY':1,'predicate':{'block':{
            'blocks':'minecraft:tall_grass','state':{'half':'upper'}}}}
        self.assertEqual(rules.condition(raw,{}),{'op':'vertical_plant_half','offset':1,
            'block':'minecraft:tall_grass','half':'upper'})
        with self.assertRaises(rules.Unsupported):
            rules.condition(dict(raw,offsetY=2),{})
        self.assertEqual(rules.condition({'type':'minecraft:entity_properties','entity':'this','predicate':{}},{}),
                         {'op':'observed_actor_exists','role':'this'})

    def test_pot_shards_and_intact_decorations_are_distinct_operations(self):
        self.assertEqual(rules.entry({'type':'minecraft:dynamic','name':'minecraft:sherds'},{}),
            {'kind':'sherds','conditions':[],'functions':[],'weight':1,'quality':0})
        self.assertEqual(rules.modifier({'type':'minecraft:copy_components','source':'block_entity',
            'include':['minecraft:pot_decorations']},{}),{'op':'copy_pot_decorations','conditions':[]})
        with self.assertRaises(rules.Unsupported):
            rules.entry({'type':'minecraft:dynamic','name':'minecraft:unknown'}, {})

    def test_banner_component_copy_requires_exact_five_audited_keys(self):
        keys=['minecraft:custom_name','minecraft:item_name','minecraft:tooltip_display',
              'minecraft:banner_patterns','minecraft:rarity']
        raw={'type':'minecraft:copy_components','source':'block_entity','include':keys}
        self.assertEqual(rules.modifier(raw,{}),{'op':'copy_banner','conditions':[]})
        for include in (keys+['minecraft:lock'],keys+keys[0:1],keys[1:]):
            with self.assertRaises(rules.Unsupported):
                rules.modifier(dict(raw,include=include),{})

    def test_shulker_copy_checks_exactly_name_container_lock_and_loot(self):
        keys=['minecraft:custom_name','minecraft:container','minecraft:lock','minecraft:container_loot']
        raw={'type':'minecraft:copy_components','source':'block_entity','include':keys}
        self.assertEqual(rules.modifier(raw,{}),{'op':'copy_shulker','conditions':[]})
        for include in (keys+['minecraft:profile'],keys+keys[0:1],keys[1:]):
            with self.assertRaises(rules.Unsupported):
                rules.modifier(dict(raw,include=include),{})

    def test_last_block_metadata_groups_do_not_admit_other_profile_or_hive_fields(self):
        base={'type':'minecraft:copy_components','source':'block_entity'}
        self.assertEqual(rules.modifier(dict(base,include=['minecraft:bees']),{}),
                         {'op':'copy_hive','conditions':[]})
        head=['minecraft:profile','minecraft:note_block_sound','minecraft:custom_name']
        self.assertEqual(rules.modifier(dict(base,include=head),{}),{'op':'copy_head','conditions':[]})
        for include in (head+['minecraft:lock'],['minecraft:bees','minecraft:custom_name'],['minecraft:profile']):
            with self.assertRaises(rules.Unsupported):
                rules.modifier(dict(base,include=include),{})

    def test_copy_honey_level_is_a_narrow_known_state_copy(self):
        raw={'type':'minecraft:copy_state','block':'minecraft:beehive','properties':['honey_level']}
        self.assertEqual(rules.modifier(raw,{}),{'op':'copy_honey_level','conditions':[],'block':'minecraft:beehive'})
        with self.assertRaises(rules.Unsupported):
            rules.modifier(dict(raw,properties=['facing','honey_level']),{})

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
