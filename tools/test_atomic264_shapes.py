import json
from pathlib import Path
import unittest
from atomic264_shapes import parse_boxes
class ShapeValidation(unittest.TestCase):
    def test_strict_shapes_are_complete_finite_and_nondegenerate(self):
        positive='[AABB[0.0, 0.0, 0.0] -> [1.0, 1.5, 1.0]]'
        self.assertEqual(parse_boxes(positive),((0.,0.,0.,1.,1.5,1.),))
        self.assertEqual(parse_boxes('[]'),());self.assertEqual(parse_boxes('{}',True),())
        for s in ('bad','[bad]',positive+'tail',positive.replace('1.5','0.0'),positive.replace('1.5','inf'),positive.replace('1.5','nyet')):
            self.assertRaises(ValueError,parse_boxes,s)
    def test_shape_ranges_cover_all_ids_without_rounding_or_silent_agreement(self):
        p=Path(__file__).resolve().parents[1]/'atomic-client'/'assets'/'block-shapes-26.4.json'
        d=json.loads(p.read_bytes());self.assertEqual(d['version'],'26.4')
        self.assertEqual(d['end_runs'][-1][0],37840)
        self.assertEqual(len(d['end_runs']),23306)
        self.assertEqual(d['disagreements'],[110,0]);self.assertEqual(d['hardness_or_tool_disagreements'],[])
        self.assertEqual(d['first_disagreements'][0][0],46);self.assertEqual(d['first_disagreements'][1],[])
