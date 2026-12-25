"""Small standalone contract check, runs without source archives or Cargo."""
import hashlib,json,re,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent
class SnapshotSmoke(unittest.TestCase):
    def test_summary_consistency(self):
        s=json.loads((HERE/'summary.json').read_text())
        g=s['generator'];r=s['rust']
        self.assertEqual(g['source_shaped']+g['source_shapeless'],g['all_supported_observed'])
        self.assertEqual(g['positive_unique_matches']+g['no_supported_match'],g['distinct_cases'])
        self.assertEqual(r['equal_match_cases']+r['differing_cases'],g['distinct_cases'])
        self.assertEqual(r['exact_transactions']+r['missing_matches'],g['positive_unique_matches'])
        self.assertEqual(sum(r['padding_differences'].values()),r['differing_cases'])
        self.assertEqual((len(s['padded_source_patterns']),len(r['padding_differences']),r['differing_cases'],r['other_differences']),(7,0,0,0))
        prior=(HERE/s['previous_record']['file']).read_bytes()
        self.assertEqual(hashlib.sha256(prior).hexdigest(),s['previous_record']['sha256'])
        old=json.loads(prior)
        self.assertEqual(old['fixture_sha256'],s['fixture_sha256'])
        self.assertEqual(old['generator'],g)
        self.assertEqual(set(old['rust']['padding_differences']),set(s['padded_source_patterns']))
        self.assertEqual(old['rust']['differing_cases'],34)
        self.assertEqual(old['rust']['exact_transactions'],10901)
        self.assertEqual(r['equal_match_cases'],14760)
        self.assertEqual(r['exact_transactions'],10935)
        self.assertEqual(r['pending_recipe_witnesses'],g['pending_component_recipes'])
        self.assertTrue(all(re.fullmatch(r'[0-9a-f]{64}',x) for x in [s['fixture_sha256'],*s['matcher_blob_sha256'].values()]))
        self.assertFalse((HERE/'fixtures.json').exists(),'do not publish fixture blob')
if __name__=='__main__':unittest.main()
