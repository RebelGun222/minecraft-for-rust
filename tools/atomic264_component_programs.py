"""Compile exact state-invariant custom-name-only block loot templates; all other component shapes are denied."""
import argparse,hashlib,json,zipfile,collections
from pathlib import Path
from atomic264_loot import digest, first_difference

ARCHIVE="e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb"
INDEX="4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d"
REGISTRY="f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5"
COPY_NAME={'type':'minecraft:copy_components','include':['minecraft:custom_name'],'source':'block_entity'}
SURVIVES={'type':'minecraft:survives_explosion'}
THERMAL={'minecraft:furnace','minecraft:blast_furnace','minecraft:smoker'}
def require(ok,why):
    if not ok: raise ValueError(why)
def walk(x):
    if isinstance(x,dict):
        yield x
        for v in x.values():yield from walk(v)
    elif isinstance(x,list):
        for v in x:yield from walk(v)
def compile_template(key,table):
    for cond in (SURVIVES,None):
        expected={'type':'minecraft:block','random_sequence':'minecraft:blocks/'+key.removeprefix('minecraft:'),
                  'pools':[{'rolls':1,'entries':[{'type':'minecraft:item','name':key,'modifier':COPY_NAME}]}]}
        if cond is not None:expected['pools'][0]['condition']=cond
        if first_difference(table,expected) is None:
            return {'test':{'op':'survives_explosion' if cond else 'always'},
                    'entry':{'test':{'op':'always'},'kind':{'op':'item','item':key,'modifiers':[{'op':'copy_custom_name'}]}}}
    return None
def build(archive,index_path,registry_path):
    for p,h in ((archive,ARCHIVE),(index_path,INDEX),(registry_path,REGISTRY)):
        require(hashlib.sha256(p.read_bytes()).hexdigest()==h,'wrong approved source '+p.name)
    idx=json.loads(index_path.read_bytes());reg=json.loads(registry_path.read_bytes())
    blocks={x[0] for x in reg['blocks']};items={x[0] for x in reg['items']}
    rows=[];matrix=[];signature_counts=collections.Counter()
    with zipfile.ZipFile(archive) as z:
        source=json.loads(z.read('net/minestom/data/loot_tables/block_loot_tables.json'))
        for key,table in sorted(source.items()):
            mods=[v for v in walk(table) if v.get('type')=='minecraft:copy_components']
            if not mods:continue
            require(len(mods)==1,'unexpected repeated copy_components '+key)
            row=idx['tables']['minecraft:blocks/'+key.removeprefix('minecraft:')]
            require(digest(table)==row['sha256'],'source mismatch '+key)
            mod=mods[0];sig=','.join(mod.get('include',[]));signature_counts[sig]+=1
            require(key in blocks,'unknown block '+key)
            program=compile_template(key,table)
            if program is not None:
                require(key in items,'missing item '+key)
                rows.append([key,row['sha256'],program])
            if key in THERMAL:
                require(program is not None,'missing real thermal template')
                status='actual-thermal-route'
            elif program is not None:
                status='data-only-template/no-host'
            elif first_difference(mod,COPY_NAME) is None:
                status='denied-additional-state-or-fields'
            else:
                status='denied-component-schema'
            matrix.append([key,sig,status,row['sha256']])
    require(len(matrix)==71 and len(rows)==26 and len(signature_counts)==6,'unexpected exact family')
    require(sum(x[2]=='actual-thermal-route' for x in matrix)==3,'unexpected thermal count')
    return {'version':'26.4','rows':rows},matrix
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('archive','index','registry','output','matrix'):p.add_argument(n,type=Path)
    a=p.parse_args();asset,matrix=build(a.archive,a.index,a.registry)
    a.output.write_text(json.dumps(asset,sort_keys=True,separators=(',',':'))+'\n')
    a.matrix.write_text('block\tinclude\tadmission\tsource_sha256\n'+''.join('\t'.join(x)+'\n' for x in matrix))
    print(len(matrix),len(asset['rows']),collections.Counter(x[2] for x in matrix))
