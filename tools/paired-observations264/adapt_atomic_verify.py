#!/usr/bin/env python3
"""Extract measured controller observations from schema-1 Atomic diagnostics."""
import argparse,json,sys
from compare import read,parse,require,TARGET


def adapt(j,build):
    require(type(j) is dict and type(j.get('schema')) is int and j['schema']==1, 'unsupported diagnostic schema')
    g=j['fresh_ordinary_geology']
    require(type(g['seed']) is int and g['seed']==42 and g['no_initial_inventory'] is True, 'unexpected fresh fixture')
    def intvalue(v):
        require(type(v) is int and v>=0,'expected nonnegative integer'); return v
    def numbers(v,n):
        require(type(v) is list and len(v)==n,'wrong trace length'); return [intvalue(x) for x in v]
    def emit(id,clock,ticks,inputs,outputs):
        ctx={'mode':'ordinary-survival','clock':clock,'ticks':ticks,'inputs':inputs}
        return {'schema':1,'source':'atomic-observed','capture':'diagnostic','target':TARGET,'build':build,'id':id,'context':ctx,'status':'observed','outputs':outputs,'reason':''}
    # No Java results, no new observations inferred from a textual PASS string.
    rows = [emit('D20.first-oak-log','direct-controller-ticks',[],{'fixture':'atomic-fresh-seed42','cell':[0,2,4],'method':'take_log; slot0 empty; grounded controller'}, {'break_ticks':intvalue(g['first_oak_log_ticks'])}),
            emit('D09.fresh-log-reopens','ordered-reopen-events',[],{'fixture':'atomic-fresh-seed42','cell':[0,2,4],'after':'first oak log harvested and picked up','reopens':2},{'log_counts':numbers(g['first_oak_logs_after_two_reopens'],2)}),
            emit('D13.old-fixture-wall','direct-controller-0.05s',list(range(1,16)),{'fixture':'atomic-original-starter','after':'first log mined and picked up','direction':[0,0,-1],'step_count':15},{'wall_z':j['wall_z']})]
    # Older schema-1 reports have no jump probe. Never manufacture a
    # measurement from expected constants or count this as a native capture.
    if 'jump_mining' in j:
        trace = j['jump_mining']
        require(type(trace) is dict, 'invalid jump probe')
        inputs = {'fixture':'starter-floor', 'block':'stone', 'cell':[0,1,3],
                  'spawn_feet_milliblocks':[500,1000,5500], 'tool':'wooden_pickaxe',
                  'initial_wear':0, 'aim':'block center', 'jump_tick':23,
                  'attack':'held from tick 1 to removal', 'movement':'before mining'}
        rows.append(emit('D20.jump-stone', 'direct-controller-0.05s', [], inputs,
                         {k:intvalue(trace[k]) for k in ('grounded_ticks','airborne_ticks','wear')}))
        rows.append(emit('D21.jump-pickup', 'controller-ticks-after-removal', [],
                         dict(inputs, pickup='fixed feet at removal, one check per tick'),
                         {k:intvalue(trace[k]) for k in ('pickup_ticks_after_break','cobblestone')}))
    return rows


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('diagnostic');p.add_argument('--build',required=True);p.add_argument('--manifest',action='store_true'); a=p.parse_args()
    try:
        rows=adapt(parse(read(a.diagnostic)),a.build)
        if a.manifest:
            print(json.dumps({'schema':1,'target':TARGET,'cases':[{'id':r['id'],'context':r['context'],'outputs':{k:({'kind':'absolute-number','tolerance':1e-6,'unit':'blocks'} if k=='wall_z' else {'kind':'exact'}) for k in r['outputs']}} for r in rows]},indent=2))
        else:
            for row in rows: print(json.dumps(row,allow_nan=False))
    except (ValueError,TypeError,KeyError,OSError) as e: print(f'invalid diagnostic: {e}',file=sys.stderr); return 3
    return 0
if __name__=='__main__': sys.exit(main())
