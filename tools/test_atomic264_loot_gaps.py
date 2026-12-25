"""One-source metadata is useful but cannot silently enter the two-source corpus."""
import collections
import csv
import json
import unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
GAPS=ROOT/'tools/loot-gap264'
class SourceGapScope(unittest.TestCase):
    def test_metadata_and_keys_remain_separate_from_paired_interpreter_input(self):
        report=json.loads((GAPS/'summary.json').read_bytes())
        paired=json.loads((ROOT/'atomic-client/assets/loot-index-26.4.json').read_bytes())['tables']
        with (GAPS/'loot-gap53.tsv').open(encoding='utf-8',newline='') as f:
            entries=list(csv.DictReader(f,delimiter='\t'))
        keys={x['key'] for x in entries}
        self.assertEqual(len(entries),len(keys))
        self.assertEqual(keys,report['rows'].keys())
        self.assertEqual((len(paired),len(keys),len(paired.keys()|keys)),(1420,53,1473))
        self.assertTrue(keys.isdisjoint(paired))
        self.assertEqual(collections.Counter(x['group'] for x in entries),report['groups'])
        for t in entries:
            r=report['rows'][t['key']]
            self.assertEqual(t['canonical_sha256'],r['canonical_sha256'])
            self.assertEqual(t['status'],'summary_only_unverified')
            self.assertFalse(r['archive_exact_full_id'] or r['archive_exact_body_other_id'] or r['archive_body_ignoring_sequence'] or r['archive_other_candidate_body_match'])
    def test_lookalikes_and_reference_are_not_table_bodies(self):
        r=json.loads((GAPS/'summary.json').read_bytes());rows=r['rows']
        self.assertEqual(sum(bool(x['archive_same_suffix']) for x in rows.values()),33)
        self.assertEqual([k for k,x in rows.items() if x['archive_full_id_mentions']],['minecraft:till/rooted_dirt'])
        self.assertEqual(r['verified_additional'],0)
        self.assertEqual((r['full_id_matches'],r['exact_body_other_id_rows'],r['json_archive_members_scanned']),(0,0,79))
