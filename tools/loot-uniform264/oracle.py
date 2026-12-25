#!/usr/bin/env python3
"""Independent raw-table reference, never reads the generated expression trees.
Every source block state and admitted non-block table gets low/high runs, then
a single-draw exhaustive ticket sweep for each draw site on either base run.
This covers finite local intervals, not a Cartesian product of all pool draws;
it is an injected-ticket comparison, not seeded Java RNG parity.
"""
import argparse, hashlib,json,zipfile
from pathlib import Path
from collections import Counter

ARCHIVE="e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb"
INDEX="4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d"
SILK="83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5"
GROUPS={"block":"blocks","chest":"chests","entity":"entities","gameplay":"gameplay"}
def sha(b):return hashlib.sha256(b).hexdigest()
def digest(v):return sha(json.dumps(v,sort_keys=True,separators=(",",":"),allow_nan=False).encode())
def need(v,why):
    if not v:raise ValueError(why)
class Tickets:
    def __init__(self,mode,at=-1,value=-1):
        self.mode,self.at,self.value=mode,at,value
        self.trace=[]
    def draw(self,n):
        need(type(n) is int and n>0,"invalid source RNG bound")
        t=self.value if len(self.trace)==self.at else n-1 if self.mode else 0
        need(0<=t<n,"ticket outside requested bound")
        self.trace.append((n,t));return t
    def number(self,n):
        if type(n) is int:return n
        need(set(n)=={"type","min","max"} and n["type"]=="minecraft:uniform","unexpected source provider")
        a,b=n["min"],n["max"]
        need(type(a) is int and type(b) is int and 0<=a<=b,"invalid interval")
        # Independent direct finite enumeration; choose by index into set of outcomes.
        options=list(range(a,b+1))
        return options[0] if len(options)==1 else options[self.draw(len(options))]

def condition(x,owner,props):
    if x is None:return True
    need(owner is not None,"non-block condition")
    if x=={"type":"minecraft:survives_explosion"}:return True
    if x=="minecraft:tool/can_silk_touch":return False
    need(isinstance(x,dict) and set(x)=={"type","blocks","state"} and x["type"]=="minecraft:match_block","unsupported source condition")
    return x["blocks"]==owner and all(props[k]==v for k,v in x["state"].items())

def leaves(e,owner,props):
    if not condition(e.get("condition"),owner,props):return []
    if e["type"]=="minecraft:alternatives":
        for child in e["children"]:
            result=leaves(child,owner,props)
            if result:return result
        return []
    need(e["type"] in ("minecraft:empty","minecraft:item"),"unexpected source entry")
    return [e]

def mods(v):return v if isinstance(v,list) else [v]
def reference(table,owner,props,caps,rng):
    output=[]
    for p in table.get("pools",[]):
        if not condition(p.get("condition"),owner,props):continue
        rolls=rng.number(p["rolls"])
        for _ in range(rolls):
            eligible=[n for e in p["entries"] for n in leaves(e,owner,props)]
            if not eligible:continue
            if len(eligible)==1: selected=eligible[0]
            else:
                # Ticket-expanded source choices; different algorithm from
                # Rust subtracting loop, including all weighted empties.
                expanded=[e for e in eligible for _ in range(e.get("weight",1))]
                selected=expanded[rng.draw(len(expanded))]
            if selected["type"]=="minecraft:empty":continue
            n=1
            for m in mods(selected.get("modifier",[]))+mods(p.get("modifier",[]))+mods(table.get("modifier",[])):
                if not n:break
                if not condition(m.get("condition"),owner,props):continue
                op=m["type"]
                if op=="minecraft:set_count":
                    need(not m.get("add",False),"additive not admitted");n=rng.number(m["count"])
                elif op=="minecraft:explosion_decay":pass
                elif op=="minecraft:apply_bonus":
                    need(m["enchantment"]=="minecraft:fortune","unapproved bonus")
                    if m["formula"]=="minecraft:ore_drops":pass
                    elif m["formula"]=="minecraft:uniform_bonus_count": n+=rng.draw(1)
                    else:raise ValueError("unsupported source bonus")
                elif op=="minecraft:limit_count":
                    limit=m["limit"]
                    if type(limit) is int:n=limit
                    else:n=max(limit.get("min",0),min(limit.get("max",255),n))
                else:raise ValueError("unknown source modifier")
            # Split via independent quotient/remainder.
            item=selected["name"]; cap=caps[item]
            q,r=divmod(n,cap);output.extend([(item,cap)]*q)
            if r:output.append((item,r))
    return output

