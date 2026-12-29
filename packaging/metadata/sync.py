#!/usr/bin/env python3
"""Synchronize Ovenbird's distribution metadata from ovenbird.json."""
import argparse
import hashlib
import json
import re
import sys
import textwrap
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

ROOT = Path(__file__).resolve().parents[2]
CONFIG = ROOT / "packaging/metadata/ovenbird.json"
META = "data/io.github.diegopn.ovenbird.metainfo.xml"
DESKTOP = "data/io.github.diegopn.ovenbird.desktop"
SNAP = "snap/snapcraft.yaml"
SPEC = "packaging/rpm/ovenbird.spec"
CFF = "CITATION.cff"
WINDOWS_RC = "packaging/desktop/version.rc"


def read_config():
    return json.loads(CONFIG.read_text(encoding="utf-8"))


def paragraphs(m):
    return [m["intro"], *m["notes"]]


def plain_description(m):
    return "\n\n".join([
        m["intro"], "Features",
        "\n".join("- " + feature for feature in m["features"]),
        *m["notes"],
    ])


def replace_once(pattern, replacement, text, label):
    result, count = re.subn(pattern, lambda _: replacement, text, flags=re.M | re.S)
    if count != 1:
        raise ValueError(f"{label}: expected one match, got {count}")
    return result


def field(text, key, value):
    return replace_once(r"^" + re.escape(key) + r": [^\n]*",
                        key + ": " + value, text, key)


def snap_text(m, old):
    tail = re.search(r"^grade: stable\n[\s\S]*", old, re.M)
    if not tail:
        raise ValueError("snap: missing grade section")
    base = re.search(r"^base: ([^\n]+)", old, re.M).group(1)
    adopted = re.search(r"^adopt-info: ([^\n]+)", old, re.M).group(1)
    q = lambda value: json.dumps(value, ensure_ascii=False)
    description = "\n".join("  " + line if line else "" for line in plain_description(m).splitlines())
    return (
        f"name: {m['slug']}\nbase: {base}\nadopt-info: {adopted}\n"
        f"# Snap Store category: {m['snap_category']} (managed in the Snap Store dashboard).\n"
        f"title: {q(m['name'])}\nsummary: {q(m['summary'])}\ndescription: |\n{description}\n"
        f"license: {q(m['license'])}\nicon: {q(m['icon'])}\n"
        f"website:\n  - {q(m['urls']['homepage'])}\n  - {q(m['urls']['help'])}\n"
        f"source-code: {q(m['urls']['vcs-browser'])}\nissues: {q(m['urls']['bugtracker'])}\n"
        f"contact: {q(m['urls']['contact'])}\ndonation: {q(m['urls']['donation'])}\n"
        + tail.group(0)
    )


def appstream_text(m, old, flatpark=False):
    e = escape
    old = replace_once(r"^  <name>[^<]*</name>", f"  <name>{e(m['name'])}</name>", old, "AppStream name")
    summaries = [f"  <summary>{e(m['summary'])}</summary>"]
    for lang, value in m["summaries"].items():
        if lang != "en":
            summaries.append(f"  <summary xml:lang={quoteattr(lang)}>{e(value)}</summary>")
    old = replace_once(r"(?:  <summary(?: [^>]*)?>[^<]*</summary>\n)+",
                       "\n".join(summaries) + "\n", old, "AppStream summaries")
    urls = dict(m["urls"])
    if flatpark:
        # FlatPark routes packaging issues to its own tracker.
        match = re.search(r'<url type="bugtracker">([^<]*)</url>', old)
        if match:
            urls["bugtracker"] = match.group(1).replace("&amp;", "&")
    links = "\n".join(f"  <url type={quoteattr(k)}>{e(v)}</url>" for k, v in urls.items())
    old = replace_once(r"(?:  <url type=\"[^\"]+\">[^<]*</url>\n)+", links + "\n", old, "AppStream URLs")
    old = replace_once(r"  <metadata_license>[^<]*</metadata_license>",
                       f"  <metadata_license>{e(m['metadata_license'])}</metadata_license>", old, "metadata license")
    old = replace_once(r"  <project_license>[^<]*</project_license>",
                       f"  <project_license>{e(m['license'])}</project_license>", old, "project license")
    description = ["  <description>", f"    <p>{e(m['intro'])}</p>"]
    if flatpark:
        description.append(f"    <p>{e(m['flatpark_note'])}</p>")
    description.extend(["    <p>Features</p>", "    <ul>"])
    description.extend(f"      <li>{e(v)}</li>" for v in m["features"])
    description.append("    </ul>")
    description.extend(f"    <p>{e(v)}</p>" for v in m["notes"])
    description.append("  </description>")
    old = replace_once(r"^  <description>[\s\S]*?^  </description>",
                       "\n".join(description), old, "AppStream description")
    screenshots = ["  <screenshots>"]
    for i, shot in enumerate(m["screenshots"]):
        attr = ' type="default"' if i == 0 else ""
        screenshots.append(f"    <screenshot{attr}>")
        screenshots.append(f"      <image type=\"source\" width=\"{shot['width']}\" height=\"{shot['height']}\">{e(shot['url'])}</image>")
        screenshots.append(f"      <caption>{e(shot['captions']['en'])}</caption>")
        for lang, caption in shot["captions"].items():
            if lang != "en":
                screenshots.append(f"      <caption xml:lang={quoteattr(lang)}>{e(caption)}</caption>")
        screenshots.append("    </screenshot>")
    screenshots.append("  </screenshots>")
    return replace_once(r"  <screenshots>[\s\S]*?  </screenshots>",
                        "\n".join(screenshots), old, "AppStream screenshots")


