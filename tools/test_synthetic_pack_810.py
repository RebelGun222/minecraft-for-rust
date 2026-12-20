from pathlib import Path
import struct
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

from synthetic_pack_810 import CANONICAL, CONTENTS, DUPLICATE, PREFIX, generate


class SyntheticPackTest(unittest.TestCase):
    def test_exact_key_roster_and_deterministic_pngs(self):
        with TemporaryDirectory() as where:
            folder = Path(where)
            self.assertEqual(generate(folder, "full"), generate(folder, "full"))
            with ZipFile(folder / CANONICAL) as canonical, ZipFile(folder / DUPLICATE) as alternate:
                self.assertEqual(canonical.testzip(), None)
                self.assertEqual(
                    set(canonical.namelist()),
                    {"pack.mcmeta", PREFIX + "gui/logo.png"}
                    | {PREFIX + key + ".png" for key in CONTENTS},
                )
                coal = PREFIX + "block/coal_ore.png"
                self.assertNotEqual(canonical.read(coal), alternate.read(coal))
                self.assertEqual(struct.unpack(">II", canonical.read(coal)[16:24]), (32, 32))

    def test_partial_has_one_malformed_and_one_missing_but_other_pixels_survive(self):
        with TemporaryDirectory() as where:
            folder = Path(where)
            generate(folder, "partial")
            with ZipFile(folder / CANONICAL) as pack:
                self.assertNotIn(PREFIX + "item/raw_iron.png", pack.namelist())
                self.assertEqual(pack.read(PREFIX + "block/cobblestone.png"), b"synthetic invalid image")
                self.assertTrue(pack.read(PREFIX + "item/coal.png").startswith(b"\x89PNG"))


if __name__ == "__main__":
    unittest.main()