def line(state,mode,at,value,trace,products):
    return f"{state}|{mode}|{at}|{value}|" + ",".join(f"{bound}:{ticket}" for bound,ticket in trace) + "|" + ",".join(f"{name}:{count}" for name,count in products)+"\n"

def build(archive,index_path,asset):
    need(sha(archive.read_bytes())==ARCHIVE and sha(index_path.read_bytes())==INDEX,"wrong source pins")
    idx=json.loads(index_path.read_bytes())["tables"]
    # Identity/context selection only; no generated tests, count ranges,
    # entry operators, expected digests or examples read from the sidecar.
    keys={r["id"]:(r["owner"],r["context"]) for r in json.loads(asset.read_bytes())["rows"]}
    need(len(keys)==157,"admission size")
    stats=Counter();report={}
    with zipfile.ZipFile(archive) as z:
        def data(f):return json.loads(z.read("net/minestom/data/"+f+".json"))
        source={}
        for g,folder in GROUPS.items():
            source.update({"minecraft:"+folder+"/"+k.removeprefix("minecraft:"):v for k,v in data("loot_tables/"+g+"_loot_tables").items()})
        blocks=data("block")
        items=data("item")
        # Check actual item-data source structure before trusting caps.
        caps={k:v["components"]["minecraft:max_stack_size"] for k,v in items.items()}
        need(len(caps)==1686 and len(blocks)==1311 and sum(len(b["states"]) for b in blocks.values())==37840,"registry count")
        need(digest(data("predicate")["minecraft:tool/can_silk_touch"])==SILK,"predicate pin")
        for key,(owner,ctx) in sorted(keys.items()):
            t=source[key]
            need(digest(t)==idx[key]["sha256"] and t["type"]=="minecraft:"+ctx,"source identity mismatch")
            states=[(-1,{})] if owner is None else sorted((v["stateId"],dict(q.split("=",1) for q in k[1:-1].split(",") if q)) for k,v in blocks[owner]["states"].items())
            h=hashlib.sha256();cases=0;draws=0;products=0;max_trace=0
            for state,props in states:
                for mode in (0,1):
                    rng=Tickets(mode);base=reference(t,owner,props,caps,rng)
                    trace=rng.trace
                    variants=[(-1,-1)]+[(i,value) for i,(bound,ticket) in enumerate(trace) for value in range(bound) if value!=ticket]
                    # Every alternate weighted ticket at each base draw site,
                    # every alternate count or roll ticket on those same sites.
                    for at,value in variants:
                        rng=Tickets(mode,at,value);result=reference(t,owner,props,caps,rng)
                        need(at<len(rng.trace),"variant draw disappeared")
                        h.update(line(state,mode,at,value,rng.trace,result).encode("ascii"))
                        cases+=1;draws+=len(rng.trace);products+=len(result)
                        max_trace=max(max_trace,len(rng.trace))
            report[key]={"states":len(states),"cases":cases,"draws":draws,"products":products,"max_trace":max_trace,"sha256":h.hexdigest()}
            stats.update({"tables":1,"states":len(states),"cases":cases,"draws":draws,"products":products})
            if owner:stats["block_states"]+=len(states)
    return {"scope":"plain non-explosion, zero luck/fortune, known harvest; pre-delivery raw split stacks; no Java RNG parity","totals":dict(stats),"rows":report}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("archive","index","asset","expected"):p.add_argument(n,type=Path)
    p.add_argument("--check",action="store_true");a=p.parse_args()
    facts=build(a.archive,a.index,a.asset)
    raw=json.dumps(facts,sort_keys=True,indent=2)+"\n"
    if a.check:need(a.expected.read_text()==raw,"oracle changed")
    else:a.expected.write_text(raw)
    print(facts["totals"])
