#!/usr/bin/env python3
"""Verify the bounded 26.4 craft probe; all writes occur in an ephemeral copy."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys
import tarfile
import tempfile

sys.dont_write_bytecode=True
import generator
HERE=Path(__file__).resolve().parent

def require(test,reason):
    if not test:raise ValueError(reason)

def checkout_root():
    try:return Path(subprocess.check_output(['git','-C',str(HERE),'rev-parse','--show-toplevel'],stderr=subprocess.DEVNULL).decode().strip())
    except (OSError,ValueError,subprocess.CalledProcessError):return None

def digest(data):return hashlib.sha256(data).hexdigest()

def verified_git(checkout, revision, summary):
    def git(*args):
        return subprocess.check_output(['git','-C',str(checkout),*args])
    require(Path(git('rev-parse','--show-toplevel').decode().strip()).resolve()==checkout.resolve(),'checkout must be Git root')
    tree=git('rev-parse','--verify',revision+'^{tree}').decode().strip()
    require(len(tree)==40 and git('cat-file','-t',tree).decode().strip()=='tree','wrong tree object')
    for rel,expected in summary['matcher_blob_sha256'].items():
        require(digest(git('show',f'{tree}:{rel}'))==expected,'release matcher/source pin mismatch: '+rel)
    print('Verified selected Git tree',tree,flush=True)
    return tree

def export_tree(checkout,tree,dest):
    # Export precisely the release source objects (not working files). Never
    # create worktrees, modify a checkout, or unpack arbitrary tar paths. The
    # library tests embed signed resource metadata and throwaway GUI fixtures
    # outside the crate. Export these four controlled Git namespaces, not a
    # drifting individual-file subset, and do not execute any extra script.
    p=subprocess.Popen(['git','-C',str(checkout),'archive','--format=tar',tree,
                        'atomic-client','third_party','tools','.github'],stdout=subprocess.PIPE)
    assert p.stdout is not None
    try:
        with tarfile.open(fileobj=p.stdout,mode='r|*') as tar:
            for member in tar:
                rel=PurePosixPath(member.name)
                require(not rel.is_absolute() and '..' not in rel.parts and rel.parts,
                        'unsafe archive path')
                require(member.isfile() or member.isdir(),'unexpected Git archive special member')
                target=dest.joinpath(*rel.parts)
                if member.isdir():target.mkdir(parents=True,exist_ok=True)
                else:
                    target.parent.mkdir(parents=True,exist_ok=True)
                    with tar.extractfile(member) as f, target.open('xb') as out:
                        shutil.copyfileobj(f,out)
        require(p.wait()==0,'git archive failed')
    finally:
        if p.poll() is None:p.kill();p.wait()

def prepare_fixture(sources,mcmeta,summary):
    d=generator.build(sources,mcmeta)
    payload=(json.dumps(d,separators=(',',':'),sort_keys=True)+'\n').encode()
    require(d['stats']==summary['generator'],'independent generator count changed')
    require(digest(payload)==summary['fixture_sha256'],'independent fixture bytes changed')
    require(set(d['padded_source_patterns'])==set(summary.get('padded_source_patterns',summary['rust']['padding_differences'])),'padding-source roster changed')
    return payload

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkout',type=Path,default=checkout_root())
    parser.add_argument('--revision',help='Git revision/tree to export; pinned matcher blobs must agree')
    parser.add_argument('--historical',action='store_true',help='replay the exact prior 34-discrepancy record')
    parser.add_argument('--sources',type=Path,required=True)
    parser.add_argument('--mcmeta',type=Path,required=True)
    parser.add_argument('--smoke',action='store_true',help='source/fixture/hash check only; no Rust compilation')
    parser.add_argument('--cargo',default='cargo')
    a=parser.parse_args()
    require(a.checkout is not None,'pass --checkout outside a Git project')
    checkout=a.checkout.resolve(); sources=a.sources.resolve(); mcmeta=a.mcmeta.resolve()
    summary=json.loads((HERE/'summary.json').read_text())
    prior=(HERE/summary['previous_record']['file']).read_bytes()
    require(digest(prior)==summary['previous_record']['sha256'],'historical summary bytes differ')
    if a.historical:summary=json.loads(prior)
    tree=verified_git(checkout,a.revision or (summary['historical_tree'] if a.historical else 'HEAD'),summary)
    fixture=prepare_fixture(sources,mcmeta,summary)
    print('Independent source smoke verified',summary['generator']['distinct_cases'],'distinct cases, fixture SHA',summary['fixture_sha256'],flush=True)
    if a.smoke:
        print('Smoke only; Rust matcher not executed.')
        return
    with tempfile.TemporaryDirectory(prefix='atomic-craft-probe-') as td:
        root=Path(td).resolve()
        require(not root.is_relative_to(checkout),'temporary directory may not be inside checkout')
        export_tree(checkout,tree,root)
        rules=root/'atomic-client/src/rules'
        require(not (rules/'craft_differential.rs').exists(),'probe must not already live in runtime tree')
        shutil.copyfile(HERE/'harness.rs',rules/'craft_differential.rs')
        # The only two source edits are in this isolated Git archive.
        with (rules/'mod.rs').open('ab') as f:f.write(b'\n#[cfg(test)]\nmod craft_differential;\n')
        expected=root/'expected.json';shutil.copyfile(HERE/'summary.json',expected)
        data=root/'fixtures.json';data.write_bytes(fixture)
        measured=root/'measured.json'
        env={**os.environ,'ATOMIC_CRAFT_FIXTURES':str(data),'ATOMIC_CRAFT_SUMMARY':str(measured),
            'ATOMIC_CRAFT_EXPECTED':str(expected),'CARGO_TARGET_DIR':str(root/'target')}
        subprocess.run([a.cargo,'test','--locked','--lib','raw_mcmeta_bounded_differential','--','--nocapture'],
                       cwd=root/'atomic-client',env=env,check=True)
        require(json.loads(measured.read_text())==summary['rust'],'actual matcher measurement differs')
        print('Measured matcher exactly matches pinned summary:',json.dumps(summary['rust'],sort_keys=True))
    print('Temporary source, fixture and build deleted; no checkout modified.')
if __name__=='__main__':main()
