#!/usr/bin/env python3
"""Read-only, one-source audit of 53 unmatched 26.4 loot metadata rows."""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import zipfile

COMMIT="7161196877ca83314bf2ebf209f4def73fe0456f"
JAR_SHA="e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb"
PREFIX="data/minecraft/loot_table/"
MIN_PREFIX="net/minestom/data/"
TWIN={"blocks":"block","entities":"entity","chests":"chest","gameplay":"gameplay"}
EXPECTED={"archaeology":6,"barrels":1,"brush":1,"carve":1,"charged_creeper":6,"dispensers":3,"equipment":3,"harvest":3,"pots":1,"shearing":22,"spawners":5,"till":1}
def require(test,why):
    if not test: raise ValueError(why)
def sha(raw): return hashlib.sha256(raw).hexdigest()
def pairs(values):
    out={}
    for k,v in values:
        require(k not in out,f"duplicate JSON key {k}")
        out[k]=v
    return out
def load(raw):return json.loads(raw,object_pairs_hook=pairs)
def canonical(v):return sha(json.dumps(v,sort_keys=True,separators=(",",":"),allow_nan=False).encode())
def no_sequence(v):return canonical({k:x for k,x in v.items() if k!="random_sequence"})
def walk(v):
    yield v
    if isinstance(v,dict):
        for k,x in v.items():
            yield k
            yield from walk(x)
    elif isinstance(v,list):
        for x in v: yield from walk(x)
def compact(c):return dict(sorted(c.items()))
def audit(jar,reference,index):
    require(sha(jar.read_bytes())==JAR_SHA,"wrong Minestom archive")
    def git(*args):return subprocess.check_output(["git","-C",str(reference),*args])
    require(git("cat-file","-t",COMMIT).decode().strip()=="commit","missing mcmeta commit")
    old=load(index.read_bytes())
    require(old["reference"]==COMMIT and old["minestom_sha256"]==JAR_SHA and old["uncompared_mcmeta_groups"]==EXPECTED,"wrong twin index")
    raw_paths=git("ls-tree","-r",COMMIT,PREFIX).decode().splitlines()
    source_rows={}
    all_keys=set()
    for line in raw_paths:
        fields,path=line.split("\t",1)
        mode,kind,blob=fields.split()
        require(kind=="blob" and mode=="100644" and path.endswith(".json"),"unexpected pinned loot path")
        relative=path[len(PREFIX):-5]
        key="minecraft:"+relative
        all_keys.add(key)
        group,tail=relative.split("/",1)
        if group in TWIN: continue
        data=git("cat-file","blob",blob)
        require(hashlib.sha1(b"blob "+str(len(data)).encode()+b"\x00"+data).hexdigest()==blob,"git blob digest mismatch")
        t=load(data)
        types=Counter(n["type"] for n in walk(t) if isinstance(n,dict) and isinstance(n.get("type"),str))
        refs=Counter(n["value"] for n in walk(t) if isinstance(n,dict) and n.get("type")=="minecraft:loot_table" and isinstance(n.get("value"),str))
        source_rows[key]={"group":group,"tail":"minecraft:"+tail,"git_blob":blob,"raw_sha256":sha(data),
                          "canonical_sha256":canonical(t),"no_sequence_sha256":no_sequence(t),
                          "context":t["type"],"pools":len(t.get("pools",[])),"typed_nodes":compact(types),"table_refs":compact(refs)}
    require(len(all_keys)==1473 and len(source_rows)==53 and compact(Counter(r["group"] for r in source_rows.values()))==EXPECTED,"upstream scope changed")
    for row in source_rows.values():require(set(row["table_refs"])<=all_keys,"unresolved source table reference")
    archive_rows={}; aliases=defaultdict(list); by_sha=defaultdict(list); by_body=defaultdict(list)
    mentions=defaultdict(Counter)
    shapes=Counter(); other_shapes=[]
    with zipfile.ZipFile(jar) as z:
        names=z.namelist()
        require(len(names)==len(set(names)),"duplicate archive entry")
        constants=load(z.read(MIN_PREFIX+"constants.json"))
        require((constants["name"],constants["protocol"],constants["world"],constants["resourcepack"],constants["datapack"])==("26.4",778,5136,"104.0","129.0"),"wrong 26.4 constants")
        members=sorted(n for n in names if n.startswith(MIN_PREFIX) and n.endswith(".json"))
        expected_tables={MIN_PREFIX+"loot_tables/"+kind+"_loot_tables.json":group for group,kind in TWIN.items()}
        for name in members:
            data=load(z.read(name))
            group=expected_tables.get(name)
            if group:
                for short,value in data.items():
                    key="minecraft:"+group+"/"+short.removeprefix("minecraft:")
                    d=canonical(value)
                    require(old["tables"][key]["sha256"]==d,"twin source hash mismatch "+key)
                    archive_rows[key]=value
                    aliases[short].append(key);by_sha[d].append(key);by_body[no_sequence(value)].append(key)
            # All JSON data members scanned, not class bytecode, images, sound or audio;
            # only key strings and candidate loot-shaped dictionaries are counted.
            for node in walk(data):
                if isinstance(node,str) and node in source_rows:
                    mentions[node][name]+=1
                if isinstance(node,dict) and isinstance(node.get("type"),str) and isinstance(node.get("pools"),list):
                    shapes[name]+=1
                    if not group:
                        other_shapes.append((name,canonical(node)))
        require(len(archive_rows)==1420 and set(archive_rows)==set(old["tables"]),"twin source keys changed")
    for key,row in source_rows.items():
        row["archive_exact_full_id"]=(key in archive_rows or key in aliases)
        row["archive_same_suffix"]=[{"key":k,"context":archive_rows[k]["type"],"sha256":canonical(archive_rows[k])}
                                     for k in sorted(aliases[row["tail"]])]
        row["archive_exact_body_other_id"]=sorted(by_sha[row["canonical_sha256"]])
        row["archive_body_ignoring_sequence"]=sorted(by_body[row["no_sequence_sha256"]])
        row["archive_full_id_mentions"]=compact(mentions[key])
        row["archive_other_candidate_body_match"]=[n for n,d in other_shapes if d==row["canonical_sha256"]]
        row["status"]="summary_only_unverified"
    return {"mcmeta_commit":COMMIT,"minestom_archive_sha256":JAR_SHA,"primary_version":constants,
            "all_mcmeta_loot_tables":len(all_keys),"previous_twin_scope":len(archive_rows),
            "json_archive_members_scanned":len(members),"archive_loot_shaped_dicts_per_member":compact(shapes),
            "other_archive_candidate_count":len(other_shapes),"groups":EXPECTED,
            "full_id_matches":sum(r["archive_exact_full_id"] for r in source_rows.values()),
            "suffix_collision_rows":sum(bool(r["archive_same_suffix"]) for r in source_rows.values()),
            "exact_body_other_id_rows":sum(bool(r["archive_exact_body_other_id"]) for r in source_rows.values()),
            "ignoring_sequence_body_rows":sum(bool(r["archive_body_ignoring_sequence"]) for r in source_rows.values()),
            "full_id_mention_rows":sum(bool(r["archive_full_id_mentions"]) for r in source_rows.values()),
            "other_candidate_match_rows":sum(bool(r["archive_other_candidate_body_match"]) for r in source_rows.values()),
            "verified_additional":0,"rows":source_rows}
