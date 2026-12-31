"""Stamp a CI build without changing the repository's checked-in version."""
import argparse
import base64
from datetime import date, datetime, timezone
import os
from pathlib import Path
import re
import subprocess


def stamp(root, version, repository_key=None, release_date=None, revision=None):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Expected a three-part numeric version")
    major, minor, patch = map(int, version.split("."))
    if major >= 65535 or minor > 65535 or patch > 65535:
        raise ValueError("Version exceeds the Windows package limits")
    if revision is not None and not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("Expected a full Git commit SHA")
    release_date = date.fromisoformat(release_date) if release_date else datetime.now(timezone.utc).date()

    def replace(path, pattern, replacement):
        text = path.read_text(encoding="utf-8")
        result, count = re.subn(pattern, lambda _: replacement, text, count=1, flags=re.M)
        if count != 1:
            raise ValueError(f"Cannot find version in {path}")
        return path, result

    changes = [
        replace(root / "Cargo.toml", r'^version = "[^"]+"', f'version = "{version}"'),
        replace(root / "Cargo.lock", r'(?<=name = "ovenbird"\n)version = "[^"]+"',
                f'version = "{version}"'),
        replace(root / "meson.build", r"(?<=version: ')[^']+(?=', meson_version:)",
                version),
    ]
    metainfo = root / "data/io.github.diegopn.ovenbird.metainfo.xml"
    content = metainfo.read_text(encoding="utf-8")
    if revision:
        content = re.sub(
            r"(https://raw\.githubusercontent\.com/diegopn/ovenbird/)[^/]+(/data/screenshots/)",
            lambda match: match[1] + revision + match[2], content,
        )
    if f'<release version="{version}"' not in content:
        content, count = re.subn(
            r"^  <releases>\n", f'  <releases>\n    <release version="{version}" date="{release_date}" type="stable"/>\n',
            content, count=1, flags=re.M)
        if count != 1:
            raise ValueError("Cannot find AppStream releases")
    changes.append((metainfo, content))
    for path, content in changes:
        path.write_text(content, encoding="utf-8")
    if repository_key:
        directory = root / "packaging/linux-repository"
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "ovenbird.asc").write_bytes(repository_key)
        (directory / "ovenbird.sources").write_text(
            "Types: deb\nURIs: https://diegopn.github.io/ovenbird/apt\n"
            "Suites: ubuntu-26.04\nComponents: main\nArchitectures: amd64 arm64\n"
            "Signed-By: /usr/share/keyrings/ovenbird-archive-keyring.asc\n", encoding="utf-8")
        (directory / "ovenbird.repo").write_text(
            "[ovenbird]\nname=Ovenbird for Fedora 44\n"
            "baseurl=https://diegopn.github.io/ovenbird/rpm/fedora/44/$basearch/\n"
            "enabled=1\ngpgcheck=1\nrepo_gpgcheck=1\n"
            "gpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-ovenbird\n", encoding="utf-8")


def git_output(root, *arguments):
    return subprocess.check_output(
        ["git", "-c", f"safe.directory={root}", "-C", str(root), *arguments], text=True
    ).strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("version")
    args = parser.parse_args()
    key = os.environ.get("OVENBIRD_REPOSITORY_KEY", "")
    root = Path(__file__).resolve().parents[2]
    release_date = git_output(root, "show", "-s", "--format=%cs", "HEAD")
    revision = git_output(root, "rev-parse", "HEAD")
    stamp(root, args.version, base64.b64decode(key, validate=True) if key else None, release_date, revision)


if __name__ == "__main__":
    main()
