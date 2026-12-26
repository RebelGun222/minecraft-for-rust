"""No rebuild: approve precisely the PE compiled AND played in the matrix."""
import hashlib
import json
from pathlib import Path
import re
import struct
import sys

def verify(root, source, build):
    root = Path(root)
    if not re.fullmatch('[0-9a-f]{40}', source) or not re.fullmatch('[1-9][0-9]*', build):
        raise ValueError('invalid expected source or build')
    want = f'Atomic-Preview-26.4-{source[:8]}.exe'
    if sorted(f.name for f in root.iterdir()) != sorted((want,'binary-receipt.json')):
        raise ValueError('handoff must contain exactly the game executable and its receipt')
    files=[root/want, root/'binary-receipt.json']
    if any(not f.is_file() or f.is_symlink() for f in files):
        raise ValueError('handoff must consist only of regular files')
    data=files[0].read_bytes()
    if len(data)<256 or data[:2]!=b'MZ':
        raise ValueError('not a Windows executable')
    base,=struct.unpack_from('<I',data,60)
    if base<64 or base+26>len(data) or data[base:base+4]!=b'PE\x00\x00':
        raise ValueError('missing PE signature')
    machine,=struct.unpack_from('<H',data,base+4)
    magic,=struct.unpack_from('<H',data,base+24)
    if (machine,magic)!=(0x8664,0x20b):
        raise ValueError('not an AMD64 PE32+ executable')
    expected={'source':source,'build':build,'file':want,'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()}
    receipt=json.loads(files[1].read_bytes().decode('utf-8-sig'))
    if receipt!=expected:
        raise ValueError('game-tested receipt does not match the delivered bytes')
    print(f'SOURCE={source} BUILD={build} SHA256={expected["sha256"]} BYTES={len(data)} FILE={want}')
    return expected

if __name__=='__main__':
    verify(*sys.argv[1:])
