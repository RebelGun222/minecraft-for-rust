"""Read only fixed candidate evidence. No world load or writes; not authoritative Java IDs."""
import collections, hashlib, json, pathlib, sys
SUPPORTED={0,1,2,3,9,10}

def check(paths):
 c=collections.Counter(); hashes={}
 for path in paths:
  with open(path,'rb') as f: data=f.read(98305)
  if len(data)!=98304: raise ValueError('not exactly 32^3 <u16,u8> cells')
  hashes[pathlib.Path(path).name]=hashlib.sha256(data).hexdigest()
  for i in range(0,len(data),3): c[(int.from_bytes(data[i:i+2],'little'),data[i+2])]+=1
 supported=sum(n for (b,s),n in c.items() if s==0 and b in SUPPORTED)
 return dict(hashes=hashes,total=sum(c.values()),candidate_supported=supported,unsupported=sum(c.values())-supported,admitted=supported==sum(c.values()),counts={f'{b}:{s}':n for (b,s),n in sorted(c.items())})
if __name__=='__main__': print(json.dumps(check(sys.argv[1:]),sort_keys=True,indent=2))
