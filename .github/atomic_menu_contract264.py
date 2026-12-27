"""Fail-closed documented-menu allow-list for actual post-present MenuInput proofs.

TSV required fields: screen, context (* or key=value;key=value), order
(nonnegative *relative* receipt rank or '-' unknown), id (exact or numeric
family segment N), decision (keep/remove/omit), source (HTTP(S) evidence URL),
confidence (original/historical/donor/unknown). Optional label_en, label_ru
(exact strings; '-' unasserted), enabled (true/false/'-').
Only keep rows allow controls, and every active keep row must be observed.
A numeric family requires at least one visible member when active.
Order compares documentary ranks, not invented absolute source positions;
unknown positions never count as source-verified. No Java-parity claim.
"""
import argparse
from collections import Counter
import csv
from dataclasses import dataclass
import json
import math
from pathlib import Path
import re
from urllib.parse import urlsplit

class ContractError(AssertionError):
    pass

def require(condition,message):
    if not condition:
        raise ContractError(message)

REQUIRED = {'screen','context','order','id','decision','source','confidence'}
OPTIONAL = {'label_en','label_ru','enabled'}
CONFIDENCE = {'original','historical','donor','unknown'}
IDENTIFIER = re.compile(r'[a-z0-9_.-]+')
SCREEN = re.compile(r'[a-z0-9_]+')
CTX = re.compile(r'[a-z0-9_.-]+')
def context_value(value):
    require(type(value) in (str,bool,int),'invalid context value')
    return str(value).lower() if type(value) is bool else str(value)

def context_dict(context):
    require(type(context) is dict,'context must be a dictionary')
    result={}
    for k,v in context.items():
        require(type(k) is str and CTX.fullmatch(k),'invalid context field')
        result[k]=context_value(v)
    return result

def parse_context(value):
    if value=='*':return {}
    result={}
    for entry in value.split(';'):
        parts=entry.split('=')
        require(len(parts)==2 and all(CTX.fullmatch(p) for p in parts),f'invalid context {value}')
        k,v=parts
        require(k not in result,f'duplicate context field {k}')
        result[k]=v
    return result

def id_parts(value):
    parts=value.split('.')
    require(all(s=='N' or IDENTIFIER.fullmatch(s) for s in parts),'invalid contract id '+value)
    return parts

def matches(pattern,name):
    a,b=id_parts(pattern),name.split('.')
    return len(a)==len(b) and all(p==q or (p=='N' and re.fullmatch(r'[0-9]+',q)) for p,q in zip(a,b))

def overlaps(a,b):
    a,b=id_parts(a),id_parts(b)
    return len(a)==len(b) and all(p==q or p=='N' and q.isdigit() or q=='N' and p.isdigit() for p,q in zip(a,b))

@dataclass(frozen=True)
class Row:
    screen:str
    context:dict
    order:object
    id:str
    decision:str
    source:str
    confidence:str
    labels:dict
    enabled:object
    location:str

def load_tables(paths):
    rows=[]
    require(bool(paths),'no contract tables specified')
    for path in paths:
        path=Path(path)
        require(path.is_file(),f'missing contract table {path}')
        with path.open(encoding='utf-8-sig',newline='') as f:
            reader=csv.DictReader(f,delimiter='\t')
            fields=reader.fieldnames or []
            require(len(fields)==len(set(fields)) and REQUIRED<=set(fields),f'{path}: invalid/missing header')
            # Additional audit notes allowed for authors, mandatory fields
            # never ignored and all rows are parsed.
            n=0
            for n,d in enumerate(reader,2):
                location=f'{path.name}:{n}'
                require(None not in d and all(v is not None for v in d.values()),f'{location}: malformed TSV row')
                d={k:v.strip() for k,v in d.items()}
                sc=d['screen'];i=d['id'];decision=d['decision'];confidence=d['confidence']
                require(SCREEN.fullmatch(sc) and decision in {'keep','remove','omit'} and confidence in CONFIDENCE,
                        f'{location}: invalid screen/decision/confidence')
                id_parts(i)
                try:
                    url=urlsplit(d['source'])
                    valid=url.scheme in ('https','http') and bool(url.hostname) and not any(c.isspace() for c in d['source'])
                except ValueError:valid=False
                require(valid,f'{location}: source URL required (including donor/unknown evidence)')
                rank=d['order']
                require(rank=='-' or re.fullmatch(r'[0-9]+',rank),f'{location}: invalid relative order')
                require(decision=='keep' or rank=='-',f'{location}: non-visible decision cannot claim order')
                enabled=d.get('enabled','-')
                require(enabled in ('-','','true','false'),f'{location}: invalid enabled')
                row=Row(sc,parse_context(d['context']),None if rank=='-' else int(rank),i,decision,d['source'],confidence,
                        {lang:d.get('label_'+lang,'-') for lang in ('en','ru')},None if enabled in ('-','') else enabled=='true',location)
                # Overlap of alternative row predicates for a given ID is
                # ambiguous even if one has a 'more specific' condition.
                for a in rows:
                    if a.screen!=sc or not overlaps(a.id,i):continue
                    mutually_exclusive=any(k in row.context and row.context[k]!=v for k,v in a.context.items())
                    require(mutually_exclusive,f'overlapping/duplicate decisions {a.location} {location}: {i}')
                rows.append(row)
            require(n>=2,f'{path}: empty contract table')
    return rows

