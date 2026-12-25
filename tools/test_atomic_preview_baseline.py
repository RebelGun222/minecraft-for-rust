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
