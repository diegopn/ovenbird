#!/usr/bin/env python3
"""Prepare the Flathub manifest from an existing Ovenbird release tag."""

import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/diegopn/ovenbird.git"
RAW_ROOT = "https://raw.githubusercontent.com/diegopn/ovenbird"


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def make_manifest(commit, tag, read_file, packaging_commit=None):
    packaging_commit = packaging_commit or commit
    def load(path):
        return json.loads(read_file(path))

    def upstream_file(source, path):
        contents = read_file(path)
        result = dict(source)
        result.pop("path")
        result["url"] = f"{RAW_ROOT}/{packaging_commit}/{quote(path, safe='/')}"
        result["sha256"] = hashlib.sha256(contents).hexdigest()
        return result

    manifest = load("flatpak/io.github.diegopn.ovenbird.release.json")
    modules = manifest["modules"]
    tectonic = load("flatpak/tectonic/tectonic.json")
    tectonic["sources"] = [
        item
        for source in tectonic["sources"]
        for item in (
            load("flatpak/tectonic/" + source)
            if isinstance(source, str)
            else [source]
        )
    ]
    for index, module in enumerate(modules):
        if module == "tectonic/tectonic.json":
            modules[index] = tectonic
        elif isinstance(module, dict) and module["name"] == "ovenbird":
            module["sources"] = [
                {"type": "git", "url": REPOSITORY, "tag": tag, "commit": commit}
            ]
        elif isinstance(module, dict) and module["name"] == "tectonic-offline-cache":
            module["sources"] = [
                upstream_file(
                    source,
                    "flatpak/" + source["path"],
                )
                for source in module["sources"]
            ]
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="Existing release tag, e.g. v0.7.0")
    parser.add_argument("output", type=Path, help="Destination manifest file")
    parser.add_argument("--packaging-ref", help="Git revision containing updated packaging files")
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+", args.tag):
        parser.error("expected a stable version tag such as v0.7.0")
    commit = git("rev-parse", "--verify", f"refs/tags/{args.tag}^{{commit}}").decode().strip()

    packaging_commit = (
        git("rev-parse", "--verify", f"{args.packaging_ref}^{{commit}}").decode().strip()
        if args.packaging_ref else commit
    )

    def read_file(path):
        revision = commit if path == "Cargo.toml" else packaging_commit
        return git("show", f"{revision}:{path}")

    version = re.search(r'^version\s*=\s*"([^"]+)"', read_file("Cargo.toml").decode(), re.MULTILINE)
    if not version or version.group(1) != args.tag[1:]:
        parser.error("the release tag does not match the Cargo version")
    manifest = make_manifest(commit, args.tag, read_file, packaging_commit)
    args.output.write_text(json.dumps(manifest, indent=4, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
