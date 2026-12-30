import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]


@unittest.skipUnless(shutil.which("bash") and shutil.which("jq"), "Requires bash and jq")
class PublishTests(unittest.TestCase):
    def run_publish(self, latest):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        gh = root / "gh"
        gh.write_text(f"#!{sys.executable}\n" + """
import os, sys
from pathlib import Path
args = sys.argv[1:]
with open(os.environ["CALLS"], "a") as log:
    log.write(" ".join(args) + "\\n")
if args[:2] == ["api", "--paginate"]:
    print('[{"workflow_runs": []}]')
elif args[0] == "api":
    path = args[1]
    if path.endswith("/releases/latest"):
        print(os.environ["LATEST"])
    elif "/git/ref/tags/" in path or "/releases/tags/" in path:
        print("HTTP 404", file=sys.stderr)
        sys.exit(1)
    elif "/commits/" in path:
        print(os.environ["GITHUB_SHA"])
    elif args[1] == "--method":
        print("{}")
    else:
        sys.exit(2)
elif args[0] != "release":
    sys.exit(2)
""")
        gh.chmod(0o755)
        (root / "release-assets").mkdir()
        (root / "release-assets/ovenbird.deb").touch()
        env = dict(os.environ, PATH=str(root) + os.pathsep + os.environ["PATH"],
                   CALLS=str(root / "calls"), LATEST=latest, VERSION="0.8.42",
                   GITHUB_REF="refs/heads/main", GITHUB_RUN_NUMBER="42",
                   GITHUB_REPOSITORY="example/ovenbird", GITHUB_SHA="a" * 40,
                   GITHUB_OUTPUT=str(root / "output"))
        result = subprocess.run(["bash", str(ROOT / "packaging/release/publish.sh")],
                                cwd=root, env=env, capture_output=True, text=True)
        return result, (root / "calls").read_text(), root

    def test_publishes_a_new_release(self):
        result, calls, root = self.run_publish("v0.8.41")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("release upload v0.8.42", calls)
        self.assertIn("release edit v0.8.42 --draft=false --latest", calls)
        self.assertEqual((root / "output").read_text(), "tag=v0.8.42\n")

    def test_never_replaces_a_newer_release(self):
        result, calls, _ = self.run_publish("v0.8.43")
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("release upload", calls)
        self.assertNotIn("--method POST", calls)


if __name__ == "__main__":
    unittest.main()