def desktop_text(m):
    lines = ["[Desktop Entry]", "Name=" + m["name"], "Comment=" + m["summary"]]
    for lang, value in m["summaries"].items():
        if lang != "en":
            lines.append(f"Comment[{lang}]={value}")
    lines.extend(["Exec=" + m["slug"] + " %f", "Icon=" + m["app_id"], "Terminal=false",
                  "Type=Application", "Categories=" + ";".join(m["desktop_categories"]) + ";",
                  "MimeType=text/x-tex;application/x-bibtex;", "StartupNotify=true"])
    for lang, words in m["keywords"].items():
        key = "Keywords" if lang == "en" else f"Keywords[{lang}]"
        lines.append(key + "=" + ";".join(words) + ";")
    return "\n".join(lines) + "\n"


def rpm_description(m):
    def wrap(s):
        return textwrap.fill(s.replace("%", "%%"), width=78)
    parts = [wrap(m["intro"]), "Features",
             "\n".join(textwrap.fill("- " + f.replace("%", "%%"), width=78, subsequent_indent="  ")
                       for f in m["features"])]
    parts.extend(wrap(n) for n in m["notes"])
    return "\n\n".join(parts)


def spec_text(m, old):
    for key, value in [("Summary", m["summary"]), ("License", m["license"]),
                       ("URL", m["urls"]["homepage"])]:
        old = field(old, key, value)
    return replace_once(r"^%description\n[\s\S]*?\n%prep",
                        "%description\n" + rpm_description(m) + "\n\n%prep", old, "RPM description")


def cff_text(m, old):
    for key, value in [("title", m["name"]), ("abstract", m["intro"]),
                       ("license", m["license"]), ("repository-code", m["urls"]["vcs-browser"])]:
        old = replace_once(r"^" + re.escape(key) + r": [^\n]*",
                           key + ": " + json.dumps(value, ensure_ascii=False), old, "CITATION " + key)
    return old


def windows_resource(m):
    # The build script supplies the numeric and textual package versions.
    quote = lambda value: '"' + value.replace('\\', '\\\\').replace('"', '\\"') + '\\0"'
    values = {
        "FileDescription": m["summary"],
        "ProductName": m["name"],
        "Comments": m["license"] + " | " + m["urls"]["homepage"],
        "URL": m["urls"]["vcs-browser"],
    }
    lines = ["#pragma code_page(65001)", "1 VERSIONINFO",
             "FILEVERSION OVENBIRD_VERSION", "PRODUCTVERSION OVENBIRD_VERSION",
             "FILEOS 0x40004L", "FILETYPE 0x1L", "BEGIN",
             '  BLOCK "StringFileInfo"', "  BEGIN", '    BLOCK "040904b0"', "    BEGIN"]
    lines.extend(f'      VALUE "{key}", {quote(value)}' for key, value in values.items())
    lines.extend(['      VALUE "FileVersion", OVENBIRD_VERSION_STRING',
                  '      VALUE "ProductVersion", OVENBIRD_VERSION_STRING',
                  "    END", "  END", '  BLOCK "VarFileInfo"', "  BEGIN",
                  '    VALUE "Translation", 0x409, 1200', "  END", "END"])
    return "\n".join(lines) + "\n"


def deb_description(m):
    # Debian control continuation lines must start with a space; a dot represents a blank line.
    lines = ["Description: " + m["summary"]]
    for line in plain_description(m).splitlines():
        if not line:
            lines.append(" .")
        else:
            lines.extend(" " + part for part in textwrap.wrap(line, width=76,
                         subsequent_indent="  " if line.startswith("- ") else ""))
    return "\n".join(lines)


def outputs(m, root=ROOT):
    read = lambda p: (root / p).read_text(encoding="utf-8")
    return {
        SNAP: snap_text(m, read(SNAP)),
        META: appstream_text(m, read(META)),
        DESKTOP: desktop_text(m),
        SPEC: spec_text(m, read(SPEC)),
        CFF: cff_text(m, read(CFF)),
        WINDOWS_RC: windows_resource(m),
    }


