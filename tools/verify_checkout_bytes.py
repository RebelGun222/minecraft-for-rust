"""Compare EVERY indexed Git blob with a real Windows-style Git checkout.

No expected source hash or payload is rewritten. Uses two temp-only requests:
actual Git smudge with core.autocrlf=true and Git's original blob stream.
Current working copies, credentials, branches and Git configuration stay untouched.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile


def git(root, *args, data=None):
    return subprocess.run(['git', '-C', str(root), *args], input=data, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, check=True).stdout


def verify(root):
    root = Path(root).resolve()
    entries = []
    for row in git(root, 'ls-files', '--stage', '-z').split(b'\x00'):
        if not row:
            continue
        meta, name = row.split(b'\t', 1)
        mode, oid, stage = meta.split()
        name = name.decode('utf-8')
        if mode not in (b'100644', b'100755') or stage != b'0' or Path(name).is_absolute() or '..' in Path(name).parts:
            raise ValueError(f'Unsupported indexed entry: {name}')
        entries.append((name, oid))
    if not entries:
        raise ValueError('Empty Git index')
    data = git(root, 'cat-file', '--batch', data=b''.join(oid + b'\n' for _, oid in entries))
    pos = 0
    mismatches = []
    by_ext = {}
    total = 0
    with tempfile.TemporaryDirectory(prefix='atomic-checkout-bytes-') as folder:
        # git checkout-index requires the slash; only the private temporary
        # prefix is populated (no git reset, second checkout in worktree, etc.).
        git(root, '-c', 'core.autocrlf=true', '-c', 'core.eol=crlf', 'checkout-index', '--all',
            '--prefix=' + Path(folder).absolute().as_posix() + '/')
        for name, oid in entries:
            end = data.index(b'\n', pos)
            header_oid, kind, n = data[pos:end].split()
            if header_oid != oid or kind != b'blob':
                raise ValueError(f'Unexpected Git object for {name}')
            n = int(n); start = end + 1; pos = start + n + 1
            if data[pos - 1:pos] != b'\n':
                raise ValueError(f'Incomplete Git object for {name}')
            original = memoryview(data)[start:start+n]
            f = Path(folder) / name
            if f.is_symlink() or not f.is_file():
                raise ValueError(f'Missing/nonregular checkout: {name}')
            actual = f.read_bytes()
            if actual != original:
                mismatches.append((name, hashlib.sha256(original).hexdigest(),
                                   hashlib.sha256(actual).hexdigest()))
            total += n
            key = Path(name).suffix or '[extensionless]'
            by_ext[key] = by_ext.get(key, 0) + 1
    if pos != len(data):
        raise ValueError('Trailing Git bytes')
    if mismatches:
        raise ValueError('Windows-style Git checkout differs: ' +
                         '; '.join(f'{p} expected={a}, actual={b}' for p,a,b in mismatches))
    return dict(files=len(entries), bytes=total, extensions=dict(sorted(by_ext.items())))


if __name__ == '__main__':
    import json
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[1])
    print(json.dumps(verify(parser.parse_args().repo), sort_keys=True))
