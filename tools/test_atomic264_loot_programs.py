import copy, unittest
from atomic264_loot_programs import compile_table,Denied
KEY='minecraft:stone'
ITEMS={'minecraft:stone':64,'minecraft:cobblestone':64}
TABLE={'type':'minecraft:block','random_sequence':'minecraft:blocks/stone',
       'pools':[{'rolls':1,'entries':[{'type':'minecraft:item','name':'minecraft:cobblestone'}]}]}
class Programs(unittest.TestCase):
    def accept(self,t):return compile_table(t,KEY,{},ITEMS)
    def test_strict_direct_and_empty(self):
        self.assertEqual(self.accept(TABLE)['entry']['kind']['item'],'minecraft:cobblestone')
        self.assertIsNone(self.accept({k:v for k,v in TABLE.items() if k!='pools'}))
    def test_unknowns_rejected_before_projection(self):
        for change in (
            lambda x:x.update(unknown=True),
            lambda x:x['pools'][0].update(rolls=2),
            lambda x:x['pools'][0].update(rolls=True),
            lambda x:x['pools'][0].update(condition=None),
            lambda x:x['pools'][0]['entries'][0].update(weight=1),
            lambda x:x['pools'][0]['entries'][0].update(condition='minecraft:unknown'),
            lambda x:x['pools'][0]['entries'][0].update(name='minecraft:air'),
            lambda x:x['pools'][0]['entries'][0].update(modifier=[{'type':'minecraft:set_count','count':65}]),
            lambda x:x['pools'][0]['entries'][0].update(type='minecraft:loot_table'),
            lambda x:x['pools'][0]['entries'][0].update(modifier=[{'type':'minecraft:set_count','count':{'type':'minecraft:uniform','min':1,'max':2}}]),
        ):
            with self.subTest(change=change):
                t=copy.deepcopy(TABLE);change(t)
                with self.assertRaises(Denied):self.accept(t)
    def test_ore_bonus_exact_plain_family_only(self):
        bonus={'type':'minecraft:apply_bonus','enchantment':'minecraft:fortune','formula':'minecraft:ore_drops'}
        t=copy.deepcopy(TABLE);t['pools'][0]['entries'][0]['modifier']=[bonus]
        self.assertEqual(self.accept(t)['entry']['kind']['modifiers'],[{'op':'fortune_ore_drops_plain'}])
        # Do not silently skip RNG in zero-level uniform/binomial, use any
        # other enchantment, or accept unreviewed condition/parameter fields.
        for change in (
            {'formula':'minecraft:uniform_bonus_count','parameters':{'bonusMultiplier':1}},
            {'formula':'minecraft:binomial_with_bonus_count','parameters':{'extra':3,'probability':0.5}},
            {'enchantment':'minecraft:looting'},
            {'condition':{'type':'minecraft:survives_explosion'}},
            {'parameters':{}},
        ):
            with self.subTest(change=change):
                t=copy.deepcopy(TABLE);t['pools'][0]['entries'][0]['modifier']=[{**bonus,**change}]
                with self.assertRaises(Denied):self.accept(t)
    def test_alternative_unknown_child_is_rejected_even_if_unreachable(self):
        t=copy.deepcopy(TABLE)
        t['pools'][0]['entries']=[{'type':'minecraft:alternatives','children':[
            {'type':'minecraft:item','name':'minecraft:cobblestone'},
            {'type':'minecraft:dynamic','name':'minecraft:sherds'}]}]
        with self.assertRaises(Denied):self.accept(t)
