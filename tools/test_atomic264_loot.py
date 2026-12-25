import json
from pathlib import Path
import unittest
from atomic264_loot import build, encode, execution, first_difference, summarize, runtime_modes

ROOT=Path(__file__).resolve().parents[1]
ASSET=ROOT/'atomic-client/assets/loot-index-26.4.json'

class LootTests(unittest.TestCase):
    def test_hot_path_projection_is_identical_for_all_block_keys(self):
        facts=json.loads(ASSET.read_bytes())
        registry=json.loads((ASSET.parent/'registry-26.4.json').read_bytes())
        data=(ASSET.parent/'loot-modes-26.4.txt').read_bytes()
        self.assertEqual(len(data),1312)
        self.assertEqual(data,runtime_modes(facts,registry))
        for i,row in enumerate(registry['blocks']):
            table=facts['tables'].get('minecraft:blocks/'+row[0].removeprefix('minecraft:'))
            self.assertEqual(data[i:i+1],b'-' if table is None else {
                'self_one':b'S','slab_state':b'L',None:b'?'}[table['mode']])
    def test_exact_coverage(self):
        facts=json.loads(ASSET.read_bytes())
        self.assertEqual(len(facts['tables']),1420)
        for group,n in [('blocks',1226),('entities',110),('chests',58),('gameplay',26)]:
            v=facts['groups'][group]
            self.assertEqual([v[k] for k in ('mcmeta','minestom','common','exact')],[n]*4)
            self.assertEqual(v['missing_minestom'],[])
            self.assertEqual(v['additional_minestom'],[])
            self.assertIsNone(v['first_divergence'])
        self.assertEqual(facts['groups']['blocks']['admitted'],{'self_one':723,'slab_state':106})
        self.assertEqual(sum(facts['uncompared_mcmeta_groups'].values()),53)
        self.assertEqual(facts['tables']['minecraft:gameplay/fishing']['table_references'],{
            'minecraft:gameplay/fishing/fish':1,'minecraft:gameplay/fishing/junk':1,'minecraft:gameplay/fishing/treasure':1})
        self.assertIn('minecraft:dynamic',facts['tables']['minecraft:blocks/decorated_pot']['entry_types'])

    def test_reject_extra_conditions_and_precise_difference(self):
        block='minecraft:dirt'
        table={'type':'minecraft:block','random_sequence':'minecraft:blocks/dirt',
               'pools':[{'rolls':1,'entries':[{'type':'minecraft:item','name':block}]}]}
        self.assertEqual(execution(block,table,{block:{}},{block:{}}),('self_one',None))
        table['pools'][0]['entries'][0]['condition']={'type':'minecraft:future_condition'}
        self.assertIsNone(execution(block,table,{block:{}},{block:{}})[0])
        self.assertEqual(summarize(table)['conditions'],{'minecraft:future_condition':1})
        self.assertEqual(first_difference({'pools':[{'rolls':1}]},{'pools':[{'rolls':2}]}),
                         {'path':'$.pools[0].rolls','left':1,'right':2})
        self.assertIsNotNone(first_difference({'n':1},{'n':1.0}))

    @unittest.skipUnless((ROOT.parent/'atomic-minestom-data.jar').exists() and
                         (ROOT.parent/'atomic62-recipe-reference').exists(),'pinned sources not present')
    def test_reproducibility(self):
        self.assertEqual(ASSET.read_bytes(),encode(build(ROOT.parent/'atomic-minestom-data.jar',
                                                        ROOT.parent/'atomic62-recipe-reference')))

if __name__=='__main__': unittest.main()
