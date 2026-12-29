#!/usr/bin/env python3
"""Write macOS bundle metadata from the shared product metadata."""
import json
import plistlib
import sys
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[2]
metadata = json.loads((root / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))
with (root / "Cargo.toml").open("rb") as cargo:
    version = tomllib.load(cargo)["package"]["version"]
info = {
    "CFBundleName": metadata["name"],
    "CFBundleDisplayName": metadata["name"],
    "CFBundleIdentifier": metadata["app_id"],
    "CFBundleExecutable": metadata["slug"],
    "CFBundleIconFile": "Ovenbird.icns",
    "CFBundlePackageType": "APPL",
    "CFBundleShortVersionString": version,
    "CFBundleVersion": version,
    "CFBundleGetInfoString": f'{metadata["name"]} {version} · {metadata["summary"]} · {metadata["license"]}',
    "NSHighResolutionCapable": True,
    "LSApplicationCategoryType": metadata["mac_category"],
}
with open(sys.argv[1], "wb") as output:
    plistlib.dump(info, output)
