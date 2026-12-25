"""CI-only: obtain exact pinned Windows Preview #5 or #12 distributed for playtesting.

No game assets, installation or execution. Only a fixed, content-addressed EXE
may be written. The real prior executable is never synthesized by recompilation.
"""
import argparse
from dataclasses import dataclass
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
from urllib import error, parse, request
import zipfile

REPO = 'RebelGun222/minecraft-for-rust'
NAME = 'Atomic-26.4-Preview.exe'
API = f'https://api.github.com/repos/{REPO}'
RID = 1502503760

@dataclass(frozen=True)
class Baseline:
    build: int
    sha: str
    size: int
    commit: str
    artifact: int
    run: int
    zip_sha: str
    zip_size: int

    @property
    def tag(self): return f'atomic-integration-26.4-win-{self.build}'
    @property
    def zip_url(self): return f'{API}/actions/artifacts/{self.artifact}/zip'
    @property
    def release_url(self): return f'https://github.com/{REPO}/releases/download/{self.tag}/{NAME}'

BASELINES = {
    5: Baseline(5, 'e2cbf4b711857d0bbf7ba52028fa7ff0487106f663b8b9acdfb957c4c634dcef', 6068224,
                'd437285474c77a8c89e9726ca3caef72bc4ecdae', 17860420250, 51812331190,
                '9d4e587c029a069ffd60808310cc6d9fe0405806a8b86bf5cf192b83d17bf677', 2026796),
    12: Baseline(12, '6635f4a84397c769862c371fbafc777b147afad8aa4756addfe8adcf61fcce57', 7800320,
                 'cec5e496150f8c376399518aaa91841d582af1fd', 17864695977, 51823681070,
                 '4d97009787a56bb4a3910e3a10e36a50241e13e5a6df7cad6aa651b8b8dc9631', 2429858),
}
# Frozen #5 default API remains compatible with its existing tests/callers.
_DEFAULT = BASELINES[5]
TAG, SHA, SIZE, COMMIT = _DEFAULT.tag, _DEFAULT.sha, _DEFAULT.size, _DEFAULT.commit
AID, RUN = _DEFAULT.artifact, _DEFAULT.run
ZIP_SHA, ZIP_SIZE, ZIP_URL, RELEASE_URL = _DEFAULT.zip_sha, _DEFAULT.zip_size, _DEFAULT.zip_url, _DEFAULT.release_url

def check(cond, message):
    if not cond:
        raise ValueError(message)

def bounded(data, size, digest, what):
    check(len(data) == size and hashlib.sha256(data).hexdigest() == digest,
          f'{what}: wrong length or SHA-256')
    return data

def unpack(data, baseline=_DEFAULT):
    bounded(data, baseline.zip_size, baseline.zip_sha, 'historical CI archive')
    with zipfile.ZipFile(BytesIO(data)) as archive:
        entries = archive.infolist()
        check(len(entries) == 1 and entries[0].filename == NAME and
              entries[0].file_size == baseline.size, 'unexpected historical ZIP entry')
        with archive.open(entries[0]) as src:
            return bounded(src.read(baseline.size+1), baseline.size, baseline.sha, 'historical EXE')

def validate_metadata(a, baseline=_DEFAULT):
    w = a.get('workflow_run', {})
    check((a.get('id'), a.get('name'), a.get('size_in_bytes'), a.get('digest'),
           a.get('archive_download_url')) ==
          (baseline.artifact, f'Atomic-integration-{baseline.commit}-windows-x64', baseline.zip_size,
           'sha256:'+baseline.zip_sha, baseline.zip_url), 'unexpected artifact identity')
    check((w.get('id'), w.get('head_sha'), w.get('repository_id'), w.get('head_repository_id')) ==
          (baseline.run, baseline.commit, RID, RID), 'unexpected historical workflow or repository')
    check(a.get('expired') is False, f'Preview #{baseline.build} artifact expired; preserve the exact EXE using the separately approved matching prerelease; do not rebuild or retag different bytes')

def release_asset(a, baseline=_DEFAULT):
    check(a.get('tag_name')==baseline.tag and a.get('draft') is False and a.get('prerelease') is True,
          'expected a published isolated prerelease')
    files = [x for x in a.get('assets',[]) if x.get('name') == NAME]
    check(len(files)==1 and (files[0].get('state'), files[0].get('size'),
          files[0].get('digest'), files[0].get('browser_download_url')) ==
          ('uploaded', baseline.size, 'sha256:'+baseline.sha, baseline.release_url), 'unexpected historical prerelease asset')
    return baseline.release_url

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
                raise ValueError('Historical Preview unavailable; keep the exact distributed EXE in an approved matching prerelease; do not substitute a rebuilt binary') from None
            # Never include signed URLs, credentials or opaque response text.
            raise ValueError(f'GitHub returned HTTP {e.code}') from None
    raise ValueError('too many redirects')

def obtain(fetch=read, baseline=_DEFAULT):
    raw = fetch(f'{API}/releases/tags/{baseline.tag}', 128*1024, True)
    if raw is not None:
        url=release_asset(json.loads(raw), baseline)
        return bounded(fetch(url,baseline.size), baseline.size, baseline.sha, 'historical release EXE'), 'pinned prerelease'
    validate_metadata(json.loads(fetch(f'{API}/actions/artifacts/{baseline.artifact}', 32*1024)), baseline)
    return unpack(fetch(baseline.zip_url, baseline.zip_size), baseline), f'pinned Actions artifact #{baseline.build}'

if __name__ == '__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--build', type=int, choices=sorted(BASELINES), default=5)
    ap.add_argument('--output', required=True,type=Path)
    ap.add_argument('--verified-local-zip',type=Path, help='optional offline integrity check of historical artifact')
    args=ap.parse_args()
    baseline=BASELINES[args.build]
    check(args.output.name == NAME,'keep the dedicated preview EXE filename')
    if args.verified_local_zip:
        with args.verified_local_zip.open('rb') as z: data=unpack(z.read(baseline.zip_size+1), baseline)
        source='pinned local archive'
    else:
        data,source=obtain(baseline=baseline)
    args.output.parent.mkdir(exist_ok=True,parents=True)
    with args.output.open('xb') as f: f.write(data)
    print(f'Historical Preview #{baseline.build} verified: {source}; {baseline.size} bytes; SHA-256 {baseline.sha}')
