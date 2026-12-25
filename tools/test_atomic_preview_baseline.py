from pathlib import Path
import unittest
import atomic_preview_baseline as b

class HistoricalPreview(unittest.TestCase):
    def test_explicit_origin_no_http_credentials_or_unrelated_hosts(self):
        for u in (b.API,b.ZIP_URL,b.RELEASE_URL,'https://release-assets.githubusercontent.com/a','https://foo.blob.core.windows.net/a'):
            self.assertTrue(b.valid_origin(u))
        for u in ('http://api.github.com/x','https://user@github.com/x','https://github.com.example.com/x',
                  'https://orb.example.com/x','https://asset.githubusercontent.com:8443/x','file:///tmp/x'):
            self.assertFalse(b.valid_origin(u))
    def test_prerelease_requires_exact_same_payload(self):
        row={'name':b.NAME,'state':'uploaded','size':b.SIZE,'digest':'sha256:'+b.SHA,'browser_download_url':b.RELEASE_URL}
        a={'tag_name':b.TAG,'prerelease':True,'draft':False,'assets':[row]}
        self.assertEqual(b.release_asset(a),b.RELEASE_URL)
        for obj in ({**a,'prerelease':False},{**a,'draft':True},{**a,'assets':[row,row]},
                    {**a,'assets':[{**row,'digest':'sha256:'+'0'*64}]}):
            with self.assertRaises(ValueError): b.release_asset(obj)
    def test_id_repo_run_sha_expiry_all_required(self):
        run={'id':b.RUN,'head_sha':b.COMMIT,'repository_id':b.RID,'head_repository_id':b.RID}
        a={'id':b.AID,'name':f'Atomic-integration-{b.COMMIT}-windows-x64','size_in_bytes':b.ZIP_SIZE,'digest':'sha256:'+b.ZIP_SHA,
           'archive_download_url':b.ZIP_URL,'workflow_run':run,'expired':False}
        b.validate_metadata(a)
        for obj in ({**a,'expired':True},{**a,'id':0},{**a,'workflow_run':{**run,'head_sha':'different'}},
                    {**a,'archive_download_url':'https://example.com'},{**a,'digest':'sha256:'+'0'*64}):
            with self.assertRaises(ValueError): b.validate_metadata(obj)
    def test_corruption_and_wrong_historical_size_are_never_allowed(self):
        for raw in (b'',b'not an archive',bytes(b.ZIP_SIZE)):
            with self.assertRaises(ValueError): b.unpack(raw)
        with self.assertRaises(ValueError): b.bounded(b'123',3,'0'*64,'exe')

    def test_release_offer_and_gui_binary_contract_still_match_preview5_source(self):
        # Pin the two contiguous historical implementation slices, not rewritten
        # Python semantics. Production parser reads the proposed release rows.
        source = (Path(__file__).resolve().parents[1]/'rebel-launcher/src/self_update.rs').read_text(encoding='utf-8')
        for start,end,expected in [
            ('const TAG:','fn true_file(','4643553e1a6accb925dcb456e79860804e7ca4619959d56f1a70dabf2f811d9e'),
            ('fn true_file(','fn token()','e75afa24fc5b9ffcafca6e9ffcbd9637c477b2ebcabb9a1de959eedd8ab50947')]:
            section=source[source.index(start):source.index(end)].encode()
            self.assertEqual(b.hashlib.sha256(section).hexdigest(),expected)

    def test_preview12_pin_and_no_cross_build_substitution(self):
        q=b.BASELINES[12]
        self.assertEqual((q.build,q.size,q.sha,q.zip_size,q.zip_sha,q.commit,q.run,q.artifact),
          (12,7800320,'6635f4a84397c769862c371fbafc777b147afad8aa4756addfe8adcf61fcce57',2429858,
           '4d97009787a56bb4a3910e3a10e36a50241e13e5a6df7cad6aa651b8b8dc9631','cec5e496150f8c376399518aaa91841d582af1fd',51823681070,17864695977))
        run={'id':q.run,'head_sha':q.commit,'repository_id':b.RID,'head_repository_id':b.RID}
        a={'id':q.artifact,'name':f'Atomic-integration-{q.commit}-windows-x64','size_in_bytes':q.zip_size,'digest':'sha256:'+q.zip_sha,
           'archive_download_url':q.zip_url,'workflow_run':run,'expired':False}
        b.validate_metadata(a,q)
        for bad in ({**a,'expired':True},{**a,'id':b.AID},{**a,'workflow_run':{**run,'head_sha':b.COMMIT}},
                    {**a,'workflow_run':{**run,'id':b.RUN}},{**a,'workflow_run':{**run,'repository_id':0}},
                    {**a,'digest':'sha256:'+b.ZIP_SHA},{**a,'archive_download_url':b.ZIP_URL},{**a,'size_in_bytes':b.ZIP_SIZE}):
            with self.assertRaises(ValueError): b.validate_metadata(bad,q)
        with self.assertRaises(ValueError): b.validate_metadata(a) # #5 default cannot accept #12
        row={'name':b.NAME,'state':'uploaded','size':q.size,'digest':'sha256:'+q.sha,'browser_download_url':q.release_url}
        rel={'tag_name':q.tag,'prerelease':True,'draft':False,'assets':[row]}
        self.assertEqual(b.release_asset(rel,q),q.release_url)
        for bad in ({**rel,'tag_name':b.TAG},{**rel,'draft':True},{**rel,'prerelease':False},
                    {**rel,'assets':[row,row]},{**rel,'assets':[{**row,'digest':'sha256:'+b.SHA}]},
                    {**rel,'assets':[{**row,'size':b.SIZE}]},{**rel,'assets':[{**row,'browser_download_url':b.RELEASE_URL}]}):
            with self.assertRaises(ValueError): b.release_asset(bad,q)
        with self.assertRaises(ValueError): b.release_asset(rel)
        for raw in (b'',bytes(q.zip_size),bytes(b.ZIP_SIZE)):
            with self.assertRaises(ValueError): b.unpack(raw,q)

    def test_preview12_fetch_never_falls_back_from_wrong_release_or_artifact(self):
        q=b.BASELINES[12];calls=[]
        def wrong_release(url,limit,missing_ok=False):
            calls.append(url)
            if len(calls)!=1: self.fail('wrong release must not fall through')
            return b'{"tag_name":"atomic-integration-26.4-win-5","prerelease":true,"draft":false}'
        with self.assertRaises(ValueError): b.obtain(wrong_release,q)
        self.assertEqual(calls,[f'{b.API}/releases/tags/{q.tag}'])
        calls=[]
        def wrong_artifact(url,limit,missing_ok=False):
            calls.append(url)
            if len(calls)==1:return None
            if len(calls)==2:return b'{"id":17860420250}'
            self.fail('wrong artifact must not download archive')
        with self.assertRaises(ValueError): b.obtain(wrong_artifact,q)
        self.assertEqual(calls,[f'{b.API}/releases/tags/{q.tag}',f'{b.API}/actions/artifacts/{q.artifact}'])
