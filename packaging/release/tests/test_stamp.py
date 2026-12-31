import importlib.util
from pathlib import Path
import os
import subprocess
from unittest.mock import patch
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("stamp", ROOT / "packaging/release/stamp.py")
stamp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stamp)


class StampTests(unittest.TestCase):
    def test_stamps_only_the_application_version(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Cargo.toml").write_text('[package]\nname = "ovenbird"\nversion = "0.8.0"\n')
            (root / "Cargo.lock").write_text('[[package]]\nname = "ovenbird"\nversion = "0.8.0"\n'
                                            '[[package]]\nname = "other"\nversion = "0.8.0"\n')
            (root / "meson.build").write_text(
                "project('ovenbird', 'rust', version: '0.8.0', meson_version: '>= 1.2.0')\n")
            (root / "data").mkdir()
            (root / "data/io.github.diegopn.ovenbird.metainfo.xml").write_text(
                'https://raw.githubusercontent.com/diegopn/ovenbird/develop/data/screenshots/store/editor.png\n'
                '  <releases>\n    <release version="0.8.0" date="2026-12-29"/>\n  </releases>')
            revision = "a" * 40
            stamp.stamp(root, "0.8.42", b"public key", revision=revision)
            self.assertIn('version = "0.8.42"', (root / "Cargo.toml").read_text())
            self.assertIn('name = "other"\nversion = "0.8.0"', (root / "Cargo.lock").read_text())
            self.assertIn("version: '0.8.42'", (root / "meson.build").read_text())
            self.assertIn('version="0.8.42"', (
                root / "data/io.github.diegopn.ovenbird.metainfo.xml").read_text())
            self.assertIn(f"/ovenbird/{revision}/data/screenshots/", (
                root / "data/io.github.diegopn.ovenbird.metainfo.xml").read_text())
            repo = root / "packaging/linux-repository"
            self.assertEqual((repo / "ovenbird.asc").read_bytes(), b"public key")
            self.assertIn("Signed-By: /usr/share/keyrings/ovenbird-archive-keyring.asc",
                          (repo / "ovenbird.sources").read_text())
            self.assertIn("gpgcheck=1", (repo / "ovenbird.repo").read_text())

    def test_reads_checkout_with_different_owner(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            subprocess.run(["git", "init", "-q", str(root)], check=True)
            with patch.dict(os.environ, {"GIT_TEST_ASSUME_DIFFERENT_OWNER": "1"}):
                self.assertEqual(Path(stamp.git_output(root, "rev-parse", "--show-toplevel")), root)

    def test_rejects_invalid_versions_before_writing(self):
        for version in ("0.8.65536", "0.8.1-beta", "65535.0.1", "0.8"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                stamp.stamp(Path("missing"), version)

    def test_rejects_invalid_revision_before_writing(self):
        with self.assertRaises(ValueError):
            stamp.stamp(Path("missing"), "0.8.0", revision="develop")


if __name__ == "__main__":
    unittest.main()
