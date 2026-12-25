"""CI-only: obtain the exact Windows Preview #5 distributed for playtesting.

No game assets, installation or execution. Only a fixed, content-addressed EXE
may be written. The real prior executable is never synthesized by recompilation.
"""
import argparse
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
from urllib import error, parse, request
import zipfile

REPO = 'RebelGun222/minecraft-for-rust'
NAME = 'Atomic-26.4-Preview.exe'
TAG = 'atomic-integration-26.4-win-5'
SHA = 'e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef'
SIZE = 6068224
COMMIT = 'd437285474c77a8c89e9726ca3caef72bc4ecdae'
AID, RUN, RID = 17860420250, 51812331190, 1502503760
ZIP_SHA = '9d4e587c029a069ffd60808310cc6d9fe0405806a8b86bf5cf192b83d17bf677'
ZIP_SIZE = 2026796
API = f'https://api.github.com/repos/{REPO}'
ZIP_URL = f'{API}/actions/artifacts/{AID}/zip'
RELEASE_URL = f'https://github.com/{REPO}/releases/download/{TAG}/{NAME}'

def check(cond, message):
    if not cond:
        raise ValueError(message)

def bounded(data, size, digest, what):
    check(len(data) == size and hashlib.sha256(data).hexdigest() == digest,
          f'{what}: wrong length or SHA-256')
    return data

def unpack(data):
    bounded(data, ZIP_SIZE, ZIP_SHA, 'historical CI archive')
    with zipfile.ZipFile(BytesIO(data)) as archive:
        entries = archive.infolist()
        check(len(entries) == 1 and entries[0].filename == NAME and
              entries[0].file_size == SIZE, 'unexpected historical ZIP entry')
        with archive.open(entries[0]) as src:
            return bounded(src.read(SIZE+1), SIZE, SHA, 'historical EXE')

def validate_metadata(a):
    w = a.get('workflow_run', {})
    check((a.get('id'), a.get('name'), a.get('size_in_bytes'), a.get('digest'),
           a.get('archive_download_url')) ==
          (AID, f'Atomic-integration-{COMMIT}-windows-x64', ZIP_SIZE,
           'sha256:'+ZIP_SHA, ZIP_URL), 'unexpected artifact identity')
    check((w.get('id'), w.get('head_sha'), w.get('repository_id'), w.get('head_repository_id')) ==
          (RUN, COMMIT, RID, RID), 'unexpected historical workflow or repository')
    check(a.get('expired') is False, 'Preview #5 artifact expired; preserve the exact EXE using the separately approved matching prerelease; do not rebuild or retag different bytes')

def release_asset(a):
    check(a.get('tag_name')==TAG and a.get('draft') is False and a.get('prerelease') is True,
          'expected a published isolated prerelease')
    files = [x for x in a.get('assets',[]) if x.get('name') == NAME]
    check(len(files)==1 and (files[0].get('state'), files[0].get('size'),
          files[0].get('digest'), files[0].get('browser_download_url')) ==
          ('uploaded', SIZE, 'sha256:'+SHA, RELEASE_URL), 'unexpected historical prerelease asset')
    return RELEASE_URL

def valid_origin(url):
    p = parse.urlsplit(url)
    return (p.scheme=='https' and p.port in (None,443) and p.username is None and
            p.password is None and p.hostname is not None and
            (p.hostname in ('github.com','api.github.com') or
             p.hostname.endswith(('.githubusercontent.com','.blob.core.windows.net'))))

class NoRedirect(request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None

def read(url, limit, missing_ok=False):
    opener = request.build_opener(NoRedirect())
    for _ in range(5):
        check(valid_origin(url),'untrusted GitHub download origin')
        headers = {'User-Agent':'Atomic-Preview-Historical-CI'}
        if parse.urlsplit(url).hostname == 'api.github.com':
            headers.update(Accept='application/vnd.github+json')
            token = os.environ.get('ATOMIC_CI_READ_TOKEN')
            if token:
                headers['Authorization'] = 'Bearer '+token
        try:
            with opener.open(request.Request(url, headers=headers), timeout=45) as f:
                data = f.read(limit+1)
                check(len(data)<=limit, 'GitHub response exceeds size limit')
                return data
        except error.HTTPError as e:
            if e.code in (301,302,303,307,308):
                location = e.headers.get('Location')
                check(location, 'GitHub redirect missing location')
                url = parse.urljoin(url,location)
                continue
            if e.code == 404 and missing_ok:
                return None
            if e.code in (404,410):
                raise ValueError('Historical Preview #5 unavailable; keep the exact distributed EXE in an approved matching prerelease; do not substitute a rebuilt binary') from None
            # Never include signed URLs, credentials or opaque response text.
            raise ValueError(f'GitHub returned HTTP {e.code}') from None
    raise ValueError('too many redirects')

def obtain(fetch=read):
    raw = fetch(f'{API}/releases/tags/{TAG}', 128*1024, True)
    if raw is not None:
        url=release_asset(json.loads(raw))
        return bounded(fetch(url,SIZE), SIZE, SHA, 'historical release EXE'), 'pinned prerelease'
    validate_metadata(json.loads(fetch(f'{API}/actions/artifacts/{AID}', 32*1024)))
    return unpack(fetch(ZIP_URL, ZIP_SIZE)), 'pinned Actions artifact #5'

if __name__ == '__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--output', required=True,type=Path)
    ap.add_argument('--verified-local-zip',type=Path, help='optional offline integrity check of historical artifact')
    args=ap.parse_args()
    check(args.output.name == NAME,'keep the dedicated preview EXE filename')
    if args.verified_local_zip:
        with args.verified_local_zip.open('rb') as z: data=unpack(z.read(ZIP_SIZE+1))
        source='pinned local archive'
    else:
        data,source=obtain()
    args.output.parent.mkdir(exist_ok=True,parents=True)
    with args.output.open('xb') as f: f.write(data)
    print(f'Historical Preview #5 verified: {source}; {SIZE} bytes; SHA-256 {SHA}')
