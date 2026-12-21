"""Generate the tiny own shared-cube fact packet, not official assets or code."""
import argparse
import hashlib
import json
from pathlib import Path
from java263_bulk_catalog import bounded_file, strict_json

EVIDENCE_SHA = 'a87736b70309da8f947f6b56d7ee6cd7d1d1cadb9e9040b1a5bb1b7cb0877c27'

def generate(raw):
    if hashlib.sha256(raw).hexdigest() != EVIDENCE_SHA:
        raise ValueError('Expected the verified 33-entry Atomic evidence')
    source = strict_json(raw)
    if source['target'] != '26.3' or source['counts'] != {'concrete':16,'terracotta':17} or source['runnable'] is not False:
        raise ValueError('Unexpected scope or test status')
    blocks = []
    for row in source['entries']:
        aid = row['atomic_id']
        if (row['shape'],row['interaction_shape'],row['drop'],row['java_break_time_ticks']) != (
                'full','empty',{'count':1,'item':aid},None):
            raise ValueError('Unexpected shared-cube evidence ' + aid)
        blocks.append(dict(
            block_key=aid, java_key=row['place_state'], item_key=row['drop']['item'],
            texture=row['art_key_hint'], family=row['family'], hardness=row['hardness'],
            blast_resistance=row['blast_resistance'], minimum_tool=row['minimum_tool_for_drop'],
            stack=row['maximum_stack'], blocked_light=row['blocked_light'],
            emitted_light=row['emitted_light'], break_ticks=None,
        ))
    return {'schema':'atomic-shared-cubes-v1','target':'26.3','model':'atomic:model/full_cube',
            'blocks':sorted(blocks,key=lambda row:row['block_key'])}

def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('pinned_cubes',type=Path); cli.add_argument('output',type=Path)
    opt=cli.parse_args()
    formatted=json.dumps(generate(bounded_file(opt.pinned_cubes,512*1024)),sort_keys=True,separators=(',',':'))+'\n'
    with opt.output.open('x') as out:out.write(formatted)
if __name__=='__main__':main()
