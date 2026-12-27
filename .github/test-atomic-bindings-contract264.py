"""Synthetic contract negative tests; no native completion claim."""
import copy
import unittest
from atomic_bindings_contract264 import visible,expected_controls,DEFAULTS,key_label,verify_pairs
class BindingsContractTests(unittest.TestCase):
    def test_source_registry_has_explicit_utf8_on_a_cp1252_windows_host(self):
        import pathlib,runpy
        from unittest.mock import patch
        read=pathlib.Path.read_text
        def windows_default(path,encoding=None,**kwargs):
            return read(path,encoding=encoding or 'cp1252',**kwargs)
        script=pathlib.Path(__file__).with_name('atomic_bindings_contract264.py')
        with patch.object(pathlib.Path,'read_text',windows_default):
            state=runpy.run_path(str(script))
        self.assertIn('key.sneak',state['REGISTERED'])
    def frame(self,lang,offset):
        rows=[]
        for i,(ident,labels,enabled,_) in enumerate(expected_controls(lang,offset)):
            if i<16:
                k=visible(lang,offset)[i//2]
                detail=key_label(DEFAULTS[k],lang) if i%2==0 else ''
                rect=[278 if i%2==0 else 375,80+20*(i//2),91 if i%2==0 else 61,19]
            else:
                detail='';rect=[88 if i==16 else 244,299,148,30]
            rows.append(dict(id=ident,label=labels[lang],enabled=bool(enabled),detail=detail,rect=rect))
        return rows
    def test_both_languages_all_offsets(self):
        from atomic_bindings_contract264 import order,VISIBLE
        for lang in ('en','ru'):
            for i in range(len(order(lang))-VISIBLE+1):
                verify_pairs(self.frame(lang,i),lang,i)
    def test_legacy_raw_mouse_and_missing_reset_rejected(self):
        rows=self.frame('en',0);rows[0]['detail']='mouse.left'
        with self.assertRaises(AssertionError):verify_pairs(rows,'en',0)
        rows=self.frame('ru',0);rows[0]['label']='Forward'
        with self.assertRaises(AssertionError):verify_pairs(rows,'ru',0)
        rows=self.frame('ru',0);del rows[1]
        with self.assertRaises(AssertionError):verify_pairs(rows,'ru',0)
    def test_wrong_adjacent_reset_and_root_state_rejected(self):
        rows=self.frame('en',0);rows[1]['rect'][1]+=2
        with self.assertRaises(AssertionError):verify_pairs(rows,'en',0)
        rows=self.frame('en',0);rows[0]['detail']='J'
        with self.assertRaises(AssertionError):verify_pairs(rows,'en',0)
        rows[1]['enabled']=True
        with self.assertRaises(AssertionError):verify_pairs(rows,'en',0)
        rows[-2]['enabled']=True;verify_pairs(rows,'en',0)
if __name__=='__main__':unittest.main()
