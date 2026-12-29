import importlib.util
import json
import struct
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "packaging/metadata"))
import sync


class MetadataTests(unittest.TestCase):
    def setUp(self):
        self.metadata = sync.read_config()

    def test_assets_and_wiring(self):
        sync.check_assets(self.metadata)
        sync.check_wiring(self.metadata)

    def test_generated_files_are_current(self):
        for path, expected in sync.outputs(self.metadata).items():
            with self.subTest(path=path):
                self.assertEqual((ROOT / path).read_text(encoding="utf-8"), expected)

    def test_appstream_content(self):
        root = ET.parse(ROOT / sync.META).getroot()
        self.assertEqual(root.findtext("name"), self.metadata["name"])
        self.assertEqual(root.findtext("summary"), self.metadata["summary"])
        self.assertEqual(root.findtext("project_license"), self.metadata["license"])
        self.assertEqual([x.text for x in root.findall("description/ul/li")],
                         self.metadata["features"])
        self.assertEqual(len(root.findall("screenshots/screenshot")), len(self.metadata["screenshots"]))

    def test_flatpark_description_keeps_package_details(self):
        original = (ROOT / sync.META).read_text(encoding="utf-8")
        generated = ET.fromstring(sync.appstream_text(self.metadata, original, flatpark=True))
        paragraphs = [p.text for p in generated.findall("description/p")]
        self.assertEqual(paragraphs[:2], [self.metadata["intro"], self.metadata["flatpark_note"]])
        self.assertNotIn(self.metadata["flatpark_note"],
                         [p.text for p in ET.fromstring(original).findall("description/p")])

    def test_native_windows_icon(self):
        with tempfile.TemporaryDirectory() as directory:
            icon = Path(directory) / "ovenbird.ico"
            subprocess.run([sys.executable, str(ROOT / "packaging/metadata/icons.py"), "ico", str(icon)], check=True)
            data = icon.read_bytes()
            self.assertEqual(data, (ROOT / self.metadata["windows_icon"]).read_bytes())
            self.assertEqual(struct.unpack_from("<HHH", data), (0, 1, 3))
            for index in range(3):
                _, _, _, _, _, _, length, offset = struct.unpack_from("<BBBBHHII", data, 6 + index * 16)
                self.assertLessEqual(offset + length, len(data))


if __name__ == "__main__":
    unittest.main()
