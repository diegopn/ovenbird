import importlib.util
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("assemble", ROOT / "packaging/release/assemble.py")
assemble = importlib.util.module_from_spec(spec)
spec.loader.exec_module(assemble)


class AssemblyTests(unittest.TestCase):
    def test_collects_every_distribution_without_store_packages(self):
        artifacts = {
            "ovenbird-deb-amd64": ["ovenbird_0.8.42_amd64.deb"],
            "ovenbird-deb-arm64": ["ovenbird_0.8.42_arm64.deb"],
            "ovenbird-rpm-x86_64": ["ovenbird-0.8.42-1.fc44.x86_64.rpm"],
            "ovenbird-rpm-aarch64": ["ovenbird-0.8.42-1.fc44.aarch64.rpm"],
            "ovenbird-snap-amd64": ["ovenbird_0.8.42_amd64.snap"],
            "ovenbird-snap-arm64": ["ovenbird_0.8.42_arm64.snap"],
            "ovenbird-windows-x86_64": ["Ovenbird-0.8.42-x86_64.exe", "Ovenbird-0.8.42-x86_64.zip"],
            "ovenbird-windows-arm64": ["Ovenbird-0.8.42-arm64.exe", "Ovenbird-0.8.42-arm64.zip"],
            "ovenbird-msix-store-arm64": ["Ovenbird-0.8.42-arm64-store.msix"],
            "ovenbird-msix-store-x86_64": ["Ovenbird-0.8.42-x86_64-store.msix"],
        }
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name, files in artifacts.items():
                (root / name).mkdir()
                for file in files:
                    (root / name / file).touch()
            assemble.collect(root, root / "out", "0.8.42", require_store=True)
            self.assertEqual(len(list((root / "out").iterdir())), 10)
            self.assertFalse(list((root / "out").glob("*.msix")))
            (root / "ovenbird-msix-store-arm64/Ovenbird-0.8.42-arm64-store.msix").unlink()
            assemble.collect(root, root / "without-store", "0.8.42")
            with self.assertRaisesRegex(ValueError, "ovenbird-msix-store-arm64"):
                assemble.collect(root, root / "out", "0.8.42", require_store=True)

    def test_missing_architecture_prevents_publication(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            artifact = root / "ovenbird-deb-amd64"
            artifact.mkdir()
            (artifact / "ovenbird_0.8.42_amd64.deb").touch()
            with self.assertRaisesRegex(ValueError, "ovenbird-deb-arm64"):
                assemble.collect(root, root / "out", "0.8.42")

    def test_rejects_a_package_from_another_version(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            artifact = root / "ovenbird-deb-amd64"
            artifact.mkdir()
            (artifact / "ovenbird_0.8.41_amd64.deb").touch()
            with self.assertRaisesRegex(ValueError, "version"):
                assemble.collect(root, root / "out", "0.8.42")

    def test_rejects_a_package_from_another_architecture(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            artifact = root / "ovenbird-deb-amd64"
            artifact.mkdir()
            (artifact / "ovenbird_0.8.42_arm64.deb").touch()
            with self.assertRaisesRegex(ValueError, "architecture"):
                assemble.collect(root, root / "out", "0.8.42")

    def test_debug_rpm_cannot_replace_the_main_package(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for arch in ("amd64", "arm64"):
                artifact = root / f"ovenbird-deb-{arch}"
                artifact.mkdir()
                (artifact / f"ovenbird_0.8.42_{arch}.deb").touch()
            artifact = root / "ovenbird-rpm-x86_64"
            artifact.mkdir()
            (artifact / "ovenbird-debuginfo-0.8.42-1.fc44.x86_64.rpm").touch()
            with self.assertRaisesRegex(ValueError, "Main RPM"):
                assemble.collect(root, root / "out", "0.8.42")


if __name__ == "__main__":
    unittest.main()