def effective_rows(rows,context,screen):
    result=[]
    for r in rows:
        if any(k in context and context[k]!=v for k,v in r.context.items()):
            continue
        missing=set(r.context)-set(context)
        require(not missing,f'{screen}: missing explicit context {sorted(missing)} for {r.id}')
        result.append(r)
    return result

def validate_proofs(proofs,table_paths,*,contexts=None,required_cases=()):
    rows=load_tables(table_paths)
    require(type(proofs) is list and bool(proofs),'no actual menu proofs')
    require(contexts is None or len(contexts)==len(proofs),'context count differs from proof count')
    by_screen={}
    for r in rows:by_screen.setdefault(r.screen,[]).append(r)
    confidence=Counter()
    unchecked_labels=[]
    unknown_order=[]
    limits=[]
    observed=[]
    for index,p in enumerate(proofs):
        require(type(p) is dict,'malformed menu proof')
        screen=p.get('screen')
        lang=p.get('language')
        frame=p.get('frame')
        controls=p.get('controls')
        require(type(screen) is str and screen in by_screen,f'unknown screen {screen}')
        require(lang in ('en','ru') and type(frame) is str and bool(frame.strip()) and type(controls) is list,
                f'{screen}: invalid proof header')
        context=context_dict(p.get('context',{}))
        if contexts is not None:
            for k,v in context_dict(contexts[index]).items():
                require(k not in context or context[k]==v,f'{screen}: conflicting contextual witness {k}')
                context[k]=v
        require('language' not in context or context['language']==lang,f'{screen}: language witness contradicts context')
        context['language']=lang
        ids=set()
        for c in controls:
            require(type(c) is dict,f'{screen}: malformed control')
            name=c.get('id');rect=c.get('rect')
            require(type(name) is str and IDENTIFIER.fullmatch(name) and name not in ids,
                    f'{screen}: invalid/duplicate control {name}')
            ids.add(name)
            require(type(c.get('label')) is str and bool(c['label'].strip()) and type(c.get('enabled')) is bool
                    and type(c.get('selected',False)) is bool,f'{screen}: invalid control fields {name}')
            require(type(rect) in (list,tuple) and len(rect)==4 and all(type(v) in (int,float) and math.isfinite(v) for v in rect)
                    and min(rect[:2])>=0 and min(rect[2:])>0,f'{screen}: invalid rect {name}')
            if 'size' in p:
                size=p['size']
                require(type(size) in (tuple,list) and len(size)==2 and all(type(v) in (int,float) and math.isfinite(v) and v>0 for v in size)
                        and rect[0]+rect[2]<=size[0]+.01 and rect[1]+rect[3]<=size[1]+.01,f'{screen}: clipped control {name}')
        if screen=='create':
            selected=[c['id'].removeprefix('create.tab.') for c in controls
                      if c.get('selected') and c['id'] in ('create.tab.game','create.tab.world','create.tab.more')]
            require(len(selected)==1,f'{screen}: exactly one observed Create tab expected')
            require('tab' not in context or context['tab']==selected[0],f'{screen}: selected tab contradicts context')
            context['tab']=selected[0]
        if screen=='bindings' and context.get('binding_layout')=='v2':
            from atomic_bindings_contract264 import expected_controls, verify_pairs
            try:
                offset=int(context['offset'])
                expected=list(expected_controls(lang,offset))
                verify_pairs(controls,lang,offset)
            except (AssertionError,KeyError,ValueError) as exc:
                raise ContractError(f'invalid v2 bindings receipt: {exc}') from exc
            active=[Row(screen,{},i,key,'keep',source,'donor',
                        {l:labels[l] for l in ('en','ru')},enabled,f'binding-v2:{i}')
                    for i,(key,labels,enabled,source) in enumerate(expected)]
        else:
            active=effective_rows(by_screen[screen],context,screen)
        visible=[r for r in active if r.decision=='keep']
        require(bool(visible),f'{screen}: no allowed active controls')
        ranks=[r.order for r in visible if r.order is not None]
        require(len(ranks)==len(set(ranks)),f'{screen}: ambiguous documented order ranks')
        seen_rows=set()
        previous_rank=-1
        for c in controls:
            matching=[r for r in active if matches(r.id,c['id'])]
            require(len(matching)==1 and matching[0].decision=='keep',f'{screen}: unexpected/removed control {c["id"]}')
            r=matching[0]
            seen_rows.add(r.location)
            confidence[r.confidence]+=1
            if r.confidence!='original':
                limits.append({'frame':frame,'id':c['id'],'confidence':r.confidence,'source':r.source,
                               'limitation':'exact original behavior/order not established by this row'})
            label=r.labels[lang]
            if label not in ('','-'):
                require(c['label']==label,f'{screen}: wrong {lang} label {c["id"]}: {c["label"]!r} != {label!r}')
            else:unchecked_labels.append({'frame':frame,'id':c['id'],'language':lang})
            if r.enabled is not None:
                require(c['enabled']==r.enabled,f'{screen}: wrong enabled state {c["id"]}')
            if r.order is not None:
                require(r.order>=previous_rank,f'{screen}: documented relative order mismatch at {c["id"]}')
                previous_rank=r.order
            else:unknown_order.append({'frame':frame,'id':c['id']})
        missing=[r.id for r in visible if r.location not in seen_rows]
        require(not missing,f'{screen}: required control(s) missing {missing}')
        observed.append({'screen':screen,'context':context,'language':lang,'frame':frame,'control_count':len(controls)})
    for screen,expected in required_cases:
        expected=context_dict(expected)
        require(any(o['screen']==screen and all(o['context'].get(k)==v for k,v in expected.items()) for o in observed),
                f'required native route not observed: {screen} {expected}')
    return {'source':'documented allow-list checked against supplied actual post-present semantic proofs; not Java runtime or visual OCR',
            'java_parity':False,'proof_count':len(proofs),'confidence':dict(confidence),
            'unchecked_labels':unchecked_labels,'unknown_order':unknown_order,'non_original_evidence':limits,'observed':observed}

