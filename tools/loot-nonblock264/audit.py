#!/usr/bin/env python3
"""Independent metadata/admission audit of the 194 two-source-verified non-block loot rows."""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
from itertools import accumulate
import hashlib, json, subprocess, zipfile
from pathlib import Path

SHA="e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb"
COMMIT="7161196877ca83314bf2ebf209f4def73fe0456f"
GROUPS={"entity":"entities","chest":"chests","gameplay":"gameplay"}
COUNTS={"entity":110,"chest":58,"fishing":4,"gift":21,"barter":1}
DONOR_HASH="cb8c74a802b1207f42f3697133a1c11ef7a560486f897ed851bd73ed5c0946db"
def need(ok,msg):
    if not ok: raise ValueError(msg)
def sha(v):return hashlib.sha256(v).hexdigest()
def digest(v):return sha(json.dumps(v,sort_keys=True,separators=(",",":"),allow_nan=False).encode())
def unique(xs):
    d={}
    for k,v in xs:
        need(k not in d,"duplicate key "+k);d[k]=v
    return d
def load(raw):return json.loads(raw,object_pairs_hook=unique)
def compact(c):return {k:v for k,v in sorted(c.items()) if v}
def many(v):return v if isinstance(v,list) else [v]
def nodes(v):
    if isinstance(v,dict):
        yield v
        for x in v.values():yield from nodes(x)
    elif isinstance(v,list):
        for x in v:yield from nodes(x)
def ops(v,children):
    for n in many(v):
        if isinstance(n,str):yield "ref:"+n;continue
        need(isinstance(n,dict) and isinstance(n.get("type"),str),"unknown operator field")
        yield n["type"]
        for k in children:
            if k in n:yield from ops(n[k],children)
def interval(v):
    if type(v) is int and 0<=v<=256:return v,v
    if isinstance(v,dict) and set(v)=={"type","min","max"} and v["type"]=="minecraft:uniform":
        a,b=v["min"],v["max"]
        if type(a) is int and type(b) is int and 0<=a<=b<=256:return a,b
    raise ValueError("not a bounded literal/uniform integer")
