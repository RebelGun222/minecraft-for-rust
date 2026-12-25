#!/usr/bin/env python3
"""Exact successful official #17 Windows CI artifact only. No release/update fallback."""
import argparse
import json
import os
from pathlib import Path
import re
from atomic_preview_baseline import API, REPO, RID, NAME, Baseline, check, read, unpack, validate_metadata

PIN = Path(__file__).with_name('preview17-baseline-pin.json')
COMMIT = '84632924c6750d13157ffa6acd511766f436a7da'
TREE = '6b83f946430953084831edbbf932ec6fc471d255'
RUN = 51832202104
WORKFLOW = '.github/workflows/atomic-integration.yml'

def load_pin(raw):
    p = json.loads(raw)
    check(set(p)=={'status','build','repository','repository_id','commit','tree','run','workflow','artifact','pe_size','pe_sha256','zip_size','zip_sha256'}, 'unexpected #17 pin fields')
    check((p['build'],p['repository'],p['repository_id'],p['commit'],p['tree'],p['run'],p['workflow'])==(17,REPO,RID,COMMIT,TREE,RUN,WORKFLOW),'wrong #17 source/run identity')
    check(p['status']=='green','Official #17 has not been pinned green; do not download or execute')
    check(type(p['artifact']) is int and p['artifact']>0 and all(type(p[k]) is int and 0<p[k]<=64*1024*1024 for k in ('pe_size','zip_size')),'wrong artifact/size pin')
    check(all(isinstance(p[k],str) and re.fullmatch('[0-9a-f]{64}',p[k]) for k in ('pe_sha256','zip_sha256')),'unverified digest pin')
    check((p['artifact'],p['pe_size'],p['pe_sha256'],p['zip_size'],p['zip_sha256'])==(
        17868325825,7995904,'1e210c686f0dc6563afddcccf49ef2f17a8c328b061c37c577be3d2a69c5a8cf',
        2502235,'2bb4fb727f2b44cde45d48168ec88919dfdf8ef09b62160da8d725f71d4b653a'),
        'pin differs from exact successful archived #17 artifact')
    return Baseline(17,p['pe_sha256'],p['pe_size'],COMMIT,p['artifact'],RUN,p['zip_sha256'],p['zip_size'])

def validate_run(run,baseline):
    check((run.get('id'),run.get('head_sha'),run.get('path'),run.get('status'),run.get('conclusion'))==(baseline.run,baseline.commit,WORKFLOW,'completed','success'),'historical #17 CI did not complete successfully')
    check(run.get('repository',{}).get('id')==RID and run.get('head_repository',{}).get('id')==RID,'unexpected #17 workflow repository')

def validate_artifact_list(raw,baseline):
    rows=raw.get('artifacts'); check(isinstance(rows,list) and raw.get('total_count')==len(rows) and len(rows)<=100,'incomplete artifact list')
    expected=f'Atomic-integration-{baseline.commit}-windows-x64'
    matched=[a for a in rows if a.get('name')==expected]
    check(len(matched)==1 and matched[0].get('id')==baseline.artifact,'expected exactly one matching tested #17 Windows artifact')
    a=matched[0]
    check((a.get('size_in_bytes'),a.get('digest'),a.get('archive_download_url'),a.get('expired'))==(baseline.zip_size,'sha256:'+baseline.zip_sha,baseline.zip_url,False),'unexpected listed artifact metadata')
    # The individual artifact endpoint separately proves its full workflow
    # identity. A run-scoped list can omit the workflow_run subobject.

def obtain(baseline,fetch=read):
    # No release fallback, arbitrary URL or rebuilt executable. The official
    # successful run, unique matching artifact and exact ZIP/PE bytes must agree.
    validate_run(json.loads(fetch(f'{API}/actions/runs/{baseline.run}',256*1024)),baseline)
    validate_artifact_list(json.loads(fetch(f'{API}/actions/runs/{baseline.run}/artifacts?per_page=100',256*1024)),baseline)
    validate_metadata(json.loads(fetch(f'{API}/actions/artifacts/{baseline.artifact}',32*1024)),baseline)
    return unpack(fetch(baseline.zip_url,baseline.zip_size),baseline)

def checked_output(output,env=os.environ):
    check(env.get('GITHUB_ACTIONS')=='true' and bool(env.get('RUNNER_TEMP')),'runner-only retrieval')
    root=Path(env['RUNNER_TEMP']).resolve(strict=True)
    expected=root/'history-17'/NAME
    check(root.is_dir() and output.resolve(strict=False)==expected and output.name==NAME,'dedicated history-17 runner path required')
    for path in (expected.parent,expected):
        check(not path.is_symlink() and not getattr(path,'is_junction',lambda:False)(),'reparse output path denied')
    return expected

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output',required=True,type=Path)
    a=p.parse_args(); baseline=load_pin(PIN.read_text())
    output=checked_output(a.output)
    try:
        data=obtain(baseline)
    except Exception as exc:
        raise SystemExit('Exact archived #17 unavailable or unverified: rollback gate BLOCKED; '
                         '14-day CI retention, no replacement permitted') from exc
    output.parent.mkdir(exist_ok=True,parents=True)
    with output.open('xb') as f:f.write(data)
    print(f'Authentic official successful #17 CI artifact {baseline.artifact}; PE {baseline.size} bytes SHA-256 {baseline.sha}')
if __name__=='__main__':main()
