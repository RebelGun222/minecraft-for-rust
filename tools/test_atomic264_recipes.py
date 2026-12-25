from pathlib import Path
import collections
import json
import unittest
from atomic264_recipes import dump, ref_list, occupied_shape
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
    def test_padded_26_4_recipes_match_occupied_shape(self):
        base=Path(__file__).resolve().parents[1]/'atomic-client'/'assets'
        recipes=json.loads((base/'recipe-rules-26.4.json').read_bytes())['recipes']
        ids={'mace':2,'spyglass':3,'creaking_heart':3,'waxed_chiseled_copper':2,'waxed_exposed_chiseled_copper':2,'waxed_weathered_chiseled_copper':2,'waxed_oxidized_chiseled_copper':2}
        for name,height in ids.items():
            with self.subTest(name=name):
                row=recipes['minecraft:'+name]
                self.assertEqual(len(row['shape']),height)
                self.assertTrue(all(len(x)==1 and x[0] for x in row['shape']))
                self.assertEqual(row['station'],'hand_or_workbench' if height==2 else 'workbench')
                self.assertTrue(row['mirror'])
    def test_outer_empty_cells_only_and_empty_rejected(self):
        a,b=['a'],['b']
        self.assertEqual(occupied_shape([None,None,None,None,a,None,b,None,None],3,3),[[None,a],[b,None]])
        # Interior gap cannot shrink: only the bounding rectangle may be removed.
        self.assertEqual(occupied_shape([a,None,b,None,None,None,None,None,None],3,3),[[a,None,b]])
        with self.assertRaises(ValueError): occupied_shape([None]*9,3,3)
