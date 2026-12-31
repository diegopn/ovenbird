"""Prepare an unsigned MSIX staging directory from the Windows desktop bundle."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tomllib
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[2]
METADATA = json.loads((ROOT / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))


def manifest(identity, publisher, publisher_display, display_name, version, architecture):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.-]{1,48}[A-Za-z0-9]", identity):
        raise ValueError("Invalid Store package identity name")
    if not all(value.strip() for value in (publisher, publisher_display, display_name)):
        raise ValueError("Store publisher and display names are required")
    if display_name != METADATA["name"]:
        raise ValueError("Store display name must match the shared product name")
    parts = version.split(".")
    if (len(parts) != 3 or any(not part.isdigit() or int(part) > 65535 for part in parts)
            or int(parts[0]) >= 65535):
        raise ValueError("Cargo version must have three numeric MSIX components")
    # The Store reserves major zero and the fourth component.
    store_version = f"{int(parts[0]) + 1}.{parts[1]}.{parts[2]}.0"
    if architecture not in ("x64", "arm64"):
        raise ValueError("Unsupported MSIX architecture")

    def attr(value):
        return escape(value, {'"': "&quot;"})

    return f'''<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="{attr(identity)}" Publisher="{attr(publisher)}" Version="{store_version}" ProcessorArchitecture="{architecture}" />
  <Properties>
    <DisplayName>{escape(display_name)}</DisplayName>
    <PublisherDisplayName>{escape(publisher_display)}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
    <Resource Language="pt-br" />
    <Resource Language="es-es" />
    <Resource Language="fr-fr" />
    <Resource Language="it-it" />
  </Resources>
  <Applications>
    <Application Id="Ovenbird" Executable="ovenbird.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="{attr(display_name)}" Description="{attr(METADATA['summary'])}"
          BackgroundColor="#ffffff" Square150x150Logo="Assets\\Square150x150Logo.png"
          Square44x44Logo="Assets\\Square44x44Logo.png" />
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
'''


def check_dependencies(bundle, system_dir):
    root_files = {p.name.lower() for p in bundle.iterdir() if p.is_file()}
    system = {p.name.lower() for p in system_dir.iterdir()}
    objdump = os.environ.get("OBJDUMP", "objdump")
    for binary in sorted(bundle.rglob("*")):
        if binary.suffix.lower() not in (".exe", ".dll"):
            continue
        available = root_files | {p.name.lower() for p in binary.parent.iterdir() if p.is_file()}
        output = subprocess.check_output([objdump, "-p", str(binary)], text=True)
        for name in re.findall(r"DLL Name:\s*(\S+)", output, re.IGNORECASE):
            key = name.lower()
            if key not in available and key not in system and not key.startswith(("api-ms-win-", "ext-ms-win-")):
                raise RuntimeError(f"Unresolved dependency {name} in {binary}")


def main():
    parser = argparse.ArgumentParser()
    for name in ("bundle", "stage", "prefix", "system-dir"):
        parser.add_argument("--" + name, type=Path, required=True)
    for name in ("identity", "publisher", "publisher-display", "display-name", "architecture"):
        parser.add_argument("--" + name, required=True)
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    xml = manifest(args.identity, args.publisher, args.publisher_display, args.display_name,
                   version, args.architecture)
    if not (args.bundle / "ovenbird.exe").is_file():
        raise RuntimeError("Windows desktop bundle is missing")
    check_dependencies(args.bundle, args.system_dir)
    shutil.copytree(args.bundle, args.stage)
    assets = args.stage / "Assets"
    assets.mkdir()
    for name in ("StoreLogo", "Square44x44Logo", "Square150x150Logo"):
        shutil.copy2(ROOT / "packaging/msix/assets" / (name + ".png"), assets)
    for name in ("share/gtksourceview-5", "share/poppler", "share/licenses"):
        source = args.prefix / name
        if source.is_dir():
            shutil.copytree(source, args.stage / name, dirs_exist_ok=True)
    notices = args.stage / "share/ovenbird/licenses"
    notices.mkdir(parents=True, exist_ok=True)
    for source in (ROOT / "LICENSE", ROOT / "data/icons/fallback/NOTICE.md",
                   ROOT / "data/icons/fallback/LGPL-3.0.txt"):
        shutil.copy2(source, notices / source.name)
    packages = subprocess.check_output(["pacman", "-Q"], text=True)
    (notices / "msys2-packages.txt").write_text(packages, encoding="utf-8")
    revision = os.environ.get("GITHUB_SHA", "")
    source_url = "https://github.com/diegopn/ovenbird"
    if revision:
        source_url += "/tree/" + revision
    (notices / "source.txt").write_text(
        f"Ovenbird source: {source_url}\n"
        "MSYS2 package versions are listed in msys2-packages.txt.\n"
        "Package sources: https://packages.msys2.org/\n",
        encoding="utf-8",
    )
    (args.stage / "AppxManifest.xml").write_text(xml, encoding="utf-8")


if __name__ == "__main__":
    main()
