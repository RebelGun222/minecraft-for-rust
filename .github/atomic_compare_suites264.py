import json, sys
from pathlib import Path
from atomic_test_binary264 import verify

def compare(receipts,playtest,source,build):
    game=verify(playtest,source,build)
    root=Path(receipts)
    expected={f"proven-{host}-{suite}-{source}/suite-{suite}.json":host
              for host in ["Linux","Windows"] for suite in ["drop-clock","menu","survival"]}
    actual={p.relative_to(root).as_posix():p for p in root.rglob("*") if p.is_file()}
    if set(actual)!=set(expected):raise ValueError("need precisely the six tested input receipts")
    common={}
    for name,host in expected.items():
        r=json.loads(actual[name].read_bytes())
        if not (r["source"]==source and r["host"]==host and r["operation"]=="verify" and r["build"]==build):
            raise ValueError("mixed test receipts")
        chk=(int(r["bytes"]),r["sha256"])
        if common.setdefault(host,chk)!=chk:raise ValueError("different executables between suites on one OS")
    if (game["bytes"],game["sha256"])!=common["Windows"]:raise ValueError("package differs from the three played Windows binaries")
    print(json.dumps(common,sort_keys=True));return common
if __name__=="__main__":compare(*sys.argv[1:])
