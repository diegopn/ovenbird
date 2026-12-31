import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
DEB = ROOT / "packaging/deb"


class DebRepositoryTests(unittest.TestCase):
    def test_install_remove_and_reinstall(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            template = root / "usr/share/ovenbird/apt/ovenbird.sources"
            template.parent.mkdir(parents=True)
            template.write_bytes((DEB / "ovenbird.sources").read_bytes())
            source = root / "etc/apt/sources.list.d/ovenbird.sources"
            checksum = hashlib.sha256(template.read_bytes()).hexdigest()
            postrm = root / "postrm"
            postrm.write_text((DEB / "postrm").read_text().replace("@SOURCE_SHA256@", checksum))
            env = {**os.environ, "DPKG_ROOT": str(root)}

            def run(script, argument):
                subprocess.run(["sh", str(script), argument], env=env, check=True)

            run(DEB / "postinst", "configure")
            self.assertEqual(source.read_bytes(), template.read_bytes())
            run(postrm, "upgrade")
            self.assertTrue(source.exists())
            run(postrm, "remove")
            self.assertFalse(source.exists())
            run(DEB / "postinst", "configure")
            self.assertTrue(source.exists())
            source.write_text("# user configuration\n")
            run(postrm, "purge")
            self.assertEqual(source.read_text(), "# user configuration\n")


if __name__ == "__main__":
    unittest.main()