def check_assets(m, root=ROOT):
    import struct
    paths = [m["icon"], m["windows_icon"], m["snap_banner"], *[s["path"] for s in m["screenshots"]]]
    paths += [f"data/icons/{size}x{size}/{m['app_id']}.png" for size in m["icon_sizes"]]
    for p in paths:
        if not (root / p).is_file():
            raise ValueError("Missing branding asset: " + p)
        expected = m["asset_sha256"].get(p)
        if not expected or hashlib.sha256((root / p).read_bytes()).hexdigest() != expected:
            raise ValueError("Branding asset checksum does not match: " + p)
    for shot in m["screenshots"]:
        header = (root / shot["path"]).read_bytes()[:24]
        if header[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", header[16:24]) != (shot["width"], shot["height"]):
            raise ValueError("Screenshot dimensions do not match: " + shot["path"])
    for size in m["icon_sizes"]:
        p = root / f"data/icons/{size}x{size}/{m['app_id']}.png"
        h = p.read_bytes()[:24]
        if h[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", h[16:24]) != (size, size):
            raise ValueError("Icon dimensions do not match: " + str(p))
    if len(m["summary"]) > 78:
        raise ValueError("Snap summary exceeds 78 characters")
    if not m["screenshots"]:
        raise ValueError("At least one screenshot is required")


def check_wiring(m):
    """Check that packages consume the shared metadata and native assets."""
    import xml.etree.ElementTree as ET
    root = ET.parse(ROOT / META).getroot()
    if root.findtext("id") != m["app_id"]:
        raise ValueError("AppStream application ID differs from the product metadata")
    manifests = list((ROOT / "flatpak").glob("io.github.diegopn.ovenbird*.json"))
    if len(manifests) < 2:
        raise ValueError("Expected both Flatpak manifests")
    for manifest in manifests:
        data = json.loads(manifest.read_text(encoding="utf-8"))
        modules = [v for v in data["modules"] if isinstance(v, dict) and v.get("name") == "ovenbird"]
        if len(modules) != 1 or modules[0].get("buildsystem") != "meson":
            raise ValueError("Flatpak must install the shared Meson metadata: " + str(manifest))
    checks = {
        "data/meson.build": ["io.github.diegopn.ovenbird.metainfo.xml", "io.github.diegopn.ovenbird.desktop"],
        "packaging/deb/build.sh": ["sync.py summary", "sync.py deb-description", "sync.py debian-section"],
        "packaging/desktop/info.py": ["packaging/metadata/ovenbird.json", "CFBundleIconFile"],
        "packaging/desktop/bundle.py": ['metadata["icon"]'],
        "build.rs": [m["windows_icon"], "rustc-link-arg-bins", "packaging/desktop/version.rc"],
        ".github/workflows/windows.yml": ["metadata/icons.py ico", "/DICON=", "/DAPP_NAME="],
        ".github/workflows/macos.yml": ["metadata/icons.py iconset", "iconutil -c icns"],
        "packaging/appimage/build.sh": ["meson install", "io.github.diegopn.ovenbird.desktop"],
    }
    for path, needles in checks.items():
        text = (ROOT / path).read_text(encoding="utf-8")
        if not all(needle in text for needle in needles):
            raise ValueError("Shared metadata is not wired into " + path)


def flatpark_outputs(m, directory):
    descriptor = directory / "flatpark.yml"
    metainfo = directory / (m["app_id"] + ".metainfo.xml")
    d = descriptor.read_text(encoding="utf-8")
    for key, value in [("name", m["name"]), ("summary", m["summary"]),
                       ("website", m["urls"]["homepage"]), ("source_url", m["urls"]["vcs-browser"])]:
        d = field(d, key, json.dumps(value, ensure_ascii=False))
    d = replace_once(r"^  category: [^\n]*", "  category: " + m["flatpark_category"], d, "FlatPark category")
    for key, values in [("subcategories", m["flatpark_subcategories"]), ("tags", m["flatpark_tags"])]:
        d = replace_once(r"^  " + key + r": [^\n]*",
                         "  " + key + ": " + json.dumps(values, ensure_ascii=False), d, "FlatPark " + key)
    desktop = directory / (m["app_id"] + ".desktop")
    icon = directory / (m["app_id"] + ".svg")
    return {descriptor: d, metainfo: appstream_text(m, metainfo.read_text(encoding="utf-8"), flatpark=True),
            desktop: desktop_text(m), icon: (ROOT / m["icon"]).read_text(encoding="utf-8")}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["check", "write", "name", "summary", "debian-section", "deb-description"], nargs="?", default="check")
    parser.add_argument("--flatpark-dir", type=Path)
    args = parser.parse_args()
    m = read_config()
    if args.command in ("name", "summary", "debian-section", "deb-description"):
        print({"name": m["name"], "summary": m["summary"], "debian-section": m["debian_section"],
               "deb-description": deb_description(m)}[args.command])
        return
    check_assets(m)
    if not args.flatpark_dir and args.command == "check":
        check_wiring(m)
    generated = ({ROOT / p: s for p, s in outputs(m).items()} if not args.flatpark_dir
                 else flatpark_outputs(m, args.flatpark_dir))
    different = []
    for path, content in generated.items():
        if not path.is_file() or path.read_text(encoding="utf-8") != content:
            different.append(path)
            if args.command == "write":
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(content, encoding="utf-8")
    if different:
        print(("Updated:" if args.command == "write" else "Metadata differs:"), file=sys.stderr)
        for path in different:
            print("  " + str(path), file=sys.stderr)
        if args.command == "check":
            sys.exit(1)
    else:
        print("Metadata is synchronized.")


if __name__ == "__main__":
    main()