def tsv(report):
    import io
    buf=io.StringIO(newline="")
    cols=["key","group","context","pools","git_blob","raw_sha256","canonical_sha256","typed_nodes","table_refs",
          "archive_exact_full_id","archive_same_suffix","archive_exact_body_other_id","archive_body_ignoring_sequence","archive_full_id_mentions","archive_other_candidate_body_match","status"]
    writer=csv.DictWriter(buf,fieldnames=cols,delimiter="\t",lineterminator="\n",extrasaction="ignore")
    writer.writeheader()
    for key,r in sorted(report["rows"].items()):
        row={k:(json.dumps(v,sort_keys=True,separators=(",",":")) if isinstance(v,(dict,list)) else v) for k,v in r.items()}
        writer.writerow({"key":key,**row})
    return buf.getvalue()
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for name in ("jar","reference","index","output"):p.add_argument(name,type=Path)
    p.add_argument("--check",action="store_true")
    a=p.parse_args()
    report=audit(a.jar,a.reference,a.index)
    outputs={"summary.json":(json.dumps(report,sort_keys=True,indent=2)+"\n"),"loot-gap53.tsv":tsv(report)}
    for name,content in outputs.items():
        out=a.output/name
        if a.check:require(out.read_bytes()==content.encode(),"report changed "+name)
        else:out.write_bytes(content.encode())
    print(json.dumps({k:v for k,v in report.items() if k!="rows"},sort_keys=True,indent=2))
