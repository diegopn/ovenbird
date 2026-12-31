"""Collect the complete set of packages from one workflow run."""
import argparse
from pathlib import Path
import re
import shutil


def collect(source, destination, version, require_store=False):
    artifacts = {
        "ovenbird-deb-amd64": (".deb",),
        "ovenbird-deb-arm64": (".deb",),
        "ovenbird-rpm-x86_64": (".rpm",),
        "ovenbird-rpm-aarch64": (".rpm",),
        "ovenbird-snap-amd64": (".snap",),
        "ovenbird-snap-arm64": (".snap",),
        "ovenbird-windows-x86_64": (".exe", ".zip"),
        "ovenbird-windows-arm64": (".exe", ".zip"),
    }
    files = {}
    for name, extensions in artifacts.items():
        arch = name.rsplit("-", 1)[-1]
        for extension in extensions:
            matches = sorted((source / name).glob("*" + extension))
            if not matches or (extension != ".rpm" and len(matches) != 1):
                raise ValueError(f"Missing or unexpected {extension} files in {name}")
            if extension == ".rpm" and not any(p.name.startswith(f"ovenbird-{version}-") for p in matches):
                raise ValueError(f"Main RPM missing from {name}")
            for path in matches:
                if not re.search(r"(?<![0-9.])" + re.escape(version) + r"(?![0-9]|\.[0-9])", path.name):
                    raise ValueError(f"Unexpected version in {path.name}")
                if not re.search(r"(?<![A-Za-z0-9])" + re.escape(arch) + r"(?![A-Za-z0-9])", path.name):
                    raise ValueError(f"Unexpected architecture in {path.name}")
                if path.name in files:
                    raise ValueError(f"Duplicate package {path.name}")
                files[path.name] = path
    if require_store:
        for arch in ("x86_64", "arm64"):
            name = f"ovenbird-msix-store-{arch}"
            packages = list((source / name).glob("*.msix"))
            if len(packages) != 1 or not packages[0].name.startswith(f"Ovenbird-{version}-{arch}-store"):
                raise ValueError(f"Missing or unexpected Store package in {name}")
    destination.mkdir(parents=True, exist_ok=True)
    for name, path in files.items():
        shutil.copy2(path, destination / name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("version")
    parser.add_argument("--require-store", action="store_true")
    args = parser.parse_args()
    collect(args.source, args.destination, args.version, args.require_store)
