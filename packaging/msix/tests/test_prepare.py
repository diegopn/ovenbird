import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

SPEC = importlib.util.spec_from_file_location(
    "msix_prepare", Path(__file__).resolve().parents[1] / "prepare.py"
)
prepare = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(prepare)


class ManifestTests(unittest.TestCase):
    def test_identity_and_version_are_preserved(self):
        xml = prepare.manifest("Example.Ovenbird", 'CN=Example & Company', 'A "B"',
                               "Ovenbird", "0.7.0", "x64")
        root = ET.fromstring(xml)
        ns = {"p": "http://schemas.microsoft.com/appx/manifest/foundation/windows10"}
        identity = root.find("p:Identity", ns)
        self.assertEqual(identity.attrib["Publisher"], "CN=Example & Company")
        self.assertEqual(identity.attrib["Version"], "1.7.0.0")
        self.assertEqual(identity.attrib["ProcessorArchitecture"], "x64")
        self.assertEqual(root.find("p:Properties/p:PublisherDisplayName", ns).text, 'A "B"')
        visual = root.find(".//{http://schemas.microsoft.com/appx/manifest/uap/windows10}VisualElements")
        self.assertEqual(visual.attrib["Description"], prepare.METADATA["summary"])

    def test_invalid_inputs_are_rejected(self):
        for identity, version, architecture in (
            ("bad name", "1.0.0", "x64"),
            ("Valid.Name", "1.0.0-beta", "x64"),
            ("Valid.Name", "65536.0.0", "x64"),
            ("Valid.Name", "1.0.0", "x86"),
        ):
            with self.subTest(identity=identity, version=version, architecture=architecture):
                with self.assertRaises(ValueError):
                    prepare.manifest(identity, "CN=Example", "Example", "Ovenbird",
                                     version, architecture)
        with self.assertRaises(ValueError):
            prepare.manifest("Valid.Name", "CN=Example", "Example", "Another name", "1.0.0", "x64")

    def test_missing_dependency_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            bundle, system = root / "bundle", root / "system"
            bundle.mkdir()
            system.mkdir()
            (bundle / "ovenbird.exe").touch()
            (system / "kernel32.dll").touch()
            with patch.object(prepare.subprocess, "check_output",
                              return_value="DLL Name: KERNEL32.dll\nDLL Name: missing.dll\n"):
                with self.assertRaisesRegex(RuntimeError, "missing.dll"):
                    prepare.check_dependencies(bundle, system)


if __name__ == "__main__":
    unittest.main()