def ordinary_cases():
    """Coverage required independently on each native OS. Language comes
    from the actual frame; file count / current tab and binding offset
    come from the current visible menu & throwaway profile, not labels.
    """
    cases=[]
    for lang in ('ru','en'):
        cases.append(('title',{'language':lang}))
        for tab in ('game','world','more'):
            cases.append(('create',{'tab':tab,'worlds':'empty','origin':'title','language':lang}))
        for origin in ('title','pause'):
            cases.append(('language',{'origin':origin,'language':lang}))
    for origin in ('title','pause'):
        for screen in ('settings','graphics','controls','accessibility','online','packs'):
            cases.append((screen,{'origin':origin}))
    for origin,offset in (('title',0),('title',2),('pause',0)):
        cases.append(('bindings',{'origin':origin,'offset':offset,'binding_layout':'v2'}))
    cases += [('create',{'tab':'game','worlds':'nonempty','origin':'solo'}),
              ('create',{'tab':'game','worlds':'nonempty','origin':'recreate'}),
              ('create',{'tab':'world','worlds':'nonempty','origin':'recreate'}),
              ('solo',{'list':'visible','worlds':'nonempty'}),
              ('solo',{'list':'empty','worlds':'nonempty'}),
              ('editworld',{'worlds':'nonempty','origin':'solo'}),
              ('deleteconfirm',{'worlds':'nonempty','origin':'solo'}),
              ('pause',{'mode':'singleplayer','origin':'pause'}),
              ('worldoptions',{'mode':'singleplayer','origin':'pause'})]
    return cases


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--proofs',type=Path,required=True)
    parser.add_argument('--report',type=Path,required=True)
    repo=Path(__file__).resolve().parents[1]
    parser.add_argument('--tables',type=Path,nargs='+',default=[repo/'docs/menus/controls-title-worlds264.tsv',repo/'docs/menus/controls-pause-settings264.tsv'])
    parser.add_argument('--require-case',action='append',default=[],metavar='SCREEN:CONTEXT')
    parser.add_argument('--ordinary-suite',action='store_true',help='Require the complete ordinary GUI coverage on this OS')
    args=parser.parse_args()
    data=json.loads(args.proofs.read_text(encoding='utf-8'))
    if type(data) is dict:
        require('frames' in data,'expected menu-outcomes.json frames field')
        data=data['frames']
    cases=ordinary_cases() if args.ordinary_suite else []
    for raw in args.require_case:
        screen,sep,context=raw.partition(':')
        require(sep and SCREEN.fullmatch(screen),'invalid required case')
        cases.append((screen,parse_context(context)))
    report=validate_proofs(data,args.tables,required_cases=cases)
    args.report.write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    print(f'Menu contract verified: {report["proof_count"]} snapshots; confidence={report["confidence"]}; separate Java runtime evidence absent.')
if __name__=='__main__':main()
