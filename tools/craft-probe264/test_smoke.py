"""Small standalone contract check, runs without source archives or Cargo."""
import json,re,unittest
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
        self.assertEqual((len(r['padding_differences']),r['differing_cases'],r['other_differences']),(7,34,0))
        self.assertEqual(r['pending_recipe_witnesses'],g['pending_component_recipes'])
        self.assertTrue(all(re.fullmatch(r'[0-9a-f]{64}',x) for x in [s['fixture_sha256'],*s['matcher_blob_sha256'].values()]))
        self.assertFalse((HERE/'fixtures.json').exists(),'do not publish fixture blob')
if __name__=='__main__':unittest.main()
