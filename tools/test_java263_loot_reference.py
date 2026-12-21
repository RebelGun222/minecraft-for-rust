import unittest
import java263_rules as rules
from java263_loot_reference import deferred_modifier, materialize_group


class LootReferenceTest(unittest.TestCase):
    def test_hook_is_explicit_and_never_accepted_by_the_strict_default(self):
        x={'type':'minecraft:enchant_with_levels','levels':{'type':'minecraft:uniform','min':20,'max':30},
           'options':'#minecraft:test_choices','condition':{'type':'minecraft:killed_by_player'}}
        with self.assertRaises(rules.Unsupported):
            rules.modifier(x,{})
        out=rules.modifier(x,{},deferred_modifier)
        self.assertEqual(out['op'],'requires_system')
        self.assertEqual(out['system'],'enchantment_selection')
        self.assertEqual(out['operation'],'enchant_with_levels')
        self.assertEqual(out['parameters']['options'],['#minecraft:test_choices'])
        self.assertEqual(out['parameters']['levels']['max']['value'],30)
        self.assertEqual(out['conditions'],[{'op':'killed_by_player'}])

    def test_reference_preserves_only_known_fields_and_never_invents_defaults(self):
        raw={'type':'minecraft:exploration_map','destination':'#minecraft:test_map'}
        p=deferred_modifier(raw,{})['parameters']
        self.assertEqual(p,{'destination':['#minecraft:test_map']})
        rich={'type':'minecraft:set_name','target':'item_name','name':{'translate':'filled_map.test','clickEvent':{}}}
        with self.assertRaises(rules.Unsupported):
            deferred_modifier(rich,{})
        stew={'type':'minecraft:set_stew_effect','effects':[{'type':'minecraft:night_vision','duration':5},
                        {'type':'minecraft:blindness','duration':{'type':'minecraft:uniform','min':4,'max':8}}]}
        p=deferred_modifier(stew,{})['parameters']
        self.assertEqual([x['effect'] for x in p['effects']],['minecraft:night_vision','minecraft:blindness'])
        self.assertEqual(p['effects'][0]['duration_argument']['value'],5)

    def test_map_filter_instrument_selector_and_literal_enchantments_stay_deferred(self):
        x={'type':'minecraft:filtered','item_filter':{'predicates':{'minecraft:map_id':{}}},
           'on_fail':{'type':'minecraft:discard'}}
        p=deferred_modifier(x,{})
        self.assertEqual(p['parameters'],{'predicate':'has_map_id','on_false':'discard'})
        self.assertEqual(p['system'],'item_metadata_predicate')
        x['on_fail']['arbitrary']=True
        with self.assertRaises(rules.Unsupported):
            deferred_modifier(x,{})
        instrument=deferred_modifier({'type':'minecraft:set_instrument','options':'#minecraft:test_horns'}, {})
        self.assertEqual(instrument['parameters'],{'options':['#minecraft:test_horns']})
        enchant=deferred_modifier({'type':'minecraft:set_enchantments','enchantments':{'minecraft:test':2}}, {})
        self.assertEqual(enchant['parameters'],{'enchantments':{'minecraft:test':{'op':'constant','value':2}}})

    def test_nested_reference_reports_blocker_in_parent_without_execution(self):
        leaf={'type':'minecraft:fishing','pools':[{'rolls':1,'entries':[{'type':'minecraft:item',
            'name':'minecraft:fishing_rod','modifier':{'type':'minecraft:enchant_randomly','options':'minecraft:luck_of_the_sea'}}]}]}
        parent={'type':'minecraft:fishing','pools':[{'rolls':1,'entries':[{'type':'minecraft:loot_table',
            'value':'minecraft:gameplay/fishing/treasure'}]}]}
        a='minecraft:gameplay/fishing'; b='minecraft:gameplay/fishing/treasure'
        raw={a:rules.loot(parent,{},deferred_modifier), b:rules.loot(leaf,{},deferred_modifier)}
        out=materialize_group(raw,{},2)
        self.assertEqual(out['parsed'],2)
        self.assertEqual(out['runtime_definitions'],0)
        self.assertEqual(out['reference_only'],2)
        self.assertEqual(out['tables'][a]['requires'],['enchantment_selection'])
        self.assertEqual(out['tables'][b]['requires'],['enchantment_selection'])

if __name__=='__main__':
    unittest.main()
