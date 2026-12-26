"""Project factual effect-free edible components from exact 26.4 summary.
Source https://github.com/misode/mcmeta/blob/88c34457d51e355d4539d2aec79e4ba508cda173/item_components/data.json
No raw summary asset is included in Atomic.
"""
import hashlib, json, pathlib, sys
SOURCE="71396de279ed78699bbbcc41483ae9aadefc3e0cad607666ce96fdd7dafc74e3"
raw=pathlib.Path(sys.argv[1]).read_bytes()
assert hashlib.sha256(raw).hexdigest()==SOURCE
data=json.loads(raw)
registry=json.loads(pathlib.Path(sys.argv[2]).read_bytes())
items={r[0]:r[1] for r in registry['items']}
rows=[]
for name, x in sorted(data.items()):
    f=x.get("minecraft:food")
    c=x.get("minecraft:consumable")
    r=x.get("minecraft:use_remainder")
    if not f or not c: continue
    # Only simple foods without effects, drink timing, always-edible special
    # behavior or stacked remainder. Do not flatten suspicious stew/effects.
    if set(f)!={"nutrition","saturation"}: continue
    if set(c)-{"sound","consume_seconds"} or c.get("sound")!="minecraft:entity.generic.eat": continue
    stack=x["minecraft:max_stack_size"]
    if r is not None and (set(r)!={"id"} or stack!=1): continue
    assert items["minecraft:"+name]==stack
    if r is not None: assert r["id"] in items
    rows.append(["minecraft:"+name,f["nutrition"],f["saturation"],c.get("consume_seconds",1.6),stack,r["id"] if r else None])
out={"version":"26.4","source_sha256":SOURCE,"rows":rows}
pathlib.Path(sys.argv[3]).write_text(json.dumps(out,separators=(",",":"))+"\n")
print(len(rows),"plain foods")
