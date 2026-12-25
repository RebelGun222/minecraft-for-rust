from pathlib import Path
import collections
import json
import unittest
from atomic264_recipes import dump, ref_list
import tempfile
class Recipes(unittest.TestCase):
    def test_projected_and_deferred_rows_partition_every_key(self):
        base=Path(__file__).resolve().parents[1]/'atomic-client'/'assets'
        def load(p):
            d=json.loads(p.read_bytes())
            with tempfile.TemporaryDirectory() as temp:
                new=Path(temp)/p.name; dump(d,new); self.assertEqual(p.read_bytes(),new.read_bytes())
            return d
        ix=load(base/'recipe-index-26.4.json');r=load(base/'recipe-rules-26.4.json')
        self.assertEqual(len(ix['all']),2107);self.assertEqual(len(set(ix['all'].values())),22)
        self.assertEqual(set(ix['all'])-set(ix['pending']),set(r['recipes']))
        self.assertEqual(collections.Counter(ix['pending'].values()),{'specialized':386,'output_components':17})
        self.assertEqual(collections.Counter(v['kind'] for v in r['recipes'].values()),{'shaped':848,'shapeless':358,'processing':498})
        self.assertEqual(r['recipes']['minecraft:cake']['remainders'],{'minecraft:milk_bucket':{'count':1,'item':'minecraft:bucket'}})
        self.assertNotIn('minecraft:suspicious_stew_from_open_eyeblossom',r['recipes'])
    def test_ingredient_alternatives_are_nonempty_unique_and_typed(self):
        self.assertEqual(ref_list('a'),['a']);self.assertEqual(ref_list(['b','a']),['a','b'])
        for bad in ([],['a','a'],[2]):self.assertRaises(ValueError,ref_list,bad)
