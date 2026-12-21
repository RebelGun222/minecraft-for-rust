import copy
from itertools import product
import unittest

from java263_catalog import CatalogError, state_key
from java263_stair_geometry import build, mask, FACING, HALVES, CORNERS, RING


def sample():
    block = "minecraft:synthetic_stairs"
    rows, geom = [], {}
    props={"facing":list(FACING),"half":list(HALVES),"shape":list(CORNERS),
           "waterlogged":["false","true"]}
    for f,h,c,w in product(FACING, HALVES, CORNERS, ("false","true")):
        fields = dict(facing=f,half=h,shape=c,waterlogged=w)
        k = state_key(block,fields)
        rows.append(dict(key=k, block=block, properties=fields))
        bits=mask(f,h,c)
        boxes=[]
        for y in range(2):
            for i,(x,z) in enumerate(RING):
                if bits&(1<<(y*4+i)):
                    boxes.append([x/2,y/2,z/2,(x+1)/2,(y+1)/2,(z+1)/2])
        geom[k]={name:copy.deepcopy(boxes) for name in ("selection","collision","visual","occlusion")}
        geom[k]["interaction"]=[]
    return {"target":{"edition":"java","version":"26.3","protocol":777,"world_version":5023},
            "differences":[],"blocks":[{"key":block,"properties":props}],"block_states":rows,"state_geometry":geom}


class StairGeometryTest(unittest.TestCase):
    def test_exact_rotation_and_distinct_handedness(self):
        self.assertEqual(mask("north","bottom","outer_left"),0x1f)
        self.assertEqual(mask("east","bottom","outer_left"),0x2f)
        self.assertEqual(mask("east","top","outer_right"),0xf4)
        self.assertEqual(mask("west","bottom","inner_right"),0xbf)

    def test_all_states_contribute_to_immutable_compressed_proof(self):
        v=sample(); r=build(v, expected_blocks=1)
        self.assertEqual((r["blocks"],r["states"],r["occupancy_checks"],len(r["masks"])), (1,80,2560,40))
        v["block_states"].reverse()
        self.assertEqual(build(v,expected_blocks=1),r)

    def test_valid_shaped_boxes_may_be_decomposed_differently(self):
        v=sample()
        row=next(x for x in v["block_states"] if x["properties"]["half"]=="bottom")
        key=row["key"]
        original=v["state_geometry"][key]["selection"]
        v["state_geometry"][key]["selection"]=[[0.,0.,0.,1.,.5,1.]]+[x for x in original if x[1]>.0]
        self.assertEqual(build(v,expected_blocks=1)["states"],80)

    def test_shape_differences_incomplete_and_duplicate_rows_fail(self):
        for mutation, error in [
            (lambda d:d["block_states"].pop(),"incomplete"),
            (lambda d:d["block_states"].append(d["block_states"][0]),"duplicate"),
            (lambda d:d["target"].update(world_version=5000),"version"),
            (lambda d:next(iter(d["state_geometry"].values()))["visual"].pop(),"visual"),
            (lambda d:next(iter(d["state_geometry"].values()))["collision"][0].__setitem__(1,.25),"lattice"),
        ]:
            with self.subTest(error=error):
                v=sample();mutation(v)
                with self.assertRaisesRegex(CatalogError,error):
                    build(v,expected_blocks=1)
