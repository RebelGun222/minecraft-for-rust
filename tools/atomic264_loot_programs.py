"""Generate deterministic plain ordinary block loot bytecode facts from already dual-checked 26.4 rows; no raw loot tables shipped."""
import argparse, hashlib, json, zipfile, collections
from pathlib import Path
from atomic264_loot import digest
SILK_HASH='83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5'
class Denied(ValueError): pass
def check(ok,reason):
    if not ok: raise Denied(reason)
def fields(d,required,allowed=()):
    check(isinstance(d,dict) and set(required)<=d.keys()<=set(required)|set(allowed),'unknown/missing fields')
def optional_condition(v,key,domains):
    check("condition" not in v or v["condition"] is not None, "null condition")
    return condition(v.get("condition"),key,domains)
def condition(v,key,domains):
    if v is None:return {'op':'always'}
    if v=='minecraft:tool/can_silk_touch':return {'op':'silk_touch'}
    check(isinstance(v,dict),'unknown predicate ref')
    if v=={'type':'minecraft:survives_explosion'}:return {'op':'survives_explosion'}
    fields(v,('type','blocks','state'))
    check(v['type']=='minecraft:match_block' and v['blocks']==key,'unsupported condition')
    check(isinstance(v['state'],dict) and bool(v['state']),'invalid state test')
    check(all(isinstance(x,str) and x in domains.get(k,[]) for k,x in v['state'].items()),'unknown state property/value')
    return {'op':'state','properties':sorted(v['state'].items())}
def compile_modifiers(v,key,domains,item_limit):
    check(isinstance(v,list) and len(v)<=4,'unsupported modifier list')
    mods=[]
    for f in v:
        if f=={'type':'minecraft:explosion_decay'}:mods.append({'op':'explosion_decay'});continue
        # Only the exact ore_drops formula, known plain Fortune level zero.
        # Uniform and binomial may consume draws even at level zero.
        if f=={'type':'minecraft:apply_bonus','enchantment':'minecraft:fortune','formula':'minecraft:ore_drops'}:
            mods.append({'op':'fortune_ore_drops_plain'});continue
        fields(f,('type','count'),('condition',))
        check(f['type']=='minecraft:set_count' and type(f['count']) is int and 0<=f['count']<=item_limit,'unsupported count modifier')
        mods.append({'op':'set_count','count':f['count'],'test':optional_condition(f,key,domains)})
    return mods
def entry(v,key,domains,items,depth=0):
    check(depth<=4,'entry nesting budget')
    fields(v,('type',),('condition','modifier','name','children'))
    cond=optional_condition(v,key,domains)
    typ=v['type']
    if typ=='minecraft:item':
        fields(v,('type','name'),('condition','modifier'))
        item=v['name'];check(isinstance(item,str) and item in items and item!='minecraft:air','unknown item')
        return dict(test=cond,kind={'op':'item','item':item,'modifiers':compile_modifiers(v.get('modifier',[]),key,domains,items[item])})
    if typ=='minecraft:empty':
        fields(v,('type',),('condition',))
        return dict(test=cond,kind={'op':'empty'})
    if typ=='minecraft:alternatives':
        fields(v,('type','children'),('condition',))
        kids=v['children'];check(isinstance(kids,list) and 1<=len(kids)<=8,'invalid children')
        return dict(test=cond,kind={'op':'alternatives','children':[entry(x,key,domains,items,depth+1) for x in kids]})
    raise Denied('unsupported entry')
def compile_table(t,key,domains,items):
    fields(t,('type','random_sequence'),('pools',))
    check(t['type']=='minecraft:block' and t['random_sequence']=='minecraft:blocks/'+key.removeprefix('minecraft:'),'wrong context/sequence')
    pools=t.get('pools',[])
    check(isinstance(pools,list) and len(pools)<=1,'not zero/one deterministic pool')
    if not pools:return None
    p=pools[0];fields(p,('entries','rolls'),('condition',))
    check(type(p['rolls']) is int and p['rolls']==1 and isinstance(p['entries'],list) and len(p['entries'])==1,'not one deterministic roll/entry')
    return dict(test=optional_condition(p,key,domains),entry=entry(p['entries'][0],key,domains,items))
def build(archive,index,registry):
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==index['minestom_sha256']
    assert registry['version'][0]=='26.4' and registry['states']==37840
    assert index['version']=='26.4' and index['reference']=='7161196877ca83314bf2ebf209f4def73fe0456f'
    domains={r[0]:dict(r[3]) for r in registry['blocks']};items={r[0]:r[1] for r in registry['items']}
    rows=[];denied=[];modes=collections.Counter()
    with zipfile.ZipFile(archive) as z:
        def data(name):return json.loads(z.read('net/minestom/data/'+name+'.json'))
        assert digest(data('predicate')['minecraft:tool/can_silk_touch'])==SILK_HASH
        source=data('loot_tables/block_loot_tables')
        for key,t in sorted(source.items()):
            idx=index['tables']['minecraft:blocks/'+key.removeprefix('minecraft:')]
            assert digest(t)==idx['sha256']
            try:
                check(key in domains,'unknown block')
                program=compile_table(t,key,domains[key],items)
                rows.append([key,idx['sha256'],program])
                modes[idx['mode'] or 'new']+=1
            except Denied as e:denied.append([key,str(e)])
    assert len(rows)+len(denied)==1226
    return {'version':'26.4','silk_sha256':SILK_HASH,'rows':rows},denied,modes
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('archive','index','registry','output','deny'):p.add_argument(name,type=Path)
    a=p.parse_args()
    assert hashlib.sha256(a.registry.read_bytes()).hexdigest()=="f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5"
    assert hashlib.sha256(a.index.read_bytes()).hexdigest()=="4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d"
    rows,deny,counts=build(a.archive,json.loads(a.index.read_bytes()),json.loads(a.registry.read_bytes()))
    a.output.write_text(json.dumps(rows,sort_keys=True,separators=(',',':'))+'\n')
    a.deny.write_text('block\treason\n'+''.join(k+'\t'+why+'\n' for k,why in deny))
    print(len(rows['rows']),len(deny),dict(counts))
