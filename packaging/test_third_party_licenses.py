"""Run with python3 -m unittest discover -s packaging."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import third_party_licenses as notices


class PackageNotices(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def test_native_libraries_and_icons_travel_with_their_licenses(self):
        expected = {
            "LICENSE", "icons/LICENSE-lucide.txt", "native/glslang/LICENSE.txt",
            "zstd/COPYING", "fonts/OFL.txt",
        }
        for name in expected | {"icons/catalog.txt", "src/LICENSE", "zstd/README.txt"}:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
        self.assertCountEqual(notices.licence_files(self.root),
                              [self.root / name for name in expected])

    def test_uppercase_license_folders_in_crates_such_as_enum_map(self):
        expected = ["Icons/LICENSE-lucide.txt", "LICENSES/Apache-2.0.txt",
                    "LICENSES/CC0-1.0.txt", "LICENSES/MIT.txt", "LICENSES/fonts.txt"]
        for name in expected + ["LICENSES/README.md", "Icons/catalog.txt"]:
            path = self.root / name
            path.parent.mkdir(exist_ok=True)
            path.touch()
        self.assertEqual(notices.licence_files(self.root),
                         [self.root / name for name in expected])

    def test_dxc_needs_the_version_and_all_three_notices(self):
        names = ("VERSION.txt", "LICENSE-LLVM.txt", "LICENCE-MIT.txt", "ThirdPartyNotices.txt")
        for name in names:
            path = self.root / name
            with self.assertRaisesRegex(SystemExit, name):
                notices.dxc_notices(self.root)
            path.write_bytes(b"\xef\xbb\xbf \r\n")
            with self.assertRaisesRegex(SystemExit, name):
                notices.dxc_notices(self.root)
            path.write_text(name + "\n", encoding="utf-8-sig")
        (self.root / "LICENSE-MS.txt").touch()
        self.assertEqual(notices.dxc_notices(self.root), {n: n for n in names})
