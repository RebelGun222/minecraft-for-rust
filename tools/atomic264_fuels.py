"""Generate thermal fuel facts from pinned 26.4 sources, not a simulator."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import zipfile

from atomic264_registry import INPUT_SHA, VERSION, require, unique

COMMIT = '7161196877ca83314bf2ebf209f4def73fe0456f'
PREFIX = 'minecraft:cooking/'
CONDITION = 'minecraft:block/fast_cooking'


def evaluate(value, kind, fast, provider, active=()):
    if type(value) is int or (type(value) is float and kind == 'float'):
        require(value > 0, 'nonpositive cooking number')
        return value
    if isinstance(value, str):
        require(value.startswith(PREFIX) and value not in active, 'unknown/cyclic reference '+value)
        return evaluate(provider(kind, value[len(PREFIX):]), kind, fast, provider, active+(value,))
    require(isinstance(value, dict), 'unknown provider')
    if value.get('type') == 'minecraft:conditional':
        require(set(value) == {'type', 'condition', 'on_true', 'on_false'} and
                value['condition'] == CONDITION, 'unknown cooking condition')
        return evaluate(value['on_true' if fast else 'on_false'], kind, fast, provider, active)
    if value.get('type') == 'minecraft:div':
        require(kind == 'int' and set(value) == {'type','left','right'}, 'unknown division')
        a,b = (evaluate(value[k],kind,fast,provider,active) for k in ('left','right'))
        require(type(a) is int and type(b) is int and b>0, 'invalid integer division')
        return a//b
    raise ValueError('unsupported provider '+str(value))


def build(jar, reference):
    require(hashlib.sha256(jar.read_bytes()).hexdigest() == INPUT_SHA[0], 'wrong Minestom archive')
    def git(*args):
        return subprocess.check_output(['git','-C',str(reference),*args])
    require(git('rev-parse','HEAD').decode().strip() == COMMIT,'wrong reference commit')
    memo={}
    def provider(kind,key):
        require(key.replace('_','').isalnum() and key.isascii(), 'unsafe provider key')
        path=f'data/minecraft/context_{kind}_provider/cooking/{key}.json'
        if path not in memo:
            # Read ONLY these tiny context providers, no other upstream material.
            data=(reference/path).read_bytes()
            require(data==git('show',f'HEAD:{path}'),'modified provider '+path)
            memo[path]=json.loads(data,object_pairs_hook=unique)
        return memo[path]
    with zipfile.ZipFile(jar) as archive:
        def data(name):
            path='net/minestom/data/'+name+'.json'
            require(archive.namelist().count(path)==1,'missing or duplicated '+path)
            return json.loads(archive.read(path),object_pairs_hook=unique)
        constants=data('constants')
        require(tuple(constants[k] for k in ('name','protocol','world','resourcepack','datapack'))==VERSION,'wrong source release')
        fuels={}
        for key,row in sorted(data('item').items()):
            fuel=row['components'].get('minecraft:cooking_fuel')
            if fuel is None: continue
            require(set(fuel)=={'burn_time','speed_multiplier'}, 'unexpected fuel '+key)
            ticks=[evaluate(fuel['burn_time'],'int',fast,provider) for fast in (False,True)]
            speeds=[evaluate(fuel['speed_multiplier'],'float',fast,provider) for fast in (False,True)]
            require(all(type(t) is int and t > 0 for t in ticks) and speeds==[1,2], 'unsupported context '+key)
            fuels[key]=ticks+list(map(int,speeds))
    require(len(fuels)==347 and len(memo)==23, 'unexpected fuel/provider coverage')
    return {'version':'26.4','reference':COMMIT,'minestom_sha256':INPUT_SHA[0],
            'providers':len(memo),'fuels':fuels}


def encode(facts):
    return (json.dumps(facts,sort_keys=True,indent=2)+'\n').encode()


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('minestom_jar','reference','output'): p.add_argument(name,type=Path)
    a=p.parse_args()
    a.output.write_bytes(encode(build(a.minestom_jar,a.reference)))
