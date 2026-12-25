#!/usr/bin/env python3
"""Compile exact dual-confirmed plain 26.4 loot to a separate V2 sidecar.
No old deterministic bytecode is changed. Unsupported whole tables fail closed.
"""
import argparse, collections, hashlib, json, zipfile, sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import atomic264_loot_programs as old
from atomic264_loot import digest

ARCHIVE="e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb"
INDEX="4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d"
REGISTRY="f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5"
V1="69a9978523012d0b6ecc65744390ceed56c1434c44440cca4ac4136f5fd8b9ab"
GROUPS={"block":"blocks","chest":"chests","entity":"entities","gameplay":"gameplay"}
CONTEXT={"block":{"minecraft:block"},"chest":{"minecraft:chest"},"entity":{"minecraft:entity"},"gameplay":{"minecraft:fishing","minecraft:gift","minecraft:barter"}}
fields=old.fields
check=old.check
Denied=old.Denied

def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def integer(n,lo=0,hi=255):return type(n) is int and lo<=n<=hi
def provider(v):
    if integer(v):return {"op":"constant","value":v}
    fields(v,("type","min","max"))
    check(v["type"]=="minecraft:uniform" and integer(v["min"]) and integer(v["max"],v["min"]),"unsupported integer provider")
    return {"op":"uniform","min":v["min"],"max":v["max"]}

def test(v,key,domains):
    if key is None:
        check("condition" not in v,"non-block context-dependent condition")
        return {"op":"always"}
    return old.optional_condition(v,key,domains)

def modifiers(v,key,domains):
    check(isinstance(v,(list,dict)),"unsupported modifier list")
    flat=v if isinstance(v,list) else [v]
    check(len(flat)<=16,"modifier budget")
    out=[]
    for f in flat:
        check(isinstance(f,dict),"unknown modifier")
        cond=test(f,key,domains)
        op=f.get("type")
        if op=="minecraft:set_count":
            fields(f,("type","count"),("condition","add"))
            check(f.get("add",False) is False,"additive count")
            out.append({"op":"set_count","value":provider(f["count"]),"test":cond})
        elif key is not None and f=={"type":"minecraft:explosion_decay"}:
            out.append({"op":"explosion_decay","test":cond})
        elif key is not None and f=={"type":"minecraft:apply_bonus","enchantment":"minecraft:fortune","formula":"minecraft:ore_drops"}:
            out.append({"op":"fortune_ore_plain","test":cond})
        elif key is not None and op=="minecraft:apply_bonus":
            fields(f,("type","enchantment","formula","parameters"))
            check(f["enchantment"]=="minecraft:fortune" and f["formula"]=="minecraft:uniform_bonus_count","unverified bonus formula")
            fields(f["parameters"],("bonusMultiplier",))
            n=f["parameters"]["bonusMultiplier"]
            check(integer(n,0,64),"bonus multiplier")
            out.append({"op":"fortune_uniform_plain","multiplier":n,"test":cond})
        elif key is not None and op=="minecraft:limit_count":
            fields(f,("type","limit"),("condition",))
            lim=f["limit"]
            if integer(lim):
                lo=hi=lim
            else:
                fields(lim,(),("min","max"))
                check(bool(lim),"empty limits")
                lo,hi=lim.get("min",0),lim.get("max",255)
                check(integer(lo) and integer(hi,lo),"invalid count limits")
            out.append({"op":"limit_count","min":lo,"max":hi,"test":cond})
        else:raise Denied("unsupported modifier "+str(op))
    return out

def entry(e,key,domains,items,depth=0):
    check(depth<=4,"entry nesting budget")
    fields(e,("type",),("name","condition","modifier","children","weight","quality"))
    cond=test(e,key,domains)
    check(integer(e.get("weight",1),1,100000) and type(e.get("quality",0)) is int and e.get("quality",0)==0,"weight or quality")
    weight=e.get("weight",1)
    typ=e["type"]
    if typ=="minecraft:item":
        fields(e,("type","name"),("condition","modifier","weight","quality"))
        check(isinstance(e["name"],str) and e["name"] in items and e["name"]!="minecraft:air","unknown item")
        return {"test":cond,"weight":weight,"kind":{"op":"item","item":e["name"],"modifiers":modifiers(e.get("modifier",[]),key,domains)}}
    if typ=="minecraft:empty":
        fields(e,("type",),("condition","weight","quality"))
        return {"test":cond,"weight":weight,"kind":{"op":"empty"}}
    if key is not None and typ=="minecraft:alternatives":
        fields(e,("type","children"),("condition",))
        kids=e["children"];check(isinstance(kids,list) and 1<=len(kids)<=16,"alternative budget")
        return {"test":cond,"weight":weight,"kind":{"op":"alternatives","children":[entry(c,key,domains,items,depth+1) for c in kids]}}
    raise Denied("unsupported entry "+str(typ))

