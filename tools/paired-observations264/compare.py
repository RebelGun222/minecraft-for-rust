#!/usr/bin/env python3
"""Offline comparator: JSON data only, no execution of capture instructions."""
import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path

MAX_BYTES = 16 * 1024 * 1024
TARGET = {"edition": "Java", "version": "26.4"}
SOURCES = {"java-observed", "atomic-observed", "expected-from-data"}
HEX = re.compile(r"[0-9a-f]{64}\Z")
CASE = re.compile(r"D(?:0[0-9]|1[0-9]|2[0-9])\.[a-z0-9_-]+\Z")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique(items):
    result = {}
    for key, value in items:
        require(key not in result, f"duplicate JSON field {key}")
        result[key] = value
    return result


def bad_number(value):
    raise ValueError(f"nonfinite number {value}")


def check_finite(value):
    if type(value) is float:
        require(math.isfinite(value), "nonfinite float")
    elif isinstance(value, dict):
        for item in value.values(): check_finite(item)
    elif isinstance(value, list):
        for item in value: check_finite(item)


def parse(value):
    out = json.loads(value, object_pairs_hook=unique, parse_constant=bad_number)
    check_finite(out)
    return out


def read(path):
    with Path(path).open('rb') as f:
        data = f.read(MAX_BYTES + 1)
    require(len(data) <= MAX_BYTES, f"file exceeds {MAX_BYTES} bytes")
    return data


def fields(obj, keys):
    require(type(obj) is dict and set(obj) == set(keys), f"expected precisely fields {sorted(keys)}")


def same(a, b):
    if type(a) is not type(b): return False
    if type(a) is dict: return a.keys() == b.keys() and all(same(v, b[k]) for k, v in a.items())
    if type(a) is list: return len(a) == len(b) and all(same(v, w) for v, w in zip(a, b))
    return a == b


def context(obj):
    fields(obj, ('mode', 'clock', 'ticks', 'inputs'))
    require(type(obj['mode']) is str and bool(obj['mode']), 'mode required')
    require(type(obj['clock']) is str and bool(obj['clock']), 'clock required')
    require(type(obj['ticks']) is list and all(type(t) is int and t >= 0 for t in obj['ticks']), 'explicit nonnegative tick list required')
    require(obj['ticks'] == sorted(set(obj['ticks'])), 'ticks must be strictly increasing')
    require(type(obj['inputs']) is dict and bool(obj['inputs']), 'explicit inputs required')


def manifest(path):
    root = parse(read(path))
    fields(root, ('schema', 'target', 'cases'))
    require(type(root['schema']) is int and root['schema'] == 1 and same(root['target'], TARGET), 'wrong manifest version')
    require(type(root['cases']) is list and bool(root['cases']), 'nonempty explicit case manifest required')
    cases = {}
    for spec in root['cases']:
        fields(spec, ('id', 'context', 'outputs'))
        id = spec['id']
        require(type(id) is str and CASE.fullmatch(id) and id not in cases, 'invalid/duplicate case id')
        context(spec['context'])
        require(type(spec['outputs']) is dict and bool(spec['outputs']), 'explicit outputs required')
        for name, rule in spec['outputs'].items():
            require(bool(name) and type(rule) is dict, 'invalid observable')
            if rule.get('kind') == 'exact': fields(rule, ('kind',))
            elif rule.get('kind') == 'absolute-number':
                fields(rule, ('kind', 'tolerance', 'unit'))
                require(type(rule['tolerance']) in (int,float) and 0 <= rule['tolerance'] < math.inf and type(rule['unit']) is str and bool(rule['unit']), 'explicit finite tolerance/unit required')
            else: raise ValueError('unknown output policy')
        cases[id] = spec
    return cases


def recording(path, source):
    if path is None: return {}, None
    data = read(path)
    rows = {}
    for n, line in enumerate(data.splitlines(), 1):
        if not line.strip(): raise ValueError(f'blank JSONL line {n}')
        row = parse(line)
        fields(row, ('schema','source','target','build','capture','id','context','status','outputs','reason'))
        require(type(row['schema']) is int and row['schema'] == 1 and row['source'] == source and same(row['target'], TARGET), f'wrong version/source line {n}')
        require(type(row['build']) is str and bool(row['build']), 'build required')
        require(row['capture'] in ('runtime','synthetic','data','diagnostic'), 'unknown capture kind')
        require(source != 'expected-from-data' or row['capture'] == 'data', 'expected data cannot be a runtime capture')
        require(source == 'expected-from-data' or row['capture'] != 'data', 'observed cannot be data')
        id = row['id']
        require(type(id) is str and CASE.fullmatch(id) and id not in rows, f'invalid or duplicate case {id}')
        context(row['context'])
        require(row['status'] in ('observed','unsupported','error') and type(row['outputs']) is dict and type(row['reason']) is str, 'invalid status/outputs/reason')
        require((row['status'] == 'observed' and row['reason'] == '') or (row['status'] != 'observed' and bool(row['reason']) and not row['outputs']), 'explicit unsupported/error reason and no fabricated output')
        rows[id] = row
    require(bool(rows), 'empty recording; omit absent side instead')
    require(len({(r['build'],r['capture']) for r in rows.values()}) == 1, 'mixed builds/capture kinds in recording')
    return rows, hashlib.sha256(data).hexdigest()


