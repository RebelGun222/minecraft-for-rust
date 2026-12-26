"""Extract only equipped slot and numeric armor points from the pinned open Go reference.
Usage: python3 tools/atomic264_armor.py path/to/items_gen.go > atomic-client/assets/armor-26.4.json
"""
from pathlib import Path
import hashlib
import json
import re
import sys

PIN = '5096999023c9363c4e425b7e881be11b0d4494a2cc25742556f9f51dc5a31367'
def build(path):
    data = Path(path).read_bytes()
    if hashlib.sha256(data).hexdigest() != PIN:
        raise ValueError('unexpected go-mclib items source')
    source = data.decode()
    result = []
    for material in ('copper', 'iron', 'golden', 'diamond'):
        for piece, slot in zip(('helmet','chestplate','leggings','boots'), ('head','chest','legs','feet')):
            key = 'minecraft:' + material + '_' + piece
            row, = re.findall(r'^\t\d+: \{ // '+key+r'\n(.*?)^\t\},$', source, re.M|re.S)
            point, = re.findall(r'\{Type: "minecraft:armor", Amount: (\d+), ID: "[^"]+", Operation: "add_value", Slot: "'+slot+r'"\}', row)
            wear, = re.findall(r'^\s*MaxDamage:\s*(\d+),$',row,re.M)
            if (not re.search(r'Equippable:\s*&Equippable\{Slot: "'+slot+'"',row)
                or not re.search(r'MaxStackSize:\s*1,',row) or not (0 < int(point) <= 8)):
                raise ValueError('mismatch for '+key)
            result.append([key,slot,int(point),int(wear)])
    return result
if __name__=='__main__':
    print('[\n'+',\n'.join('  '+json.dumps(row) for row in build(sys.argv[1]))+'\n]')
