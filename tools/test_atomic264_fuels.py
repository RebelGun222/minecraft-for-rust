import json
from pathlib import Path
import unittest
from atomic264_fuels import evaluate, build, encode, CONDITION, PREFIX

ROOT=Path(__file__).resolve().parents[1]
ASSET=ROOT/'atomic-client/assets/fuels-26.4.json'

class FuelTests(unittest.TestCase):
    def test_numeric_context(self):
        def provider(kind,key):
            self.assertEqual(kind,'int')
            return {'norm':1,'fast':2}[key]
        expr={'type':'minecraft:div','left':4001,'right':{
            'type':'minecraft:conditional','condition':CONDITION,
            'on_true':PREFIX+'fast','on_false':PREFIX+'norm'}}
        self.assertEqual(evaluate(expr,'int',False,provider),4001)
        self.assertEqual(evaluate(expr,'int',True,provider),2000)
        expr['right']['condition']='minecraft:block/other'
        with self.assertRaises(ValueError): evaluate(expr,'int',False,provider)
    def test_asset_context_and_odd_values(self):
        fuels=json.loads(ASSET.read_bytes())['fuels']
        self.assertEqual(len(fuels),347)
        self.assertEqual(fuels['minecraft:coal'],[1600,800,1,2])
        self.assertEqual(fuels['minecraft:dried_kelp_block'],[4001,2000,1,2])
        self.assertEqual(fuels['minecraft:white_carpet'],[67,33,1,2])
        self.assertEqual(fuels['minecraft:lava_bucket'],[20000,10000,1,2])
        self.assertNotIn('minecraft:crimson_planks',fuels)
        self.assertNotIn('minecraft:bucket',fuels)
    @unittest.skipUnless((ROOT.parent/'atomic-minestom-data.jar').exists() and
                         (ROOT.parent/'atomic62-recipe-reference').exists(),'pinned sources not present')
    def test_reproducibility(self):
        self.assertEqual(ASSET.read_bytes(),encode(build(ROOT.parent/'atomic-minestom-data.jar',
                                                        ROOT.parent/'atomic62-recipe-reference')))

if __name__=='__main__': unittest.main()
