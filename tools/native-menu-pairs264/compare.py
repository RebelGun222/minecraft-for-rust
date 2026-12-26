#!/usr/bin/env python3
"""Compare existing native menu and earned-armor receipts, never Java or PNG pixels.

No game launch, network, archive extraction, or inferred controls. A PNG receipt
requires the named archive member and matching IHDR dimensions. Renderer-only
armor receipts remain RAW, with no synthetic screenshot association.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
import re
from pathlib import Path
import struct
import zipfile

PNG = b"\x89PNG\r\n\x1a\n"
MENU_SOURCES = (
    ("menu-outcomes.json", "frames", ""),
    ("container-receipts.json", "frames", ""),
    ("creative-view-bobbing/creative-view-bobbing-outcomes.json", "menu_frames", "creative-view-bobbing/"),
    ("creative-view-bobbing/container-receipts.json", "frames", "creative-view-bobbing/"),
)


def sha256(path):
    h=hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024*1024), b""):
            h.update(block)
    return h.hexdigest()


def differences(a,b,path="$"):
    """Exact values and list order, including extra fields and type differences."""
    if type(a) is not type(b):
        return [{"path":path,"linux":a,"windows":b,"reason":"type"}]
    if isinstance(a,dict):
        out=[]
        for k in sorted(set(a)|set(b)):
            if k not in a or k not in b:
                out.append({"path":path+"."+k,"linux":a.get(k),"windows":b.get(k),"reason":"missing key"})
            else:
                out.extend(differences(a[k],b[k],path+"."+k))
        return out
    if isinstance(a,list):
        out=[]
        if len(a)!=len(b):
            out.append({"path":path+".length","linux":len(a),"windows":len(b),"reason":"length"})
        for i,(x,y) in enumerate(zip(a,b)):
            out.extend(differences(x,y,f"{path}[{i}]"))
        return out
    return [] if a==b else [{"path":path,"linux":a,"windows":b,"reason":"value"}]


def validate_receipt(r):
    if not isinstance(r.get("screen"),str) or r.get("language") not in ("ru","en"):
        raise ValueError("missing screen or valid language")
    if not isinstance(r.get("context"),dict):
        raise ValueError("missing context")
    if len(r.get("size",[]))!=2 or any(not isinstance(x,(int,float)) or not math.isfinite(x) or x<=0 for x in r["size"]):
        raise ValueError("invalid receipt size")
    ids=[]
    for c in r["controls"]:
        ids.append(c["id"])
        if not isinstance(c["id"],str) or not isinstance(c["label"],str) or not isinstance(c["enabled"],bool) or not isinstance(c["selected"],bool):
            raise ValueError("invalid control metadata")
        box=c["rect"]
        if len(box)!=4 or any(not isinstance(x,(int,float)) or not math.isfinite(x) for x in box) or min(box[2:])<=0:
            raise ValueError("invalid control geometry")
    if len(ids)!=len(set(ids)):
        raise ValueError("duplicate literal ID in receipt")
    if "slot_count" in r and r["slot_count"]!=len(ids):
        raise ValueError("incorrect declared slot_count")


def archive_names(z):
    names=z.namelist()
    if len(names)!=len(set(names)):
        raise ValueError("duplicate ZIP member names")
    return set(names)


def read_json(z,name):
    # Duplicate JSON keys can conceal mismatched metadata.
    def unique(pairs):
        d={}
        for k,v in pairs:
            if k in d:
                raise ValueError("duplicate JSON key "+k)
            d[k]=v
        return d
    return json.loads(z.read(name),object_pairs_hook=unique)


def validate_png(z,name,size):
    with z.open(name) as f:
        header=f.read(24)
    if len(header)!=24 or header[:8]!=PNG or header[8:16]!=b"\x00\x00\x00\rIHDR":
        raise ValueError("missing valid PNG IHDR: "+name)
    if tuple(size)!=struct.unpack(">II",header[16:24]):
        raise ValueError("PNG dimensions disagree with receipt: "+name)


def menu_receipts(path):
    frames={}
    with zipfile.ZipFile(path) as z:
        names=archive_names(z)
        sources={f:read_json(z,f) for f,_,_ in MENU_SOURCES}
        # Outcomes duplicate container records. Check the aliases rather than
        # counting them again or allowing aliases to contradict native receipts.
        for parent,container in ((MENU_SOURCES[0][0],MENU_SOURCES[1][0]),(MENU_SOURCES[2][0],MENU_SOURCES[3][0])):
            if differences(sources[parent]["container_frames"],sources[container]["frames"]):
                raise ValueError("duplicate container record disagrees: "+parent)
        for source,key,prefix in MENU_SOURCES:
            for r in sources[source][key]:
                validate_receipt(r)
                name=prefix+r["frame"]
                if name in frames or name not in names:
                    raise ValueError("duplicate or missing receipt PNG "+name)
                validate_png(z,name,r["size"])
                frames[name]=r
    return frames


def raw_armor_receipts(path):
    frames={}
    with zipfile.ZipFile(path) as z:
        archive_names(z)
        data=read_json(z,"container-receipts.json")
        seen=Counter()
        for r in data["observed_render_receipts"]:
            validate_receipt(r)
            if r.get("frame"):
                raise ValueError("RAW receipt unexpectedly claims a PNG")
            screen=r["screen"]
            i=seen[screen];seen[screen]+=1
            # Per-screen ordinal preserves repeated observations, never merges
            # different states or drops a differing language/context.
            frames[f"{screen}#{i}"]=r
    return frames


def stats(frames):
    return {
        "receipts":len(frames),
        "screens":sorted({r["screen"] for r in frames.values()}),
        "control_instances":sum(len(r["controls"]) for r in frames.values()),
        "literal_screen_id_pairs":len({(r["screen"],c["id"]) for r in frames.values() for c in r["controls"]}),
        "per_screen":dict(sorted(Counter(r["screen"] for r in frames.values()).items())),
    }


def compare_pair(left,right,required=()):
    common=sorted(left.keys() & right.keys())
    l_only=sorted(left.keys()-right.keys())
    r_only=sorted(right.keys()-left.keys())
    mismatched={k:differences(left[k],right[k]) for k in common}
    mismatched={k:v for k,v in mismatched.items() if v}
    absent={os:sorted(set(required)-{r["screen"] for r in frames.values()})
            for os,frames in (("Linux",left),("Windows",right))}
    return {
        "linux":stats(left), "windows":stats(right),
        "paired_receipts":len(common), "identical_receipts":len(common)-len(mismatched),
        "only_linux":l_only,"only_windows":r_only,"mismatched_receipts":mismatched,
        "required_screens_missing":absent,
        "equal":bool(common) and not any((l_only,r_only,mismatched,*absent.values()))
    }


def describe_slots(receipt):
    groups={}
    for c in receipt["controls"]:
        group=re.sub(r"\.[0-9]+$", ".N", c["id"])
        g=groups.setdefault(group,{"count":0,"labels":set(),"kinds":set(),"members":[]})
        g["count"]+=1
        g["labels"].add(c["label"])
        g["kinds"].add(c.get("kind","unspecified"))
        g["members"].append({"id":c["id"],"rect":c["rect"]})
    for g in groups.values():
        g["labels"]=sorted(g["labels"])
        g["kinds"]=sorted(g["kinds"])
    return groups


def analyze(menu_linux,menu_windows,armor_linux=None,armor_windows=None):
    def receipt_archive(path):
        return {"file":path.name,"sha256":sha256(path)}
    lmenu,wmenu=menu_receipts(menu_linux),menu_receipts(menu_windows)
    result={
        "scope":"Cross-OS equality of Atomic receipt metadata at actual archived observations; not pixel comparison, not original Java runtime, not full matrix coverage.",
        "menu_png_receipts":compare_pair(lmenu,wmenu),
        "archives":{"menu_linux":receipt_archive(menu_linux),"menu_windows":receipt_archive(menu_windows)},
        "armor_raw_receipts":None,
    }
    if (armor_linux is None)!=(armor_windows is None):
        raise ValueError("both armor archives are required for a RAW comparison")
    if armor_linux is not None:
        larmor,warmor=raw_armor_receipts(armor_linux),raw_armor_receipts(armor_windows)
        result["archives"].update(armor_linux=receipt_archive(armor_linux),armor_windows=receipt_archive(armor_windows))
        raw=compare_pair(larmor,warmor,("workbench","furnace"))
        result["armor_raw_receipts"]=raw
        # The comparison itself is exact. List stable literal IDs and geometry
        # separately so consumers cannot confuse them with normative matrix IDs.
        raw["screens_missing_in_menu"]={
            os:sorted(set(stats(af)["screens"])-set(stats(mf)["screens"]))
            for os,af,mf in (("Linux",larmor,lmenu),("Windows",warmor,wmenu))}
        raw["slot_observations"]={
            os:{k:{"screen":r["screen"],"context":r["context"],"language":r["language"],
                   "slots":len(r["controls"]),"size":r["size"],
                   "declared_families":r.get("family_counts"),"absent_controls":r.get("absent_controls"),
                   "observed_geometry_by_family":describe_slots(r)}
                for k,r in receipts.items()}
            for os,receipts in (("Linux",larmor),("Windows",warmor))}
        result["combined_literal_pairs"]={
            os:len({(r["screen"],c["id"]) for r in (*menu.values(),*armor.values()) for c in r["controls"]})
            for os,menu,armor in (("Linux",lmenu,larmor),("Windows",wmenu,warmor))}
        result["combined_screens"]={
            os:sorted({r["screen"] for r in (*menu.values(),*armor.values())})
            for os,menu,armor in (("Linux",lmenu,larmor),("Windows",wmenu,warmor))}
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--menu-linux",type=Path,required=True)
    p.add_argument("--menu-windows",type=Path,required=True)
    p.add_argument("--armor-linux",type=Path)
    p.add_argument("--armor-windows",type=Path)
    args=p.parse_args()
    result=analyze(args.menu_linux,args.menu_windows,args.armor_linux,args.armor_windows)
    print(json.dumps(result,ensure_ascii=False,indent=2,allow_nan=False))
    if not result["menu_png_receipts"]["equal"] or (result["armor_raw_receipts"] is not None and not result["armor_raw_receipts"]["equal"]):
        raise SystemExit(1)

if __name__=="__main__":
    main()
