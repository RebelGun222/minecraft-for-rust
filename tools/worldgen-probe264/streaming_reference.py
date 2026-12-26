#!/usr/bin/env python3
"""Verify/produce the preregistered raw-tile reference without host terrain code."""
import argparse
import csv
import hashlib
import os
import pathlib
import shutil
import subprocess
import tempfile
from run import ROOT, PIN, prepare, require

PLAN = ROOT / 'streaming-plan.tsv'
FIXTURE = ROOT.parent.parent / 'third_party/atomic-voxelgen/tests/streaming-donor264.tsv'
CELLS = 32**3
ROW_BYTES = CELLS*3
HEADER = 'seed\tchunk_x\tchunk_z\tcenter_height\tcenter_biome\tsurface_y\tsurface_sha256\tbelow_y\tbelow_sha256\n'

def plan():
    rows = csv.DictReader((line for line in PLAN.read_text().splitlines() if not line.startswith('#')), delimiter='\t')
    values = [(int(row['seed']), int(row['chunk_x']), int(row['chunk_z'])) for row in rows]
    require(len(values)==24 and len(set(values))==24, 'plan cardinality')
    require(set(values)=={(s,x,z) for s in (2,42,-2026) for x,z in ((1,0),(2,0),(-2,0),(-3,0),(0,2),(0,-3),(40,23),(-41,-23))}, 'plan identity')
    return values

def generate(source, target, cargo):
    with tempfile.TemporaryDirectory(prefix='atomic-native-streaming264-') as tmp:
        project = pathlib.Path(tmp)
        prepare(source, project)
        shutil.copyfile(ROOT / 'streaming-sample.rs', project / 'sample.rs')
        env = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0',
                   CARGO_TARGET_DIR=str(target), CARGO_TERM_COLOR='never')
        cmd = [cargo,'test','--offline','--locked','--release']
        original = subprocess.run(cmd, cwd=project,env=env,check=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
        print(original.stdout,end='')
        require('12 passed; 0 failed; 0 ignored' in original.stdout,'donor test count')
        subprocess.run([cargo,'build','--offline','--locked','--release'],cwd=project,env=env,check=True)
        binary = target/'release'/('atomic-native-terrain-sample.exe' if os.name=='nt' else 'atomic-native-terrain-sample')
        rows = [HEADER.rstrip('\n')]
        for seed,x,z in plan():
            out = subprocess.check_output([str(binary),str(seed),str(x),str(z)],cwd=project)
            line,sep,raw = out.partition(b'\n')
            require(sep and len(raw)==2*ROW_BYTES,'incomplete native donor raw tile pair')
            height,biome,layer=line.decode('ascii').split('\t')
            h,y=int(height),int(layer)
            require(y==(h-1)//32 and 1<=y<8,'unexpected surface layer')
            require(biome in {'Ocean','Beach','Desert','Plains','Forest','Snowy','Mountains'},'unknown donor biome')
            a,b=(hashlib.sha256(raw[i:i+ROW_BYTES]).hexdigest() for i in (0,ROW_BYTES))
            rows.append('\t'.join(map(str,(seed,x,z,h,biome,y,a,y-1,b))))
        return '\n'.join(rows)+'\n'

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source',required=True,type=pathlib.Path)
    p.add_argument('--target',type=pathlib.Path,help='optional existing release cache (no incremental)')
    p.add_argument('--cargo',default=shutil.which('cargo') or str(pathlib.Path.home()/'.cargo/bin/cargo'))
    p.add_argument('--write-initial-fixture',action='store_true',help='exclusive write only if fixture does not yet exist')
    args=p.parse_args()
    with tempfile.TemporaryDirectory(prefix='atomic-native-streaming-target-') as tmp:
        result=generate(args.source.resolve(),(args.target or pathlib.Path(tmp)).resolve(),args.cargo)
    if args.write_initial_fixture:
        with FIXTURE.open('x',encoding='ascii',newline='\n') as out:out.write(result)
    else:
        require(result==FIXTURE.read_text(encoding='ascii'),'native original donor differs from preregistered fixture')
    print(f'pin={PIN} columns=24 full_tiles=48 cells={48*CELLS} (native donor only)')

if __name__=='__main__':
    main()
