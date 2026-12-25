"""Offline gate: the compact non-block audit never admits data via a name match."""
import collections
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
def read(path):
    return json.loads((ROOT/path).read_bytes())

class NonBlockCoverage(unittest.TestCase):
    def test_exact_paired_hash_for_every_row_and_no_execution_claim(self):
        index = read("atomic-client/assets/loot-index-26.4.json")
        report = read("tools/loot-nonblock264/report.json")
        rows = report["rows"]
        self.assertEqual(len(rows), 194)
        for key, row in rows.items():
            self.assertFalse(key.startswith("minecraft:blocks/"))
            self.assertEqual(row["source_sha256"], index["tables"][key]["sha256"], key)
            self.assertEqual(row["candidate"] is None, bool(row["first_denial"]), key)
        self.assertEqual(collections.Counter(r["context"] for r in rows.values()),
                         {"entity":110,"chest":58,"fishing":4,"gift":21,"barter":1})
        self.assertEqual(collections.Counter(r["context"] for r in rows.values() if r["candidate"] is not None),
                         {"entity":52,"chest":23,"fishing":1,"gift":19})
        self.assertEqual((report["candidate_tables"],report["candidate_nonempty"]), (95,65))
        donor=report["donor_controlled_ticket_test"]
        self.assertEqual((donor["tables"],donor["cases"],donor["draws_verified"]), (69,154,100))
