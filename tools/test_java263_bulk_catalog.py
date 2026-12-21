"""Import validation only; no external game schema, sources, downloads or Play."""

import hashlib
from pathlib import Path
import tempfile
import unittest
from java263_bulk_catalog import exact_section, relative_key, section_shape, strict_json


class BulkValidation(unittest.TestCase):
    def test_strict_json_rejects_duplicate_members_and_non_json_numbers(self):
        for raw in (b'{"a":{"b":1,"b":2}}', b'{"a":NaN}', b'{"a":Infinity}'):
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                strict_json(raw)

    def test_paths_and_counted_rows_are_guarded(self):
        for value in ('../blocks', 'test/file', 'Blocks', '', 'manifest'):
            with self.subTest(value=value), self.assertRaises(ValueError):
                relative_key(value)
        self.assertEqual(relative_key('state-geometry'), 'state-geometry.json')
        with self.assertRaisesRegex(ValueError, 'duplicate rows'):
            section_shape({'facts': [{'key':'a'}, {'key':'a'}]}, '/facts', 2)
        with self.assertRaisesRegex(ValueError, 'row count'):
            section_shape({'facts': {'a':1}}, '/facts', 2)
        self.assertEqual(section_shape({'facts': [{'kind':'item','key':'a'},
                                                 {'kind':'block','key':'a'}]}, '/facts', 2), 2)

    def test_pins_and_size_are_checked_before_returning_a_section(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            raw = b'{"facts":{"a":1}}'
            spec = dict(name='demo', file='demo.json', sha256=hashlib.sha256(raw).hexdigest(),
                        bytes=len(raw), max_bytes=1024, rows=1, count_pointer='/facts', status='reference')
            path = folder / 'demo.json'; path.write_bytes(raw)
            self.assertEqual(exact_section(folder,spec), (raw,{'facts':{'a':1}}))
            path.write_bytes(raw.replace(b':1',b':2'))
            with self.assertRaisesRegex(ValueError,'digest'):
                exact_section(folder,spec)
            path.write_bytes(raw+b' '*1100)
            with self.assertRaisesRegex(ValueError, 'file'):
                exact_section(folder,spec)
