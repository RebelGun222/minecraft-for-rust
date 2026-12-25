"""Independent 26.4 loot outcome reference: read original source predicates and the explicit Minestom state map, never Atomic IR expressions."""
from pathlib import Path
import argparse, hashlib, json, zipfile

ARCHIVE = 'e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb'
INDEX = '4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d'
SILK = '83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5'
SKIP = object()  # condition failure is not a successful empty alternative
def sha(data):
    return hashlib.sha256(data).hexdigest()
def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
def check(x,msg):
    if not x: raise ValueError(msg)
def condition(test,key,state):
    if test is None or test == {'type':'minecraft:survives_explosion'}:
        return True  # no explosion in this corpus
    if test == 'minecraft:tool/can_silk_touch':
        return False  # authenticated enchantment predicate and empty/no-components item
    if isinstance(test,dict) and set(test)=={'type','blocks','state'} and test['type']=='minecraft:match_block':
        return test['blocks']==key and all(state[k]==v for k,v in test['state'].items())
    raise ValueError(f'unknown condition in {key}: {test}')
def resolve_entry(e,key,state):
    if not condition(e.get('condition'),key,state): return SKIP
    tag=e['type'].removeprefix('minecraft:')
    if tag=='empty': return ('-',0)
    if tag=='alternatives':
        for child in e['children']:
            x=resolve_entry(child,key,state)
            if x is not SKIP: return x
        return SKIP
    check(tag=='item','unexpected entry: '+tag)
    count=1
    for m in e.get('modifier',[]):
        if not condition(m.get('condition'),key,state): continue
        if m['type']=='minecraft:explosion_decay': continue
        if m=={'type':'minecraft:apply_bonus','enchantment':'minecraft:fortune','formula':'minecraft:ore_drops'}: continue
        # Exact ore_drops at confirmed plain Fortune 0 is identity with no RNG;
        # do not treat any other bonus formula as deterministic.
        check(m['type']=='minecraft:set_count' and type(m['count']) is int,'unexpected number provider/function')
        count=m['count']
    return (e['name'],count) if count else ('-',0)
def reference(t,key,state):
    choices=[]
    for p in t.get('pools',[]):
        check(type(p['rolls']) is int and p['rolls']==1 and len(p['entries'])==1,'stochastic/multiple roll outside declared scope')
        if condition(p.get('condition'),key,state):
            x=resolve_entry(p['entries'][0],key,state)
            if x is not SKIP and x[1]: choices.append(x)
    check(len(choices)<=1,'multiple actual winners in singleton fixture')
    return choices[0] if choices else ('-',0)
def build(archive,index,programs):
    check(sha(archive.read_bytes())==ARCHIVE and sha(index.read_bytes())==INDEX,'unapproved source identity')
    idx=json.loads(index.read_bytes())
    # Admission only: our operator tree and expected results are never read.
    admitted=[row[0] for row in json.loads(programs.read_bytes())['rows']]
    check(len(admitted)==len(set(admitted))==1039,'bad admission rows')
    h=hashlib.sha256(); groups={}; outputs={}; records={}; old=0; count_tables=0
    with zipfile.ZipFile(archive) as z:
        def data(f): return json.loads(z.read('net/minestom/data/'+f+'.json'))
        blocks=data('block'); tables=data('loot_tables/block_loot_tables')
        check(sha(canonical(data('predicate')['minecraft:tool/can_silk_touch']))==SILK,'wrong predicate')
        for key in admitted:
            src=tables[key]; count_tables+=1
            row=idx['tables']['minecraft:blocks/'+key.split(':',1)[1]]
            check(sha(canonical(src))==row['sha256'],'source mismatch '+key)
            for raw,b in blocks[key]['states'].items():
                check(raw.startswith('[') and raw.endswith(']'),'bad explicit state')
                state=dict(x.split('=',1) for x in raw[1:-1].split(',') if x)
                state_id=b['stateId']; check(state_id not in records,'duplicate state id')
                item,n=reference(src,key,state)
                records[state_id]=(key,item,n)
                old+=int(row['mode'] is not None)
                outputs[item]=outputs.get(item,0)+1
        check(len(blocks)==1311 and sum(map(lambda b:len(b['states']),blocks.values()))==37840,'wrong registry size')
    for id_,(key,item,n) in sorted(records.items()):
        line=f'{id_}\t{key}\t{item}\t{n}\n'.encode('ascii')
        h.update(line)
        g=groups.setdefault(id_//256,[hashlib.sha256(),0])
        g[0].update(line);g[1]+=1
    return dict(version='26.4',scope='ordinary non-explosion; known plain tool; harvest preconfirmed eligible',archive_sha256=ARCHIVE,index_sha256=INDEX,tables=count_tables,states=len(records),old_states=old,new_states=len(records)-old,empty_states=outputs.get('-',0),distinct_nonempty_items=len(outputs)-int('-' in outputs),sha256=h.hexdigest(),groups=[[g,n,d.hexdigest()] for g,(d,n) in sorted(groups.items())])
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('archive','index','programs'):p.add_argument(n,type=Path)
    p.add_argument('--verify',type=Path);a=p.parse_args()
    facts=build(a.archive,a.index,a.programs)
    if a.verify:
        check(json.loads(a.verify.read_text())==facts,'different oracle result')
        print({k:v for k,v in facts.items() if k!='groups'})
    else: print(json.dumps(facts,indent=2))
