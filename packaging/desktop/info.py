#!/usr/bin/env python3
import plistlib
import sys
import re
from pathlib import Path

version = re.search(r'^version = "([^"]+)"', Path("Cargo.toml").read_text(), re.M).group(1)
info = {
    "CFBundleName": "Ovenbird",
    "CFBundleDisplayName": "Ovenbird",
    "CFBundleIdentifier": "io.github.diegopn.ovenbird",
    "CFBundleExecutable": "ovenbird",
    "CFBundlePackageType": "APPL",
    "CFBundleShortVersionString": version,
    "CFBundleVersion": version,
    "NSHighResolutionCapable": True,
    "LSApplicationCategoryType": "public.app-category.productivity",
}
with open(sys.argv[1], "wb") as output:
    plistlib.dump(info, output)
