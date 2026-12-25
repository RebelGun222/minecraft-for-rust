import copy, hashlib, io, json, tempfile, unittest, zipfile
from preview17_baseline import *

class Exact17Tests(unittest.TestCase):
    def setUp(self):
        self.pin=json.loads(PIN.read_text());self.pe=b'MZsynthetic test bytes'
        out=io.BytesIO()
        with zipfile.ZipFile(out,'w') as z:z.writestr(NAME,self.pe)
        self.zip=out.getvalue(); self.b=Baseline(17,hashlib.sha256(self.pe).hexdigest(),len(self.pe),COMMIT,456,RUN,hashlib.sha256(self.zip).hexdigest(),len(self.zip))
        self.run={'id':RUN,'head_sha':COMMIT,'path':WORKFLOW,'status':'completed','conclusion':'success','repository':{'id':RID},'head_repository':{'id':RID}}
        self.metadata={'id':self.b.artifact,'name':f'Atomic-integration-{COMMIT}-windows-x64','size_in_bytes':self.b.zip_size,'digest':'sha256:'+self.b.zip_sha,'archive_download_url':self.b.zip_url,'expired':False,'workflow_run':{'id':RUN,'head_sha':COMMIT,'repository_id':RID,'head_repository_id':RID}}
    def test_real_archived_pin_exact(self):
        actual=load_pin(PIN.read_text())
        self.assertEqual((actual.artifact,actual.size,actual.sha,actual.zip_size,actual.zip_sha),
            (17868325825,7995904,'1e210c686f0dc6563afddcccf49ef2f17a8c328b061c37c577be3d2a69c5a8cf',
             2502235,'2bb4fb727f2b44cde45d48168ec88919dfdf8ef09b62160da8d725f71d4b653a'))
    def test_pending_or_unpinned_refused(self):
        for k,v in [('status','pending'),('commit','0'*40),('tree','0'*40),('run',1),('artifact',None),('pe_size',True),('zip_sha256','-'),('artifact',17868325826),('pe_size',7995905),('zip_size',2502236),('pe_sha256','0'*64),('zip_sha256','0'*64)]:
            p=dict(self.pin);p[k]=v
            with self.subTest(k=k),self.assertRaises(ValueError):load_pin(json.dumps(p))
    def test_exact_official_artifact_positive_and_no_release_fallback(self):
        urls=[]
        def fetch(url,cap):
            urls.append(url)
            if url.endswith(f'/runs/{RUN}'):return json.dumps(self.run).encode()
            if url.endswith('/artifacts?per_page=100'):return json.dumps({'total_count':2,'artifacts':[self.metadata,{'name':'screenshot'}]}).encode()
            if url.endswith(f'/artifacts/{self.b.artifact}'):return json.dumps(self.metadata).encode()
            if url==self.b.zip_url:return self.zip
            self.fail(f'unexpected URL: {url}')
        self.assertEqual(obtain(self.b,fetch),self.pe)
        self.assertEqual(len(urls),4)
    def test_failed_or_wrong_run(self):
        for k,v in [('conclusion','failure'),('status','in_progress'),('path','other.yml'),('head_sha','other'),('head_repository',{'id':1})]:
            r=dict(self.run);r[k]=v
            with self.subTest(k=k),self.assertRaises(ValueError):validate_run(r,self.b)
    def test_artifact_unique_and_metadata_exact(self):
        for bad in [{'total_count':2,'artifacts':[self.metadata]}, {'total_count':2,'artifacts':[self.metadata,self.metadata]}, {'total_count':1,'artifacts':[dict(self.metadata,id=999)]}, {'total_count':1,'artifacts':[dict(self.metadata,digest='sha256:'+'0'*64)]}, {'total_count':1,'artifacts':[dict(self.metadata,expired=True)]}]:
            with self.subTest(bad=bad),self.assertRaises(ValueError):validate_artifact_list(bad,self.b)
    def test_only_disposable_runner_output(self):
        with tempfile.TemporaryDirectory() as root:
            root=Path(root);env={'GITHUB_ACTIONS':'true','RUNNER_TEMP':str(root)}
            target=root/'history-17'/NAME
            # The Windows runner's TEMP can contain an 8.3 name. The production
            # helper returns the canonical path. Verify both its exact location
            # and what a new exclusive write through it actually reaches.
            actual = checked_output(target, env)
            self.assertEqual(actual, root.resolve(strict=True) / 'history-17' / NAME)
            self.assertFalse(target.exists())
            actual.parent.mkdir()
            with actual.open('xb') as f:
                f.write(self.pe)
            self.assertTrue(target.samefile(actual))
            self.assertEqual(target.read_bytes(), self.pe)
            self.assertEqual(checked_output(target, env), actual)
            with self.assertRaises(FileExistsError):
                actual.open('xb')
            actual.unlink()
            actual.parent.rmdir()
            for wrong in (root/'history-12'/NAME, root/'history-17'/'another.exe',
                          root/'history-17'/'nested'/NAME, root/'sibling'/'history-17'/NAME):
                with self.subTest(path=wrong), self.assertRaises(ValueError):
                    checked_output(wrong, env)
            with self.assertRaises(ValueError):checked_output(root/NAME,env)
            with self.assertRaises(ValueError):checked_output(target,{})
            # Unix tests exercise a real symlink. Windows CI need not have
            # privilege to create one; the native witness rejects reparse attrs.
            if os.name!='nt':
                # Exercise a genuine alternate spelling even on Linux.
                alias = root / 'runner-alias'
                alias.symlink_to(root, target_is_directory=True)
                supplied = alias / 'history-17' / NAME
                self.assertNotEqual(supplied, actual)
                self.assertEqual(checked_output(supplied, dict(env, RUNNER_TEMP=str(alias))), actual)
                alias.unlink()
                outside=root/'elsewhere';outside.mkdir();(root/'history-17').symlink_to(outside,target_is_directory=True)
                with self.assertRaises(ValueError):checked_output(target,env)
    def test_archive_byte_mismatch(self):
        with self.assertRaises(ValueError):unpack(self.zip[:-1],self.b)
        with self.assertRaises(ValueError):unpack(self.zip+b'x',self.b)

if __name__=='__main__':unittest.main()
