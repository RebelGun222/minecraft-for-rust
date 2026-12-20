import copy
import pathlib
import tempfile
import unittest

import java263_catalog as cat


def fixture():
    air, log, stick = 'minecraft:air', 'minecraft:oak_log', 'minecraft:stick'
    base = dict(explosionResistance=0, friction=.6, hardness=0, lightBlock=0,
                requiresTool=False, shape='[]', collisionShape='[]',
                interactionShape='[]', occlusionShape='[]', visualShape='[]')
    minestom_blocks = {
        air: dict(base, id=0, defaultStateId=0, states={'[]': {'stateId': 0}}),
        log: dict(base, id=1, defaultStateId=2, hardness=2, explosionResistance=2,
                  correspondingItem=log, property_placeholder=None,
                  properties={'axis': ['x', 'y', 'z']},
                  states={'[axis=x]': {'stateId': 1}, '[axis=y]': {'stateId': 2},
                          '[axis=z]': {'stateId': 3}},
                  collisionShape='[AABB[0.0, 0.0, 0.0] -> [1.0, 1.0, 1.0]]'),
    }
    def pblock(name, number, lo, hi, default, states, **fields):
        return dict(name=name, id=number, minStateId=lo, maxStateId=hi, defaultState=default,
                    states=states, hardness=0, resistance=0, filterLight=0, emitLight=0,
                    diggable=True, transparent=False, **fields)
    prism_blocks = [pblock('air', 0, 0, 0, 0, []),
        dict(pblock('oak_log', 1, 1, 3, 2,
            [{'name': 'axis', 'type': 'enum', 'num_values': 3, 'values': ['x','y','z']}],
            harvestTools={'2':True}), hardness=2, resistance=2)]
    components={'minecraft:max_stack_size': 16, 'minecraft:max_damage': 61,
                'minecraft:tool': {'rules':[{'blocks':'#minecraft:logs', 'speed':2.0,
                                             'correct_for_drops':False}]}}
    s = dict(mc_version={'id':'26.3','type':'release','data_version':5023,'protocol_version':777},
        registry_version={'id':'26.3','type':'release','data_version':5023,'protocol_version':777},
        prism_version={'minecraftVersion':'26.3','releaseType':'release','version':777},
        minestom_version={'name':'26.3','protocol':777,'world':5023},
        block_keys=['air','oak_log'], item_keys=['air','oak_log','stick'], recipe_keys=['oak_planks'],
        fluid_keys=['water'], effect_keys=['speed'], enchantment_keys=['fortune'], tag_keys=['logs'],
        summary={'air':[{},{}],'oak_log':[{'axis':['x','y','z']},{'axis':'y'}]},
        prism_blocks=prism_blocks,
        prism_items=[{'name':'air','id':0,'stackSize':64},{'name':'oak_log','id':1,'stackSize':64},
                     {'name':'stick','id':2,'stackSize':16,'maxDurability':61}],
        blocks=minestom_blocks, items={air:{'id':0,'components':{'minecraft:max_stack_size':64}},
           log:{'id':1,'correspondingBlock':log,'components':{'minecraft:max_stack_size':64}},
           stick:{'id':2,'components':components}},
        tags={'minecraft:logs':{'values':[log]}}, loot={log:{}})
    overlay={'blocks':{log:{'atomic_id':'atomic:wood','faces':{'ends':'wood-end','sides':'bark'},
                           'variants':'axis=x/y/z'}}, 'items':{log:'atomic:wood'}}
    game = {'blocks':[{'id':'atomic:wood','fallback':False}], 'items':[{'id':'atomic:wood'}]}
    return s,overlay,game,{'wood-end','bark'}


