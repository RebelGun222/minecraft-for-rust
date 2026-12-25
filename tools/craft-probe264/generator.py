"""Independent raw 26.4 crafting oracle. No Atomic matcher imported.
Bounding-box normalization + horizontal reflection for shaped; bit-mask
perfect matching for shapeless; raw sources, checked hashes, bounded probes.
"""
import argparse,collections,hashlib,itertools,json,random,re,subprocess,zipfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
MC='7161196877ca83314bf2ebf209f4def73fe0456f'
HASH='8b8e879804dff00d045641cb249bf39f394e06bd77e0bae71141d4adcb2d9c72'
INPUTS={'atomic-minestom-data.jar':'e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb',
'go-recipes.go':'d4a883571ced34f9ce362beb03a1cc32160b565efe98a261e65666438d143739',
'go-remainders.go':'fd0c00b3cd1a7a089e5ff0cc59b69a0295307aeed247654ffd7437260925cb2e'}

def need(v,m):
 if not v:raise ValueError(m)

def build(sources,reference):
 for k,h in INPUTS.items():need(hashlib.sha256((sources/k).read_bytes()).hexdigest()==h,'input mismatch '+k)
 def git(*args):return subprocess.check_output(['git','-C',str(reference),*args])
 need(git('rev-parse','HEAD').decode().strip()==MC,'wrong mcmeta commit')
 need(not git('status','--porcelain','--','data/minecraft/recipe').strip(),'modified recipe source')
 z=zipfile.ZipFile(sources/'atomic-minestom-data.jar')
 def data(name):return json.loads(z.read('net/minestom/data/'+name+'.json'))
 c=data('constants');need([c[k] for k in ('name','protocol','world','resourcepack','datapack')]==['26.4',778,5136,'104.0','129.0'],'wrong release')
 items=data('item'); caps={k:v['components']['minecraft:max_stack_size'] for k,v in items.items()}
 tags=data('tags/item')
 cache={}
 def expand(expr,parents=()):
  out=set()
  for v in [expr] if isinstance(expr,str) else expr:
   if v.startswith('#'):
    tag=v[1:];need(tag not in parents and tag in tags,'unknown tag '+tag)
    if tag not in cache:cache[tag]=expand(tags[tag]['values'],(*parents,tag))
    out.update(cache[tag])
   else:need(v in caps and v!='minecraft:air','unknown item '+v);out.add(v)
  return frozenset(out)
 remain={}
 for left,right,k,v in re.findall(r'\s*(\d+):\s*(\d+), // (minecraft:[a-z0-9_]+) -> (minecraft:[a-z0-9_]+)',(sources/'go-remainders.go').read_text()):
  need(items[k]['id']==int(left) and items[v]['id']==int(right) and k not in remain,'remainder ID mismatch')
  remain[k]=v
 need(len(remain)==5,'unexpected remainder roster')
 root=reference/'data/minecraft/recipe'; check=hashlib.sha256();rs={}; pending={}; padded=[]
 for p in sorted(root.rglob('*.json')):
  raw=p.read_bytes();rel=p.relative_to(root).as_posix()
  check.update(rel.encode()+b'\0'+hashlib.sha256(raw).digest())
  d=json.loads(raw); typ=d['type']
  if typ not in ('minecraft:crafting_shaped','minecraft:crafting_shapeless'):continue
  key='minecraft:'+rel.removesuffix('.json')
  if typ.endswith('shaped'):
   pattern=tuple(tuple(None if a==' ' else expand(d['key'][a]) for a in row) for row in d['pattern'])
   occupied=[(i,j) for i,row in enumerate(pattern) for j,v in enumerate(row) if v]
   y0,y1=min(i for i,j in occupied),max(i for i,j in occupied)
   x0,x1=min(j for i,j in occupied),max(j for i,j in occupied)
   if (y0,x0,y1,x1)!=(0,0,len(pattern)-1,len(pattern[0])-1):
    padded.append(key)
    pattern=tuple(row[x0:x1+1] for row in pattern[y0:y1+1])
   parts=tuple(v for row in pattern for v in row if v)
   side=max(len(pattern),len(pattern[0]))
  else:
   parts=tuple(expand(x) for x in d['ingredients']);pattern=None;side=2 if len(parts)<=4 else 3
  result=d['result']
  rule=(pattern,parts,side,(result['id'],result.get('count',1)),result.get('components'))
  (pending if 'components' in result else rs)[key]=rule
 need(check.hexdigest()==HASH,'recipe subtree hash mismatch')
 need(collections.Counter('shaped' if r[0] else 'shapeless' for r in rs.values())=={'shaped':848,'shapeless':358},'supported counts')
 need(len(pending)==17,'component-bearing count')
 # Independent bipartite perfect matching: reachable bitsets, no search budget.
 def oracle(rule,grid,bench):
  pattern,parts,_,_,_=rule;side=3 if bench else 2
  occupied=[(i//3,i%3,v) for i,v in enumerate(grid) if v is not None]
  if len(occupied)!=len(parts) or any(y>=side or x>=side for y,x,_ in occupied):return False
  if pattern:
   miny=min(y for y,x,_ in occupied);minx=min(x for y,x,_ in occupied)
   maxy=max(y for y,x,_ in occupied);maxx=max(x for y,x,_ in occupied)
   if (maxy-miny+1,maxx-minx+1)!=(len(pattern),len(pattern[0])):return False
   actual=tuple(tuple(grid[y*3+x] for x in range(minx,maxx+1)) for y in range(miny,maxy+1))
   def fits(a,b):
    return all((v is None if choice is None else v in choice) for row,expected in zip(a,b) for v,choice in zip(row,expected))
   return fits(actual,pattern) or fits(tuple(row[::-1] for row in actual),pattern)
  names=[v for _,_,v in occupied]; states={0}
  for choice in parts:
   states={used|(1<<i) for used in states for i,k in enumerate(names) if not used&(1<<i) and k in choice}
   if not states:return False
  return (1<<len(parts))-1 in states

 def construct(rule,bench,selected,dy=0,dx=0,mirror=False,permutation=None):
  pattern,parts,_,_,_=rule;side=3 if bench else 2
  out=[None]*9
  if pattern:
   cursor=iter(selected)
   for y,row in enumerate(pattern):
    for x,v in enumerate(row):
     if v:out[(dy+y)*3+dx+(len(row)-1-x if mirror else x)]=next(cursor)
  else:
   cells=[y*3+x for y in range(side) for x in range(side)]
   if permutation:cells=permutation(cells)
   for i,k in zip(cells,selected):out[i]=k
  return tuple(out)
 # One intended case per distinct physical grid, no falsely counted duplicate.
 cases={}
 provenance=collections.Counter()
 requested=0
 all_rules={**rs,**pending}
 for key,rule in all_rules.items():
  pattern,parts,side,_,_=rule
  selected=[min(x) for x in parts]
  alternative=[max(x) for x in parts]
  for bench in [False,True] if side<=2 else [True]:
   n=3 if bench else 2
   witnesses=set()
   if pattern:
    for y in range(n-len(pattern)+1):
     for x in range(n-len(pattern[0])+1):
      for mirror in (False,True):
       for variant in (selected,alternative):witnesses.add(construct(rule,bench,variant,y,x,mirror))
   else:
    for vals in (selected,alternative):
     for perm in (None,lambda x:x[::-1],lambda x:x[1:]+x[:1]):
      witnesses.add(construct(rule,bench,vals,permutation=perm))
   # Every alternative independently varied once at each ingredient position.
   for i,choice in enumerate(parts):
    for item in choice:
     vals=selected.copy();vals[i]=item
     witnesses.add(construct(rule,bench,vals))
   for w in witnesses:
    need(oracle(rule,w,bench),'oracle rejected constructed source witness '+key)
    cases[(bench,w,1)]=None; requested+=1
   example=construct(rule,bench,selected)
   first=next(i for i,k in enumerate(example) if k is not None)
   missing=list(example);missing[first]=None
   wrong=list(example);wrong[first]='minecraft:bedrock'
   cases[(bench,tuple(missing),1)]=None
   cases[(bench,tuple(wrong),1)]=None
   # Count >1 matters for stack consumption and for crafting overflow.
   if any(x in remain for x in example):
    cases[(bench,example,2)]=None
   if bench and side==3:cases[(False,example,1)]=None
   if not bench:
    extra=list(example);extra[8]='minecraft:bedrock'
    cases[(False,tuple(extra),1)]=None
 buckets=collections.defaultdict(list);pb=collections.defaultdict(list)
 for k,v in rs.items():buckets[len(v[1])].append((k,v))
 for k,v in pending.items():pb[len(v[1])].append((k,v))
 supported=set();precisely=0;ambiguous=[];component_overlap=[];overflow_cases=0;nonempty_residue=0
 output=[]
 for bench,w,mult in sorted(cases,key=lambda x:(x[0],tuple(v or '' for v in x[1]),x[2])):
  occ=sum(v is not None for v in w)
  hits=sorted(k for k,r in buckets[occ] if oracle(r,w,bench))
  blocked=sorted(k for k,r in pb[occ] if oracle(r,w,bench))
  supported.update(hits)
  if len(hits)>1:ambiguous.append({'grid':w,'recipes':hits})
  if hits and blocked:component_overlap.append({'grid':w,'supported':hits,'pending':blocked})
  slots=[None if k is None else {'item':k,'count':min(mult,caps[k])} for k in w]
  tx=None
  if len(hits)==1:
   k=hits[0];r=rs[k];remaining=[];overflow=[]
   for s in slots:
    if s is None:remaining.append(None);continue
    item=s['item'];n=s['count']-1;res=remain.get(item)
    if n:remaining.append({'item':item,'count':n})
    else:remaining.append({'item':res,'count':1} if res else None)
    if res and n:overflow.append({'item':res,'count':1})
   tx={'output':{'item':r[3][0],'count':r[3][1]},'remaining':[remaining[i:i+3] for i in range(0,9,3)],'overflow':overflow}
   precisely+=1
   if overflow:overflow_cases+=1
   if any(s and s['item'] in remain for s in slots):nonempty_residue+=1
  output.append({'bench':bench,'slots':slots,'matches':hits,'pending':blocked,'transaction':tx})
 need(supported==set(rs),'not every supported recipe observed')
 stats={'source_shaped':848,'source_shapeless':358,'pending_component_recipes':17,
        'distinct_cases':len(output),'positive_unique_matches':precisely,'multiple_supported_matches':len(ambiguous),
        'component_overlap':len(component_overlap),'no_supported_match':sum(not x['matches'] for x in output),
        'nonempty_remainder_cases':nonempty_residue,'overflow_cases':overflow_cases,
        'all_supported_observed':len(supported),'constructed_positive_witnesses_before_dedup':requested,
        'shapeless_different_intersecting_options':sum(any(a&b and a!=b for i,a in enumerate(r[1]) for b in r[1][i+1:]) for r in rs.values() if not r[0])}
 return {'stats':stats,'padded_source_patterns':sorted(padded),'ambiguous_examples':ambiguous[:10],'component_overlap_examples':component_overlap[:10],'cases':output}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--sources',type=Path,required=True);p.add_argument('--mcmeta',type=Path,required=True);p.add_argument('--output',type=Path,required=True)
 a=p.parse_args();d=build(a.sources,a.mcmeta);a.output.write_text(json.dumps(d,separators=(',',':'),sort_keys=True)+'\n');print(json.dumps(d['stats'],indent=2))
