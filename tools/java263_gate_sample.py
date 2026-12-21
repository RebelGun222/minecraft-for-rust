"""Extract and validate one 26.3 gate practice recipe/drop from pinned factual projections."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import packed, read_json, require, version, build_catalog

GATE="minecraft:oak_fence_gate"
LOOT="minecraft:blocks/oak_fence_gate"
PLANK="minecraft:oak_planks"
STICK="minecraft:stick"
RULES_SHA="dfda9f5a5b58e6e8963b60f2dfa0f5da59020ec48122772130ecb2e618c40ff4"


def audit(src,components):
    require(src.get("schema")==1 and src.get("target")=="26.3","unrecognized rule packet contract")
    require({PLANK,STICK,GATE} <= set(src.get("items", [])),"missing registered gate ingredients")
    r=src.get("recipes",{}).get(GATE)
    require(isinstance(r,dict) and r.get("kind")=="shaped" and r.get("station")=="workbench"
            and r.get("mirror") is True and r.get("result")=={"item":GATE,"count":1},
            "different gate result or recipe type")
    arrangements=[[[STICK],[PLANK],[STICK]],[[STICK],[PLANK],[STICK]]]
    require(r.get("shape")==arrangements,"unexpected anchored gate shape")
    require(r.get("remainders",{})=={},"unexpected declared gate remainder")
    require(all(k in components and isinstance(components[k],dict)
                and not any("remainder" in f for f in components[k]) for k in (PLANK,STICK)),
            "missing or unsupported remainder information for default ingredients")
    t=src.get("loot",{}).get(LOOT)
    require(isinstance(t,dict) and t.get("context")=="block" and t.get("functions")==[]
            and isinstance(t.get("pools"),list) and len(t["pools"])==1,"unsupported gate table form")
    p=t["pools"][0]
    require(p.get("rolls")=={"op":"constant","value":1} and p.get("bonus_rolls")=={"op":"constant","value":0}
            and p.get("conditions")==[{"op":"survives_explosion"}] and p.get("functions")==[]
            and len(p.get("entries",[]))==1,"unexpected gate loot conditions or pool")
    e=p["entries"][0]
    require(e=={"kind":"item","weight":1,"quality":0,"item":GATE,"conditions":[],"functions":[]},
            "unexpected gate drop or count")
    r={k:copy.deepcopy(r[k]) for k in ("kind","station","shape","mirror","result")}
    r["remainders"]={} # Default modeled ingredients only; Atomic doesn't import modified stack components.
    return {"schema":1,"target":"26.3","provenance":"Atomic curated oak fence gate practice facts; pinned 26.3 rule and item component projections; Atomic RNG",
            "items":[GATE,PLANK,STICK],"item_tags":{},"enchantment_tags":{},
            "recipes":{GATE:r},"loot":{LOOT:{"context":"block","functions":[],
                                          "random_sequence":None,"pools":[copy.deepcopy(p)]}}}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rules",type=Path,required=True,help="private pinned normalized 26.3 packet")
    parser.add_argument("--catalog-source",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True,help="new local gate profile outside repo")
    args=parser.parse_args()
    tool=Path(__file__).resolve().parent
    root=tool.parent
    assets=root/"atomic-client/assets"
    try:
        require(not args.output.resolve().is_relative_to(root) and not args.output.is_symlink(),
                "output must be a new local file outside repository")
        require(args.rules.is_file() and args.rules.stat().st_size<=12*1024*1024,"unbounded rules source")
        data=args.rules.read_bytes()
        require(hashlib.sha256(data).hexdigest()==RULES_SHA,"unexpected resolved rule source")
        original=packed(args.catalog_source,read_json((tool/"java263_sources.json").read_bytes()))
        version(original)
        definitions=build_catalog(original,read_json((tool/"java263_art.json").read_bytes()),
                                  read_json((assets/"catalog-v1.json").read_bytes()),
                                  {p.stem for p in (assets/"tiles").glob("*.png")})
        block=definitions["block_parameters"][GATE]
        item=definitions["item_parameters"][GATE]
        require(not definitions["differences"] and block["hardness"]["value"]==2
                and block["blast_resistance"]["value"]==3 and block["requires_tool_flag"] is False
                and item["stack_limit"]["value"]==64 and item["max_durability"]["value"] is None,
                "disputed or changed gate facts")
        components={k:original["items"][k]["components"] for k in (STICK,PLANK)}
        packet=audit(read_json(data),components)
        payload=json.dumps(packet,sort_keys=True,allow_nan=False,separators=(",",":"))+"\n"
        with args.output.open("x",encoding="utf-8",newline="\n") as f:
            f.write(payload)
        print("Anchored 26.3 gate: 2×3, one output, no default remainders, conditional self-drop;"
              " stack 64; hardness/resistance 2/3 (not timed); dynamic behavior not certified.")
    except (OSError,ValueError,TypeError,KeyError,zipfile.BadZipFile) as e:
        print(f"Gate evidence rejected: {e}",file=sys.stderr)
        return 2
    return 0


if __name__=="__main__":
    sys.exit(main())
