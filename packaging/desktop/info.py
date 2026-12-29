#!/usr/bin/env python3
"""Write macOS bundle metadata from the shared product metadata."""
import json
import plistlib
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
metadata = json.loads((root / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))
version = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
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
