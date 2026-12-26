"""Comparator unit tests only: synthetic receipts deliberately mutated."""
import copy
import json
import unittest
from atomic_dry_jump_contract264 import validate_arc,read_rows,bracket_pixels,TICK,F32,JUMP,DRAG

def fixture():
    y=1.;v=JUMP;rows=[]
    for i in range(12):
        before=y;requested=F32(v);moved=max(requested,1.-before)
        y=before+moved;actual=0. if requested!=moved else v
        after=(actual-.08)*DRAG
        rows.append(dict(before=[.5,before,5.5],after=[.5,y,5.5],requested=[0.,requested,0.],moved=[0.,moved,0.],
                         velocity_in=v,velocity_out=after,started=i==0,grounded_before=i==0,landed=i==11,liquid=False))
        v=after
    return rows
class Test(unittest.TestCase):
    def test_correct(self):
        report=validate_arc(fixture(),stationary=True)
        self.assertEqual(report["donor_free_prefix_ticks"],11)
        self.assertFalse(report["java_runtime_pair"])
    def test_truncated(self):
        row=TICK+json.dumps(fixture()[0])
        self.assertEqual(read_rows(row,TICK),[])
        self.assertEqual(len(read_rows(row+"\n",TICK)),1)
        with self.assertRaises(AssertionError):read_rows(TICK+"{bad}\n",TICK)
    def test_pixel_timing_excludes_disk_encoding(self):
        # A non-native timing fixture only: the same event can be presented
        # during actual acquisition, then land while encoding the saved PNG.
        # Do not re-read the marker after encoding and call it acquisition.
        observed=[{"active":True,"feet":[.5,2.,5.5]}]
        times=iter((10.,10.04))
        def acquire():return "raw-original-pixels"
        pixels,record=bracket_pixels(acquire,lambda:observed[-1],lambda:next(times))
        observed.append({"active":False,"feet":[.5,1.,5.5]})  # slow disk encoding later
        self.assertEqual(pixels,"raw-original-pixels")
        self.assertTrue(record["present_before"]["active"])
        self.assertTrue(record["present_after"]["active"])
        self.assertAlmostEqual(record["acquisition_s"],.04)
    def test_wrong_scalar(self):
        rows=fixture();rows[3]["velocity_out"]+=.001
        with self.assertRaises(AssertionError):validate_arc(rows,stationary=True)
    def test_wrong_coordinates(self):
        rows=fixture();rows[2]["after"][1]+=.1
        with self.assertRaises(AssertionError):validate_arc(rows,stationary=True)
    def test_missing_landing(self):
        with self.assertRaises(AssertionError):validate_arc(fixture()[:-1],stationary=True)
    def test_second_start(self):
        rows=fixture();rows[4]["started"]=True
        with self.assertRaises(AssertionError):validate_arc(rows,stationary=True)
    def test_wet_unknown_rejected(self):
        rows=fixture();rows[3]["liquid"]=True
        with self.assertRaises(AssertionError):validate_arc(rows,stationary=True)
if __name__=="__main__":unittest.main()