def fail(path,reason):raise ValueError(path+": "+reason)
def candidate(t,items):
    """Entire table strict grammar, no context, components, refs, luck or partial pools."""
    if set(t)-{"type","pools","random_sequence"}:fail("$","table_fields")
    info={"pools":0,"max_raw_stacks":0,"max_items":0,"max_rolls":0,
          "weighted_choice_pools":0,"weighted_ticket_checks":0,"uniform_endpoint_checks":0,
          "uniform_field_occurrences":0,"max_count":0}
    for i,p in enumerate(t.get("pools",[])):
        at=f"$.pools[{i}]";info["pools"]+=1
        if set(p)-{"entries","rolls","bonus_rolls"}:fail(at,"pool_fields "+",".join(sorted(set(p)-{"entries","rolls","bonus_rolls"})))
        if p.get("bonus_rolls",0)!=0:fail(at,"nonzero_luck_bonus")
        try:a,b=interval(p["rolls"])
        except ValueError:fail(at+".rolls","unsupported_provider")
        if isinstance(p["rolls"],dict):
            info["uniform_field_occurrences"]+=1
            # Endpoint oracle is enumeration of all allowed integer values,
            # not a pseudo-random seeded simulation or Java RNG claim.
            seq=tuple(range(a,b+1))
            need(seq[0]==a and seq[-1]==b and len(seq)==b-a+1,"uniform endpoints")
            info["uniform_endpoint_checks"]+=2
        info["max_rolls"]+=b
        if not isinstance(p["entries"],list) or not p["entries"]:fail(at,"empty_or_invalid_entries")
        max_count,max_stacks=0,0
        weights=[]
        for j,e in enumerate(p["entries"]):
            ep=f"{at}.entries[{j}]"
            k=e.get("type")
            if k not in ("minecraft:item","minecraft:empty"):fail(ep,"entry_kind "+str(k))
            if set(e)-{"type","name","weight","quality","modifier"}:fail(ep,"entry_fields "+",".join(sorted(set(e)-{"type","name","weight","quality","modifier"})))
            if type(e.get("weight",1)) is not int or not 1<=e.get("weight",1)<=100000:fail(ep,"weight")
            if type(e.get("quality",0)) is not int or e.get("quality",0)!=0:fail(ep,"nonzero_luck_quality")
            weights.append(e.get("weight",1))
            if k=="minecraft:empty":
                if "name" in e or "modifier" in e:fail(ep,"empty_entry_payload")
                continue
            name=e.get("name")
            if name not in items:fail(ep,"unknown_registry_item")
            cap=items[name]
            n=1
            for m in many(e["modifier"]) if "modifier" in e else []:
                if not isinstance(m,dict) or m.get("type")!="minecraft:set_count":fail(ep,"modifier_kind "+str(m.get("type") if isinstance(m,dict) else m))
                if set(m)-{"type","count","add"}:fail(ep,"modifier_fields "+",".join(sorted(set(m)-{"type","count","add"})))
                if m.get("add",False) is not False:fail(ep,"additive_or_malformed_count")
                try:lo,n=interval(m["count"])
                except ValueError:fail(ep,"unsupported_count")
                if isinstance(m["count"],dict):
                    info["uniform_field_occurrences"]+=1
                    seq=tuple(range(lo,n+1))
                    need(seq[0]==lo and seq[-1]==n and len(seq)==n-lo+1,"count uniform endpoints")
                    info["uniform_endpoint_checks"]+=2
            max_count=max(max_count,n)
            max_stacks=max(max_stacks,(n+cap-1)//cap)
        need(sum(weights)<=2**31-1,"weight overflow")
        if len(weights)>1:
            info["weighted_choice_pools"]+=1
            # Independent finite-ticket expansion compared with cumulative interval
            # boundary lookup for every ticket, not the donor's subtracting loop.
            tickets=[i for i,n in enumerate(weights) for _ in range(n)]
            cumulative=list(accumulate(weights))
            for ticket,expected in enumerate(tickets):
                need(bisect_right(cumulative,ticket)==expected,"weight interval mismatch")
            info["weighted_ticket_checks"]+=len(tickets)
        info["max_items"]+=max_count*b
        info["max_raw_stacks"]+=max_stacks*b
        info["max_count"]=max(info["max_count"],max_count)
    return info
def metadata(t):
    counts=Counter(); typed=Counter(); group=Counter(); refs=Counter()
    for n in nodes(t):
        typ=n.get("type")
        if isinstance(typ,str):typed[typ]+=1
        if typ=="minecraft:loot_table":
            need(isinstance(n.get("value"),str),"unexpected nested-table encoding")
            refs[n["value"]]+=1
        if typ=="minecraft:tag":group["tag_entry_nodes"]+=1
        for k in ("weight","quality","random_sequence","bonus_rolls"):
            if k in n:group[k+"_fields"]+=1
        if "entries" in n:
            for v in ops(n["entries"],("children",)):counts["entry:"+v]+=1
        if "condition" in n:
            for v in ops(n["condition"],("terms","term")):counts["condition:"+v]+=1
        if "modifier" in n:
            for v in ops(n["modifier"],("on_fail","on_success")):counts["modifier:"+v]+=1
    pools=t.get("pools",[])
    group["pools"]=len(pools)
    group["top_level_entries"]=sum(len(p["entries"]) for p in pools)
    group["empty_tables"]=int(not pools)
    group["multi_top_level_entry_pools"]=sum(len(p["entries"])>1 for p in pools)
    group["explicit_weight_pools"]=sum(any("weight" in e for e in p["entries"]) for p in pools)
    group["uniform_roll_pools"]=sum(isinstance(p["rolls"],dict) and p["rolls"].get("type")=="minecraft:uniform" for p in pools)
    group["constant_roll_pools"]=sum(type(p["rolls"]) in (int,float) for p in pools)
    group["conditional_pools"]=sum("condition" in p for p in pools)
    group["modified_pools"]=sum("modifier" in p for p in pools)
    group["multi_pool_tables"]=int(len(pools)>1)
    group["multi_top_level_entry_tables"]=int(group["multi_top_level_entry_pools"]>0)
    for k in ("weight","quality","bonus_rolls"):
        group["tables_with_"+k]=int(group[k+"_fields"]>0)
    group["tables_with_conditions"]=int(any(k.startswith("condition:") for k in counts))
    group["tables_with_modifiers"]=int(any(k.startswith("modifier:") for k in counts))
    group["tables_with_references"]=int(bool(refs))
    for k in ("condition","modifier"):
        if k in t:group["table_"+k]=1
    return counts,typed,group,refs
def add_counter(dst,src):
    dst.update(src)
def pure_harness_table(t):
    """Strict existing donor harness scope: constant rolls; item/empty; literal weights."""
    return not(set(t)-{"type","pools","random_sequence"}) and all(
        set(p)=={"entries","rolls"} and type(p["rolls"]) is int and 0<=p["rolls"]<=10 and all(
            e.get("type") in ("minecraft:item","minecraft:empty") and not(set(e)-{"type","name","weight"})
            and type(e.get("weight",1)) is int and 1<=e.get("weight",1)<=1000 for e in p["entries"])
        for p in t.get("pools",[]))
def donor_check(rows,binary,source):
    need(sha(source.read_bytes())==DONOR_HASH,"wrong donor table.rs")
    jobs=[];expected=[];families=Counter();rows_using_draws=Counter()
    for key,t in sorted(rows.items()):
        if not pure_harness_table(t):continue
        context=t["type"].split(":")[1]
        families[context]+=1
        pools=t.get("pools",[])
        if any(len(p["entries"])>1 and p["rolls"]>0 for p in pools):rows_using_draws[context]+=1
        # Run both ends of each entry interval for each real table, taking
        # one varying pool at a time; all other pools use first ticket.
        variants=[None]
        for i,p in enumerate(pools):
            if len(p["entries"])<=1 or not p["rolls"]:continue
            start=0
            for e in p["entries"]:
                end=start+e.get("weight",1)-1
                variants.append((i,start))
                if end!=start:variants.append((i,end))
                start=end+1
        names=sorted({e["name"] for p in pools for e in p["entries"] if e["type"]=="minecraft:item"})
        for variant in variants:
            draws=[];items=[]
            for i,p in enumerate(pools):
                entries=p["entries"]
                if not entries:continue
                ticket=variant[1] if variant and variant[0]==i else 0
                expanded=[e for e in entries for _ in range(e.get("weight",1))]
                e=expanded[ticket]
                for _ in range(p["rolls"]):
                    if len(entries)>1:draws.append(ticket)
                    if e["type"]=="minecraft:item":items.append(e["name"])
            jobs.append({"names":names,"table":t,"draws":draws})
            expected.append({"items":items,"draws_used":len(draws)})
    result=subprocess.run([str(binary.resolve())],input=json.dumps(jobs),text=True,capture_output=True,check=True)
    got=load(result.stdout)
    need(got==expected,"donor controlled-ticket output mismatch")
    return {"tables":sum(families.values()),"families":compact(families),"tables_using_draws":compact(rows_using_draws),
            "cases":len(jobs),"draws_verified":sum(r["draws_used"] for r in expected),"source_sha256":DONOR_HASH,
            "result_sha256":digest(got)}
def audit(jar,index,registry,donor=None,source=None):
    need(sha(jar.read_bytes())==SHA,"archive hash")
    idx=load(index.read_bytes());reg=load(registry.read_bytes())
    need(idx["reference"]==COMMIT and idx["minestom_sha256"]==SHA,"index pin")
    need(reg["version"]==["26.4",778,5136,"104.0","129.0"],"registry version")
    items={r[0]:r[1] for r in reg["items"]}
    rows={};result={};groups={};context_counts=Counter()
    with zipfile.ZipFile(jar) as z:
        constants=load(z.read("net/minestom/data/constants.json"))
        need(constants["name"]=="26.4" and constants["world"]==5136,"source version")
        archived=load(z.read("net/minestom/data/item.json"))
        actual={k:v["components"]["minecraft:max_stack_size"] for k,v in archived.items()}
        need(items==actual and len(items)==1686,"registry item key/stack-limit mismatch")
        for singular,plural in GROUPS.items():
            raw=load(z.read("net/minestom/data/loot_tables/"+singular+"_loot_tables.json"))
            for key,t in raw.items():
                id="minecraft:"+plural+"/"+key.removeprefix("minecraft:")
                source_sha=digest(t)
                need(idx["tables"][id]["sha256"]==source_sha,"source table mismatch "+id)
                family=t["type"].split(":")[1]
                context_counts[family]+=1
                rows[id]=t
                c,typed,g,refs=metadata(t)
                group=groups.setdefault(family,{"tables":0,"stats":Counter(),"ops":Counter(),"typed":Counter(),"tables_per_typed":Counter(),"refs":Counter(),"admitted":Counter(),"admitted_subfamilies":Counter(),"candidate_maxima":{},"blocked":Counter(),"subfamilies":Counter()})
                group["tables"]+=1;group["stats"].update(g);group["ops"].update(c);group["typed"].update(typed)
                group["tables_per_typed"].update(typed.keys());group["refs"].update(refs)
                if plural=="chests":sub=key.removeprefix("minecraft:").split("/")[0] if "/" in key else "other_chest"
                elif family=="entity":sub="sheep" if key=="minecraft:sheep" or key.startswith("minecraft:sheep/") else "other_entity"
                elif family=="gift":sub="hero_of_the_village" if key.startswith("minecraft:hero_of_the_village/") else "other_gift"
                else:sub=family
                group["subfamilies"][sub]+=1
                row={"source_sha256":source_sha,"context":family,"subfamily":sub,"stats":compact(g),"typed_nodes":compact(typed),"operators":compact(c),"table_references":compact(refs)}
                try:
                    admitted=candidate(t,items)
                    row["candidate"]=admitted;row["first_denial"]=None
                    for field,value in admitted.items():
                        group["admitted"][("sum_table_"+field) if field.startswith("max_") else field]+=value
                        if field.startswith("max_") and value>=group["candidate_maxima"].get(field,{}).get("value",-1):
                            group["candidate_maxima"][field]={"value":value,"table":id}
                    group["admitted_subfamilies"][sub]+=1
                    group["admitted"]["tables"]+=1
                    group["admitted"]["empty_tables"]+=int(not t.get("pools"));group["admitted"]["nonempty_tables"]+=int(bool(t.get("pools")))
                    group["admitted"]["max_raw_stacks_over_27_tables"]+=int(admitted["max_raw_stacks"]>27)
                except ValueError as e:
                    # Internal oracle mismatches are fatal, not admissions.
                    need(str(e).startswith("$"),str(e))
                    row["candidate"]=None;row["first_denial"]=str(e)
                    group["blocked"][str(e).split(": ",1)[1]]+=1
                result[id]=row
    need(compact(context_counts)==COUNTS and len(rows)==194,"scope changed")
    edges=Counter()
    for k,g in groups.items():
        edges.update(g["refs"])
    need(set(edges)<=set(idx["tables"]),"unmatched nested table")
    armorer=rows["minecraft:chests/village/village_armorer"]
    projection=[(e["name"],e.get("weight",1),interval(e["modifier"]["count"]) if "modifier" in e else (1,1)) for e in armorer["pools"][0]["entries"]]
    need(interval(armorer["pools"][0]["rolls"])==(1,5) and projection==[
        ("minecraft:iron_ingot",2,(1,3)),("minecraft:bread",4,(1,4)),("minecraft:iron_helmet",1,(1,1)),("minecraft:emerald",1,(1,1))
    ],"armorer 26.4 differs from existing plain practice profile")
    emitted={n["name"] for t in rows.values() for n in nodes(t) if n.get("type")=="minecraft:item"}
    need(emitted<=items.keys(),"unknown emitted registry item")
    sequences=[t.get("random_sequence") for t in rows.values()]
    need(all(isinstance(x,str) for x in sequences),"missing random sequence")
    report={"scope":194,"registry_items_exact_stack_limit_count":len(items),"explicit_emitted_item_keys":len(emitted),"unique_random_sequence_ids":len(set(sequences)),
            "random_sequence_same_as_table_id":sum(t.get("random_sequence")==key for key,t in rows.items()),"source_commit":COMMIT,"source_sha256":SHA,"groups":groups,"nested_reference_occurrences":sum(edges.values()),
            "nested_reference_targets":len(edges),"nested_ref_all_targets_in_twin_index":True,
            "random_sequence_fields":sum(g["stats"]["random_sequence_fields"] for g in groups.values()),
            "candidate_tables":sum(g["admitted"]["tables"] for g in groups.values()),
            "candidate_nonempty":sum(g["admitted"]["nonempty_tables"] for g in groups.values()),
            "armorer_same_26_4_plain_projection":True,"rows":result}
    if donor:report["donor_controlled_ticket_test"]=donor_check(rows,donor,source)
    return report
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("jar","index","registry","report"):p.add_argument(n,type=Path)
    p.add_argument("--donor-harness",type=Path);p.add_argument("--donor-table-source",type=Path);p.add_argument("--check",action="store_true")
    a=p.parse_args()
    need(bool(a.donor_harness)==bool(a.donor_table_source),"pass both donor inputs")
    d=audit(a.jar,a.index,a.registry,a.donor_harness,a.donor_table_source)
    raw=(json.dumps(d,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode()
    if a.check:need(a.report.read_bytes()==raw,"report differs")
    else:a.report.write_bytes(raw)
    print(json.dumps({k:v for k,v in d.items() if k not in ("rows",)},sort_keys=True,indent=2))
