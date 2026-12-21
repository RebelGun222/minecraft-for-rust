"""Exact 26.3 instrument eligibility and pool-call evidence, not audio or Java RNG."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from java263_catalog import key, read_json, require
from java263_cooking_facts import git_object
from java263_loot_reference import requirements
from java263_rules import SOURCE

CONTEXT={"name":"26.3","edition":"java","protocol":777,"data_version":5023}
HORN="minecraft:goat_horn"
OUTPOST="minecraft:chests/pillager_outpost"
ALL="minecraft:goat_horns"
REGULAR="minecraft:regular_goat_horns"
SCREAMING="minecraft:screaming_goat_horns"
REFERENCE_SHA="8eca6e33cfe176c58aa5716c6087297451b949f6feb3c4662ec194268b9018b1"


def expand(tag, graph, known, active=frozenset()):
    require(tag in graph and tag not in active and len(active)<=16,"unknown instrument tag, cycle or nested depth")
    require(isinstance(graph[tag],list) and 1<=len(graph[tag])<=64,"invalid instrument selector")
    out=[]
    for name in graph[tag]:
        require(isinstance(name,str),"invalid instrument choice")
        if name.startswith("#"):
            out.extend(expand(name[1:],graph,known,active|{tag}))
        else:
            require(name in known,"unknown instrument choice")
            out.append(name)
        require(len(out)<=64 and len(set(out))==len(out),"duplicated instrument choice or expanded overflow")
    return out


def audit(source,tags,known):
    require(source.get("schema")=="atomic_loot_reference_v1" and source.get("runtime_loadable") is False
            and source.get("version")==CONTEXT,"wrong source/version for instrument evidence")
    require(tags.keys()=={REGULAR,SCREAMING,ALL} and len(known)==8,"unexpected instrument registry schema")
    rg,sg,al=[expand(k,tags,known) for k in (REGULAR,SCREAMING,ALL)]
    require(len(rg)==len(sg)==4 and not set(rg).intersection(sg)
            and set(al)==known and set(rg+sg)==known,"overlapping or incomplete regular/screaming tags")
    table=source["domains"]["containers"]["tables"][OUTPOST]["table"]
    allevents=sum(c.get("operation")=="set_instrument" for domain in source["domains"].values()
                  for payload in domain["tables"].values() for c in requirements(payload["table"]))
    pools=[p for p in table["pools"] if any(f.get("operation")=="set_instrument" for f in p["functions"])]
    require(allevents==len(pools)==1 and table["context"]=="container" and not table["functions"],
            "expected one exact outpost instrument pool")
    pool=pools[0]
    require(len(pool["functions"])==1 and not pool["conditions"],"unexpected pool instrument condition")
    f=pool["functions"][0]
    require(not f["conditions"],"unexpected modifier condition")
    require(f["system"]=="instrument_selection" and f["parameters"]=={"options":["#"+REGULAR]},
            "wrong instrument options")
    require(len(pool["entries"])==1,"unexpected instrument pool item count")
    e=pool["entries"][0]
    require(e["kind"]=="item" and e["item"]==HORN and not e["functions"] and not e["conditions"]
            and e["weight"]==1 and e["quality"]==0,"unexpected instrument pool host")
    zero={"op":"constant","value":0}
    require(pool["rolls"]=={"op":"uniform","min":zero,"max":{"op":"constant","value":1}}
            and pool["bonus_rolls"]==zero,"unexpected instrument pool roll shape")
    return {"schema":"atomic_horn_choice_reference_v1","runtime_loadable":False,"version":CONTEXT,
            "call_site":OUTPOST,"item":HORN,"options":rg,"regular_choices":len(rg),"screaming_choices":len(sg),
            "pool_rolls":pool["rolls"],"java_rng_sequence":None}


def exact_instruments(checkout):
    require(git_object(checkout,"rev-parse","HEAD").decode("ascii").strip()==SOURCE,
            "unexpected instrument reference revision")
    require(not git_object(checkout,"status","--porcelain","--untracked-files=all").strip(),
            "modified instrument reference")
    root="data/minecraft/instrument"
    paths=git_object(checkout,"ls-tree","--name-only","-r",SOURCE,root).decode("ascii").splitlines()
    require(len(paths)==8 and all(p.startswith(root+"/") and p.endswith(".json") and "/" not in p[len(root)+1:] for p in paths),
            "unexpected instrument registry paths")
    registry={key(p.removesuffix(".json").rpartition("/")[2]) for p in paths}
    require(len(registry)==8,"duplicate instrument registry path")
    tags={}
    for id in (REGULAR, SCREAMING, ALL):
        inp="data/minecraft/tags/instrument/"+id.partition(":")[2]+".json"
        payload=read_json(git_object(checkout,"show",SOURCE+":"+inp))
        require(isinstance(payload,dict) and payload.keys()=={"values"},"unexpected tag file form")
        tags[id]=payload["values"]
    return tags,registry


def fragment(known, report):
    opts = report["options"]
    require(report.get("schema") == "atomic_horn_choice_reference_v1"
            and report.get("runtime_loadable") is False
            and report["item"] == HORN and report["version"] == CONTEXT
            and len(known) == 8 and len(opts) == 4 and len(set(opts)) == 4
            and set(opts) <= known, "unexpected scoped instrument fixture")
    op = {"op":"select_instrument","options":opts,"conditions":[]}
    entry = {"kind":"item","item":HORN,"weight":1,"quality":0,"functions":[],"conditions":[]}
    table = {"context":"container","random_sequence":None,"functions":[],
             "pools":[{"rolls":report["pool_rolls"],"bonus_rolls":{"op":"constant","value":0},
                       "conditions":[],"functions":[op],"entries":[entry]}]}
    return {"schema":1,"target":"26.3","provenance":"Atomic synthetic wrapper for a verified one-pool 26.3 instrument observation, not the complete outpost",
            "items":[HORN],"item_tags":{},"enchantment_tags":{},"instrument_ids":sorted(known),
            "recipes":{},"loot":{"minecraft:atomic_reference/ordinary_horn":table}}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--mcmeta",type=Path,required=True)
    p.add_argument("--reference",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--fragment",type=Path,help="private isolated executable test wrapper, not the original table")
    a=p.parse_args()
    import java263_catalog
    root=Path(java263_catalog.__file__).resolve().parents[1]
    try:
        outputs=[a.output]+([a.fragment] if a.fragment is not None else [])
        require(len(set(q.resolve() for q in outputs))==len(outputs)
                and all(not q.resolve().is_relative_to(root) and not q.exists() and not q.is_symlink() for q in outputs),
                "write diagnostic outputs only as new, distinct files outside the project")
        require(a.reference.is_file() and a.reference.stat().st_size<=16*1024*1024,"unbounded local source")
        data=a.reference.read_bytes()
        require(hashlib.sha256(data).hexdigest()==REFERENCE_SHA,"unrecognized structural source")
        tags,registry=exact_instruments(a.mcmeta)
        result=audit(read_json(data),tags,registry)
        with a.output.open("x",encoding="utf-8",newline="\n") as f:
            json.dump(result,f,sort_keys=True,allow_nan=False,separators=(",",":"));f.write("\n")
        if a.fragment is not None:
            with a.fragment.open("x",encoding="utf-8",newline="\n") as f:
                json.dump(fragment(registry,result),f,sort_keys=True,allow_nan=False,separators=(",",":"));f.write("\n")
        print(result["regular_choices"],"regular choices,",result["screaming_choices"],"screaming excluded; exact declared pool prerequisites, no Java RNG assertion.")
    except (OSError,ValueError,TypeError,KeyError,subprocess.SubprocessError) as e:
        print(f"instrument evidence rejected: {e}",file=sys.stderr)
        return 2
    return 0


if __name__=="__main__":
    sys.exit(main())
