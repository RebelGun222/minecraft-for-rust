import json
from pathlib import Path
import tempfile
import unittest
from importer import check
from run import validate

class Contract(unittest.TestCase):
    def test_known_golden_rejection(self):
        expected=json.loads((Path(__file__).parent/'expected.json').read_text())['seeds']['42']
        validate(expected,expected)
        report=dict(expected,admitted=True)
        with self.assertRaises(ValueError): validate(report,expected)
        report=dict(expected,unsupported=0,candidate_supported=expected['total'])
        with self.assertRaises(ValueError): validate(report,report)
    def test_unknown_and_truncation(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/'chunk.bin'
            p.write_bytes(b'\xff\xff\x01'*(32**3))
            r=check([p]); self.assertFalse(r['admitted']); self.assertEqual(r['unsupported'],32**3)
            p.write_bytes(b'\x00')
            with self.assertRaises(ValueError): check([p])
