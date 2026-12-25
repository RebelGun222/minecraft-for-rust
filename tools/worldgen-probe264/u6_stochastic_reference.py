#!/usr/bin/env python3
"""Same pinned independent U6 reference with copper/lapis passes selected.
Preserve existing v15 baseline verbatim; new source classes append to codes.
"""
import argparse,json,pathlib
from u6_reference import execute,require
import u6_reference as original
original.SELECT=(0,1,2,3,5,6,7)
original.CODES.update({49:15,53:16,23:17,57:18})
original.ORES=original.ORES+(49,53,23,57)
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument("--source-files",type=pathlib.Path,required=True)
    a.add_argument("--cargo",default="cargo")
    a.add_argument("--output",type=pathlib.Path)
    args=a.parse_args()
    result=execute(args.source_files.resolve(),args.cargo,True)
    if args.output:args.output.write_text(json.dumps(result,sort_keys=True,indent=2)+"\n")
    else:require(result==json.loads((pathlib.Path(__file__).parent/"u6_stochastic_expected.json").read_text()),"new independent source masks differ")
    for seed,rows in result["seeds"].items():
        for extent,v in rows.items():
            print(seed,extent,v["admitted_sha256"],{k:n for k,n in v["admitted_counts"].items() if k in ("23:0","49:0","53:0","57:0")})