def program(t,id,key,domains,items):
    fields(t,("type","random_sequence"),("pools","modifier"))
    check(t["random_sequence"]==id,"random sequence identity")
    # Non-block scope is intentionally unchanged versus existing audit;
    # all context-dependent effects and outer modifiers remain refused.
    if key is None:check("modifier" not in t,"non-block table modifiers")
    tablemods=modifiers(t.get("modifier",[]),key,domains)
    pools=t.get("pools",[])
    check(isinstance(pools,list) and len(pools)<=16,"pool budget")
    out=[]
    total_rolls=0
    for p in pools:
        fields(p,("entries","rolls"),("condition","modifier","bonus_rolls"))
        check(type(p.get("bonus_rolls",0)) is int and p.get("bonus_rolls",0)==0,"luck bonus")
        if key is None:check("modifier" not in p,"non-block pool modifiers")
        rolls=provider(p["rolls"])
        total_rolls+=rolls.get("max",rolls.get("value",0))
        check(total_rolls<=128,"roll budget")
        entries=p["entries"];check(isinstance(entries,list) and 1<=len(entries)<=128,"entry budget")
        out.append({"test":test(p,key,domains),"rolls":rolls,"entries":[entry(e,key,domains,items) for e in entries],"modifiers":modifiers(p.get("modifier",[]),key,domains)})
    return {"modifiers":tablemods,"pools":out}

def build(archive,index_path,regpath,oldpath):
    check(sha(archive)==ARCHIVE and sha(index_path)==INDEX and sha(regpath)==REGISTRY and sha(oldpath)==V1,"source pin")
    index=json.loads(index_path.read_bytes());reg=json.loads(regpath.read_bytes())
    original=json.loads(oldpath.read_bytes())
    check(reg["version"][0]=="26.4" and reg["states"]==37840 and index["reference"]=="7161196877ca83314bf2ebf209f4def73fe0456f" and index["version"]=="26.4","source version")
    known={r[0] for r in original["rows"]}
    check(len(known)==1039 and original["silk_sha256"]==old.SILK_HASH,"v1 denominator")
    domains={r[0]:dict(r[3]) for r in reg["blocks"]};items={r[0]:r[1] for r in reg["items"]}
    rows=[];denied=[];counts=collections.Counter()
    with zipfile.ZipFile(archive) as z:
        def data(name): return json.loads(z.read("net/minestom/data/"+name+".json"))
        check(digest(data("predicate")["minecraft:tool/can_silk_touch"])==old.SILK_HASH,"predicate pin")
        for group,folder in GROUPS.items():
            source=data("loot_tables/"+group+"_loot_tables")
            for key,t in sorted(source.items()):
                id="minecraft:"+folder+"/"+key.removeprefix("minecraft:")
                source_hash=index["tables"][id]["sha256"]
                check(digest(t)==source_hash and t["type"] in CONTEXT[group],"unverified table "+id)
                counts[t["type"]+":source"]+=1
                if group=="block" and key in known:
                    counts[t["type"]+":v1"]+=1
                    continue
                try:
                    if group=="block":check(key in domains,"missing block identity")
                    row=program(t,id,key if group=="block" else None,domains.get(key,{}),items)
                    rows.append({"id":id,"context":t["type"].removeprefix("minecraft:"),"owner":key if group=="block" else None,"sha256":source_hash,**row})
                    counts[t["type"]+":v2"]+=1
                except Denied as e:
                    denied.append((id,str(e)))
                    counts[t["type"]+":denied"]+=1
    check(sum(n for k,n in counts.items() if k.endswith(":source"))==1420,"total")
    rows.sort(key=lambda r:r["id"])
    denied.sort()
    return {"version":"26.4","schema":"atomic-loot-v2-264","silk_sha256":old.SILK_HASH,"rows":rows},denied,dict(sorted(counts.items()))

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("archive","index","registry","v1","output","deny"):p.add_argument(n,type=Path)
    p.add_argument("--check",action="store_true");a=p.parse_args()
    rows,denied,counts=build(a.archive,a.index,a.registry,a.v1)
    output=json.dumps(rows,sort_keys=True,separators=(",",":"))+"\n"
    report=json.dumps({"counts":counts,"denied":denied},sort_keys=True,indent=2)+"\n"
    if a.check:
        check(a.output.read_text()==output and a.deny.read_text()==report,"generated artifacts diverge")
    else:
        a.output.write_text(output);a.deny.write_text(report)
    print(json.dumps(counts,sort_keys=True))
