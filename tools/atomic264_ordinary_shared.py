"""Independent 99-cube admission matrix from pinned registry, explicit Minestom facts and existing authored surface groups."""
import argparse,collections,hashlib,json,re,zipfile
from pathlib import Path
from atomic264_loot import digest
HASHES={'registry-26.4':'f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5',
'block-shapes-26.4':'5bc16049502231ccd506f635f52114c37335dc8ece1aede0e059f7280775a972',
'harvest-26.4':'e1cbba1d89a7bf17120e2af5cc1236e0445092d17a471f6a981baed406f252db',
'loot-index-26.4':'4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d',
'shared-cubes-26.3':'908797a8f1de68a9b594dcedc13ac2c0294fc7f7ee6b35badb5f8c522516d363',
'creative-masonry-26.4':'5b778c2e427b3fd869dadb2260568659339779ee00348013dccea68d086ea5df'}
ARCHIVE='e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb'
INSTRUMENT_BLOB='cf8911453cb00f40b4b558fa42eee2615861ae18'
OLD={'minecraft:stone_bricks','minecraft:chiseled_stone_bricks','minecraft:cracked_stone_bricks'}
def require(ok,why):
    if not ok:raise ValueError(why)
def build(assets,archive,instrument):
    def data(n):
        p=assets/(n+'.json');raw=p.read_bytes()
        require(hashlib.sha256(raw).hexdigest()==HASHES[n],'unpinned '+n)
        return json.loads(raw)
    r=data('registry-26.4');s=data('block-shapes-26.4');h=data('harvest-26.4');l=data('loot-index-26.4')
    masonry=data('creative-masonry-26.4');base=data('shared-cubes-26.3')
    require(hashlib.sha256(archive.read_bytes()).hexdigest()==ARCHIVE,'wrong archive')
    raw=instrument.read_bytes();require(hashlib.sha1(f'blob {len(raw)}\0'.encode()+raw).hexdigest()==INSTRUMENT_BLOB,'wrong Go instrument source blob')
    text=raw.decode()
    names=re.search(r'var instrumentNames = \[\.\.\.\]string\{([^}]+)\}',text)
    inds=re.search(r'var blockInstruments = \[\.\.\.\]uint8\{([^}]+)\}',text)
    require(names and inds,'missing instrument facts')
    names=re.findall(r'"([^"]+)"',names[1]);inds=[int(x) for x in re.findall(r'\d+',inds[1])]
    require(len(inds)==1311 and all(i<len(names) for i in inds),'incomplete instrument map')
    blockids={x[0]:i for i,x in enumerate(r['blocks'])};itemids={x[0]:i for i,x in enumerate(r['items'])}
    rows=[(x['java_key'],x['family'],False) for x in base['blocks']]
    for family in ('planks','stone_bricks','wool'):
        for i in r['item_tags']['minecraft:'+family]:
            key=r['items'][i][0]
            if key=='minecraft:oak_planks':continue
            require(blockids[key] in r['block_tags']['minecraft:'+family],'tag mismatch '+key)
            rows.append((key,family,True))
    rows.extend((x['java'],x['family'],True) for x in masonry['rows'])
    require(len(rows)==len({x[0] for x in rows})==99,'wrong creative coverage')
    state_patterns=[]
    for end,pat in s['end_runs']:state_patterns.extend([pat]*(end-len(state_patterns)))
    require(len(state_patterns)==37840,'wrong shape state count')
    report=[];admitted=[]
    with zipfile.ZipFile(archive) as z:
        def local(n):return json.loads(z.read('net/minestom/data/'+n+'.json'))
        blocks=local('block');items=local('item');loot=local('loot_tables/block_loot_tables')
        for key,family,art in sorted(rows):
            bid=blockids[key];iid=itemids[key];b=r['blocks'][bid];i=r['items'][iid];sid=b[2];p=s['patterns'][state_patterns[sid]];props=s['blocks'][bid]
            source=blocks[key];it=items[key];index=l['tables']['minecraft:blocks/'+key[10:]]
            require(digest(loot[key])==index['sha256'],'loot mismatch '+key)
            require(source['id']==bid and source['defaultStateId']==sid and set(source['states'])=={'[]'} and source['states']['[]']['stateId']==sid and source['correspondingItem']==key and it['id']==iid and it['correspondingBlock']==key,'direct block/item mismatch '+key)
            require(type(source['flammable']) is bool and type(source['soundType']) is str,'missing explicit physical context '+key)
            reasons=[]
            if not art:reasons.append('no distinct bundled surface; only generic fallback')
            if b[3] or i[1:]!=[64,0,None] or props[4]!=key or props[5] or props[2]!=0.6:reasons.append('identity/item/offset')
            if not all(s['boxes'][p[c]]==[[0,0,0,1,1,1]] for c in (0,1,3)) or p[5]&15!=3 or s['boxes'][p[2]]:reasons.append('shape')
            if h['blocks'].get(key)!=[source['hardness'],source['requiresTool']] or props[:2]!=[source['hardness'],source['explosionResistance']] or props[3]!=source['requiresTool']:reasons.append('harvest disagreement')
            if index['mode']!='self_one':reasons.append('loot not self-one')
            mineable=[family for family in ('axe','hoe','pickaxe','shovel') if bid in r['block_tags']['minecraft:mineable/'+family]]
            shear=[tag.split(':')[1] for tag,ids in r['block_tags'].items() if 'shears_' in tag and bid in ids]
            row={'java':key,'block':bid,'state':sid,'item':iid,'requires_tool':source['requiresTool'],'flammable':source['flammable'],'instrument':names[inds[bid]]}
            if not reasons:admitted.append(row)
            report.append([key,family,str(bid),str(sid),str(iid),str(source['requiresTool']).lower(),str(source['flammable']).lower(),source['soundType'],names[inds[bid]],','.join(mineable),','.join(shear),'original-swatch' if art else 'generic-gray-placeholder',index['sha256'],'v12-legacy' if key in OLD else ('v13-admit' if not reasons else 'deny'),'; '.join(reasons) or 'dry plain context only; no fire/note interactions','existing route; not new' if key in OLD else 'not certified from fresh world'])
    require(len(admitted)==66 and len(report)==99,'changed bounded admission')
    return {'version':'26.4','rows':admitted},report
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('assets','archive','instrument','out','matrix'):p.add_argument(n,type=Path)
    a=p.parse_args();out,report=build(a.assets,a.archive,a.instrument)
    a.out.write_text(json.dumps(out,sort_keys=True,separators=(',',':'))+'\n')
    a.matrix.write_text('java\tfamily\tblock_id\tstate_id\titem_id\trequires_tool\tflammable\tsound_type\tnote_instrument_data_only\tmineable_tags\tshears_tags\tsurface\tloot_sha256\tadmission\treason\tfresh_world\n'+''.join('\t'.join(x)+'\n' for x in report))
    print(len(out['rows']),collections.Counter(x[13] for x in report),collections.Counter(x[6] for x in report if x[13]!='deny'))
