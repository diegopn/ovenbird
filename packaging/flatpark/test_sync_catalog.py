import unittest
from unittest.mock import patch

import sync_catalog as catalog


class CatalogTests(unittest.TestCase):
    def test_generate_pins_screenshots_and_preserves_releases(self):
        descriptor = """id: io.github.diegopn.ovenbird
name: Ovenbird
summary: Old summary
website: https://example.com/
source_url: https://github.com/diegopn/ovenbird
catalog:
  category: Office
  subcategories: [documents]
  tags: [LaTeX]
"""
        metainfo = (catalog.ROOT / "data" / (catalog.APP + ".metainfo.xml")).read_text()
        result = catalog.generate(dict(zip(catalog.FILES, (descriptor, metainfo))), "a" * 40)
        self.assertIn("/" + "a" * 40 + "/data/screenshots/", result[catalog.FILES[1]])
        self.assertIn("<releases>", result[catalog.FILES[1]])
        with self.assertRaises(ValueError):
            catalog.generate({}, "main")

    def test_unrecognized_branch_is_never_overwritten(self):
        def api(path, data=None, method=None, missing=False):
            if path == "user":
                return {"login": "diegopn"}
            if "/git/ref/heads/main" in path:
                return {"object": {"sha": "upstream"}}
            if "/git/commits/upstream" in path:
                return {"tree": {"sha": "tree"}}
            if "/pulls?" in path:
                return []
            if "/git/ref/heads/" in path:
                return {"object": {"sha": "tip"}}
            if "/git/commits/tip" in path:
                return {"message": "Manual edit"}
            self.fail("Unexpected API call: " + path)

        desired = dict.fromkeys(catalog.FILES, "new")
        with patch.object(catalog, "api", side_effect=api), \
             patch.object(catalog, "read_file", return_value="old"), \
             patch.object(catalog, "generate", return_value=desired):
            with self.assertRaisesRegex(ValueError, "unrecognized changes"):
                catalog.run("a" * 40)

    def test_existing_pull_is_not_duplicated(self):
        original = dict.fromkeys(catalog.FILES, "old")
        desired = dict.fromkeys(catalog.FILES, "new")

        def api(path, data=None, method=None, missing=False):
            if path == "user":
                return {"login": "diegopn"}
            if "/git/ref/heads/main" in path:
                return {"object": {"sha": "upstream"}}
            if "/git/commits/upstream" in path:
                return {"tree": {"sha": "tree"}}
            if "/pulls?" in path:
                return [{"html_url": "existing"}]
            if "/git/ref/heads/" in path:
                return {"object": {"sha": "tip"}}
            if "/git/commits/tip" in path:
                return {"message": "Synchronize Ovenbird catalog metadata (" + "a" * 40 + ")"}
            if "/compare/" in path:
                return {"files": [{"filename": catalog.FILES[0], "status": "modified"}]}
            self.fail("Unexpected API call: " + path)

        def read(repo, path, ref):
            return original[path] if repo == catalog.UPSTREAM else desired[path]

        with patch.object(catalog, "api", side_effect=api), \
             patch.object(catalog, "read_file", side_effect=read), \
             patch.object(catalog, "generate", return_value=desired):
            catalog.run("a" * 40)


if __name__ == "__main__":
    unittest.main()