class CatalogTest(unittest.TestCase):
    def build(self, mutate=lambda *_:None):
        args=fixture(); mutate(*args); return cat.build_catalog(*args)

    def test_explicit_state_keys_are_not_wire_numbers(self):
        d=self.build(); self.assertEqual(d['counts']['block_states'],4)
        oak=[s for s in d['block_states'] if s['block']=='minecraft:oak_log']
        self.assertEqual([(s['key'],s['wire_id'],s['default']) for s in oak],
                         [('minecraft:oak_log[axis=x]',1,False),('minecraft:oak_log[axis=y]',2,True),
                          ('minecraft:oak_log[axis=z]',3,False)])
        self.assertNotIn('atomic_id',d['block_states'][0])

    def test_wrong_version_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'version'):
            self.build(lambda s,*_:s['minestom_version'].update(name='26.4'))

    def test_duplicate_registry_and_repeated_json_key_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'duplicate'):
            self.build(lambda s,*_:s['block_keys'].append('air'))
        with self.assertRaisesRegex(cat.CatalogError,'duplicate'):
            cat.read_json(b'{"key":1,"key":2}')

    def test_bad_numeric_id_range_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'range'):
            self.build(lambda s,*_:s['blocks']['minecraft:oak_log']['states']['[axis=z]'].update(stateId=4))

    def test_duplicate_numeric_state_id_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'duplicate'):
            self.build(lambda s,*_:s['blocks']['minecraft:oak_log']['states']['[axis=z]'].update(stateId=2))

    def test_unknown_state_properties_rejected(self):
        def change(s,*_):
            t=s['blocks']['minecraft:oak_log']['states']; t['[axis=wrong]']=t.pop('[axis=z]')
        with self.assertRaisesRegex(cat.CatalogError,'property'):
            self.build(change)

    def test_no_invented_state_for_missing_registry_entry(self):
        d=self.build(lambda s,*_:s['summary'].pop('oak_log'))
        self.assertIn('minecraft:oak_log',[x['key'] for x in d['differences'] if x['field']=='block_keys'])
        self.assertEqual(d['counts']['block_states'],4)

    def test_broken_item_tag_and_art_links_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'item'):
            self.build(lambda s,*_:s['blocks']['minecraft:oak_log'].update(correspondingItem='minecraft:bogus'))
        with self.assertRaisesRegex(cat.CatalogError,'tag'):
            self.build(lambda s,*_:s['tags']['minecraft:logs']['values'].append('#minecraft:broken'))
        with self.assertRaisesRegex(cat.CatalogError,'texture'):
            self.build(lambda s,overlay,*_:overlay['blocks']['minecraft:oak_log']['faces'].update(ends='unknown'))

    def test_tag_cycle_rejected(self):
        with self.assertRaisesRegex(cat.CatalogError,'cycle'):
            self.build(lambda s,*_:s['tags']['minecraft:logs']['values'].append('#minecraft:logs'))

    def test_bad_shape_is_not_silently_discarded(self):
        with self.assertRaisesRegex(cat.CatalogError,'shape'):
            self.build(lambda s,*_:s['blocks']['minecraft:oak_log'].update(collisionShape='[some text]'))

    def test_agreement_and_disagreement_are_distinct_from_gameplay(self):
        d=self.build(lambda s,*_:s['prism_blocks'][1].update(hardness=99))
        log=d['block_parameters']['minecraft:oak_log']; self.assertIsNone(log['hardness']['value'])
        self.assertEqual(log['hardness']['status'],'diverges')
        self.assertIn({'key':'minecraft:oak_log','field':'hardness','minestom':2,'prismarine':99},d['differences'])
        self.assertEqual(log['blast_resistance']['status'],'agreed_reference_not_measured')
        self.assertEqual(log['break_duration']['status'],'no_reference')
        self.assertEqual(len(log['allowed_harvest_tool_hints']),1)

    def test_tools_shapes_and_indexes_stay_separate(self):
        d=self.build(); tool=d['tools']['minecraft:stick']; self.assertEqual(tool['rules'][0]['selector'],'#minecraft:logs')
        self.assertIsNone(tool['damage_per_block']); self.assertFalse(tool['rules'][0]['correct_for_drops'])
        self.assertEqual(d['state_geometry']['minecraft:oak_log[axis=y]']['collision'],[[0.,0.,0.,1.,1.,1.]])
        self.assertEqual(d['state_geometry']['minecraft:oak_log[axis=y]']['interaction'],[])
        self.assertEqual(d['loot']['minecraft:oak_log']['status'],'index_only')
        self.assertEqual(d['recipes']['minecraft:oak_planks']['status'],'index_only')

    def test_food_attack_and_fuel_are_optional_reference_components(self):
        def change(s,*_):
            c=s['items']['minecraft:stick']['components']
            c.update({'minecraft:food':{'nutrition':4,'saturation':2.4},
                      'minecraft:weapon':{'item_damage_per_attack':2},
                      'minecraft:cooking_fuel':{'burn_time':'minecraft:cooking/example','speed_multiplier':1}})
        d=self.build(change)
        row=d['item_parameters']['minecraft:stick']
        self.assertEqual(row['food']['value'],{'nutrition':4,'saturation':2.4})
        self.assertEqual(row['wear_per_attack']['value'],2)
        self.assertEqual(row['fuel']['cooking']['burn_time'],{'reference':'minecraft:cooking/example'})
        self.assertEqual(d['item_parameters']['minecraft:air']['food']['status'],'absent_component')
        self.assertEqual(row['component_behavior']['status'],'no_reference')

    def test_negative_component_values_rejected(self):
        def change(s,*_):
            s['items']['minecraft:stick']['components']['minecraft:weapon']={'item_damage_per_attack':-1}
        with self.assertRaisesRegex(cat.CatalogError,'attack'):
            self.build(change)

    def test_omitted_light_can_equal_base_or_zero_but_has_no_guessed_value(self):
        def change(s,*_):
            b=s['blocks']['minecraft:oak_log']; b['lightEmission']=7
            b['states']['[axis=z]']['lightEmission']=0
            s['prism_blocks'][1]['emitLight']=7
        d=self.build(change)
        z=d['state_geometry']; self.assertEqual(z['minecraft:oak_log[axis=y]']['lightEmission'],7)
        self.assertEqual(z['minecraft:oak_log[axis=z]']['lightEmission'],0)
        self.assertIsNone(z['minecraft:oak_log[axis=x]']['lightEmission'])
        self.assertEqual(d['counts']['ambiguous_state_emission'],1)

    def test_asset_queue_has_explicit_art_and_unbound_fallbacks(self):
        d=self.build(); art={(x['kind'],x['key']):x for x in d['art_queue']};
        self.assertEqual(art['block','minecraft:oak_log']['status'],'present');
        self.assertEqual(art['block','minecraft:air']['status'],'no_art_air');
        self.assertEqual(art['item','minecraft:stick']['fallback'],'placeholder:unassigned');
        self.assertEqual(art['item','minecraft:stick']['status'],'geometry_review');

    def test_two_outputs_are_byte_identical_and_existing_output_untouched(self):
        d=self.build()
        with tempfile.TemporaryDirectory() as root:
            a,b=(pathlib.Path(root)/p for p in 'ab'); cat.write_catalog(d,a); cat.write_catalog(copy.deepcopy(d),b)
            self.assertEqual({p.name:p.read_bytes() for p in a.iterdir()}, {p.name:p.read_bytes() for p in b.iterdir()})
            before=(a/'art-queue.tsv').read_bytes()
            with self.assertRaises(FileExistsError): cat.write_catalog(d,a)
            self.assertEqual((a/'art-queue.tsv').read_bytes(),before)


if __name__ == '__main__':
    unittest.main()
