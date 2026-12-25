import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from verify_checkout_bytes import verify

class CheckoutBytes(unittest.TestCase):
    def test_real_git_conversion_positive_negative_and_unknown_binary(self):
        with tempfile.TemporaryDirectory(prefix='atomic-raw-controls-') as tmp:
            root=Path(tmp)
            run=lambda *args: subprocess.run(['git','-C',str(root),*args],check=True,
                                              stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            run('init','-q')
            # Reproduce #16: pin the matrix but not the referenced source table.
            (root/'.gitattributes').write_bytes(b'.gitattributes text eol=lf\nmatrix.json text eol=lf\n')
            table=b'{"version":26}\n'; raw=b'text-looking binary\r\n\xff\n'
            (root/'catalog-v1.json').write_bytes(table)
            (root/'matrix.json').write_bytes(b'{}\n')
            (root/'sample.bin').write_bytes(raw)
            run('-c','core.autocrlf=false','add','--','.')
            with self.assertRaisesRegex(ValueError,r'catalog-v1\.json expected='):
                verify(root)
            # Same original index blobs for data and binary, no loose fixture rewrite.
            (root/'.gitattributes').write_bytes(b'* -text\n.gitattributes text eol=lf\n*.json text eol=lf\n')
            run('-c','core.autocrlf=false','add','--','.gitattributes')
            self.assertEqual(verify(root)['files'],4)
            self.assertEqual((root/'catalog-v1.json').read_bytes(),table)
            self.assertEqual((root/'sample.bin').read_bytes(),raw)