def receipts(path, reviewed, hashes):
    if not path: return {}
    root = parse(read(path)); fields(root, ('schema','receipts'))
    require(type(root['schema']) is int and root['schema'] == 1 and type(root['receipts']) is list, 'bad receipt schema')
    found = set()
    for r in root['receipts']:
        fields(r, ('source','sha256','build','external_evidence','reviewer','review'))
        s = r['source']
        require(s in ('java-observed','atomic-observed') and s not in found, 'duplicate/bad receipt source')
        require(type(r['sha256']) is str and HEX.fullmatch(r['sha256']) and r['sha256'] == hashes.get(s), 'receipt digest does not bind supplied bytes')
        require(all(type(r[k]) is str and bool(r[k].strip()) for k in ('build','external_evidence','reviewer')), 'manual receipt source required')
        require(r['review'] == 'external-manual-runtime-capture-review', 'manual receipt type required')
        found.add(s)
    # No signature, no trust in claimed file strings; explicit reviewer invocation required.
    return {r['source']:r['build'] for r in root['receipts']} if reviewed else {}


def valid_outputs(row, spec):
    require(row['outputs'].keys() == spec['outputs'].keys(), f"missing/extra output fields in {row['source']} {row['id']}")
    for k, rule in spec['outputs'].items():
        v = row['outputs'][k]
        if rule['kind'] == 'absolute-number':
            require(type(v) in (float,int), f'{k}: number required')
        else:
            # Float equality cannot silently use implicit, unstated tolerances (even exact requires an explicit policy).
            def no_float(x):
                if x is None or type(x) is float: return False
                if type(x) is dict: return all(no_float(v) for v in x.values())
                if type(x) is list: return all(no_float(v) for v in x)
                return True
            require(no_float(v), f'{k}: null unknown or float under exact policy; use unsupported status or explicit numeric scalar/fixed-point policy')


def compare_case(a, b, spec):
    if a is None or b is None: return {'status':'missing-side'}
    if a['status'] != 'observed' or b['status'] != 'observed':
        return {'status':'incomparable', 'reasons': [a['status']+':'+a['reason'], b['status']+':'+b['reason']]}
    if not same(a['context'],spec['context']) or not same(b['context'],spec['context']):
        return {'status':'incomparable', 'reasons':['input/mode/clock/tick mismatch']}
    errors = []
    for key, rule in spec['outputs'].items():
        left,right = a['outputs'][key],b['outputs'][key]
        equal = same(left,right) if rule['kind']=='exact' else abs(left-right) <= rule['tolerance']
        if not equal: errors.append({'observable':key,'atomic':left,'reference':right})
    return {'status':'mismatch' if errors else 'match','differences':errors,'observables':len(spec['outputs'])}


def run(cases, files, receipt_path=None, reviewed=False):
    records, hashes = {}, {}
    for source,path in files.items():
        records[source], hashes[source] = recording(path, source)
        require(not (records[source].keys()-cases.keys()), f'extra case IDs in {source}: {sorted(records[source].keys()-cases.keys())}')
        for id,row in records[source].items():
            if row['status']=='observed': valid_outputs(row,cases[id])
    receipt_builds=receipts(receipt_path,reviewed,hashes)
    for source,build in receipt_builds.items():
        require(all(r['build']==build and r['capture']=='runtime' for r in records[source].values()), 'receipt build/capture mismatch')
    results=[]; actual=0; mismatches=0
    for id,spec in cases.items():
        a=records.get('atomic-observed',{}).get(id); j=records.get('java-observed',{}).get(id); d=records.get('expected-from-data',{}).get(id)
        jp=compare_case(a,j,spec); dp=compare_case(a,d,spec)
        attested=bool(a and j and a['capture']==j['capture']=='runtime' and {'java-observed','atomic-observed'}<=receipt_builds.keys())
        paired=attested and jp['status'] in ('match','mismatch')
        actual+=paired; mismatches+=paired and jp['status']=='mismatch'
        results.append({'id':id,'java_comparison':jp,'data_comparison':dp,'actual_pair_manually_reviewed':paired,
                        'java_capture_evidence':'manually-reviewed (not authenticated)' if attested else 'unverified or not runtime'})
    return {'schema':1,'target':TARGET,'capture_authentication':'none; external manual review required; claimed strings are not proof',
            'manifest_cases':len(cases),'actual_pairs_manually_reviewed':actual,'actual_pair_mismatches':mismatches,
            'recording_sha256':hashes,'cases':results}


def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('--manifest',required=True); p.add_argument('--atomic');p.add_argument('--java');p.add_argument('--data');p.add_argument('--receipts');p.add_argument('--reviewed-receipts',action='store_true',help='Reviewer explicitly checked external capture evidence; not cryptographic authentication')
    a=p.parse_args()
    try:
        report=run(manifest(a.manifest),{'atomic-observed':a.atomic,'java-observed':a.java,'expected-from-data':a.data},a.receipts,a.reviewed_receipts)
        print(json.dumps(report,ensure_ascii=False,indent=2,allow_nan=False))
        # Zero is deliberately inconclusive unless every declared case has a reviewed runtime pair and matches.
        if report['actual_pair_mismatches']: return 1
        return 0 if report['actual_pairs_manually_reviewed']==report['manifest_cases'] else 2
    except (ValueError,OSError,TypeError,OverflowError,RecursionError) as e:
        print(f'invalid input: {e}',file=sys.stderr); return 3

if __name__=='__main__': sys.exit(main())
