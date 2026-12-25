"""The executable mining adapter and the table importer must not silently widen scope."""
from collections import Counter
import json
from pathlib import Path
import unittest
from atomic264_harvest import build, encode, resolve, FAMILIES, TIERS, GO_HARDNESS_SHA, GO_COMMIT, MCMETA
from atomic264_registry import INPUT_SHA

ROOT = Path(__file__).resolve().parents[1]
ASSET = ROOT / 'atomic-client/assets/harvest-26.4.json'
LOCAL = [ROOT.parent / k for k in ('atomic-minestom-data.jar','go-hardness.go','go-items.go','atomic62-recipe-reference')]

class HarvestTests(unittest.TestCase):
    def test_partition_and_source_provenance(self):
        facts = json.loads(ASSET.read_bytes())
        registry = json.loads((ASSET.parent/'registry-26.4.json').read_bytes())
        known = {r[0] for r in registry['blocks']}
        good, excluded = set(facts['blocks']), set(facts['excluded_blocks'])
        self.assertEqual(len(good), 1108)
        self.assertEqual(good | excluded, known)
        self.assertFalse(good & excluded)
        self.assertEqual(Counter(facts['excluded_blocks'].values()),
                         {'unbreakable':15,'instant':185,'fluid_or_default_waterlogged':3})
        self.assertEqual(set(facts['tools']), {f'minecraft:{t}_{f}' for f in FAMILIES for t in TIERS})
        self.assertEqual(len(facts['checked_tags']), 60)
        self.assertEqual(facts['provenance'], {'go_hardness':GO_HARDNESS_SHA,'go_revision':GO_COMMIT,
                         'go_items':INPUT_SHA[1],'minestom':INPUT_SHA[0],'mcmeta':MCMETA})
        self.assertEqual(ASSET.read_bytes(), encode(facts))

    def test_reference_resolution_fails_closed(self):
        tags = {'a':{'values':['#b','x']}, 'b':{'values':['x','y']}}
        self.assertEqual(resolve(tags,'a',{'x','y'}), {'x','y'})
        for invalid in ({'a':{'values':['#a']}}, {'a':{'values':['#no']}}, {'a':{'values':['z']}},
                        {'a':{'values':[{'id':'x','required':False}]}}):
            with self.assertRaises(ValueError):
                resolve(invalid,'a',{'x','y'})

    @unittest.skipUnless(all(p.exists() for p in LOCAL), 'pinned references absent')
    def test_reproducibility(self):
        self.assertEqual(ASSET.read_bytes(), encode(build(*LOCAL)))
