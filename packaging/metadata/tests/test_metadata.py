import importlib.util
import json
import struct
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile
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
        lang = "{http://www.w3.org/XML/1998/namespace}lang"
        self.assertEqual([x.text for x in root.findall("description/ul/li") if lang not in x.attrib],
                         self.metadata["features"])
        self.assertEqual(len(root.findall("screenshots/screenshot")), len(self.metadata["screenshots"]))
        for language, copy in sync.descriptions(self.metadata).items():
            if language == "en":
                continue
            items = [x.text for x in root.findall("description/ul/li") if x.get(lang) == language]
            self.assertEqual(items, copy["features"])
            self.assertIn(copy["intro"], sync.plain_description(self.metadata, language))

    def test_flatpark_uses_shared_description_and_pinned_screenshots(self):
        original = (ROOT / sync.META).read_text(encoding="utf-8")
        revision = "a" * 40
        generated = ET.fromstring(sync.appstream_text(self.metadata, original, flatpark=True, revision=revision))
        self.assertEqual(ET.tostring(generated.find("description")),
                         ET.tostring(ET.fromstring(original).find("description")))
        self.assertTrue(all("/" + revision + "/" in image.text
                            for image in generated.findall("screenshots/screenshot/image")))
        with self.assertRaises(ValueError):
            sync.screenshot_url(self.metadata["screenshots"][0]["url"], "develop")

    def test_store_export_uses_the_same_text_and_images(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "listing.zip"
            sync.export_store(self.metadata, output)
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(archive.read("snap-description.txt").decode().strip(),
                                 sync.plain_description(self.metadata))
                listing = archive.read("listing.md").decode()
                for language in self.metadata["summaries"]:
                    self.assertIn(sync.plain_description(self.metadata, language), listing)
                for shot in self.metadata["screenshots"]:
                    self.assertIn("(" + shot["path"] + ")", listing)
                    self.assertEqual(archive.read(shot["path"]), (ROOT / shot["path"]).read_bytes())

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
