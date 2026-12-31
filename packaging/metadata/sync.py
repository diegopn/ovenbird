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
MSIX_LISTING = "packaging/msix/listing.md"


def read_config():
    return json.loads(CONFIG.read_text(encoding="utf-8"))


def descriptions(m):
    return {
        "en": {key: m[key] for key in ("intro", "features", "notes")}
        | {"features_heading": "Features"},
        **m["translations"],
    }


def plain_description(m, lang="en"):
    copy = descriptions(m)[lang]
    return "\n\n".join([
        copy["intro"], copy["features_heading"],
        "\n".join("- " + feature for feature in copy["features"]),
        *copy["notes"],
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


def screenshot_url(url, revision=None):
    if revision is None:
        return url
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("Expected a full Git commit SHA")
    pattern = r"^(https://raw\.githubusercontent\.com/diegopn/ovenbird/)[^/]+/"
    result, count = re.subn(pattern, lambda match: match[1] + revision + "/", url)
    if count != 1:
        raise ValueError("Cannot pin screenshot URL: " + url)
    return result


def appstream_text(m, old, flatpark=False, revision=None):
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
    copies = descriptions(m)

    def localized(tag, values, indent):
        return [
            f"{indent}<{tag}{'' if lang == 'en' else ' xml:lang=' + quoteattr(lang)}>"
            f"{e(value)}</{tag}>"
            for lang, value in values.items()
        ]

    def translated_values(key, index=None):
        return {lang: copy[key] if index is None else copy[key][index]
                for lang, copy in copies.items()}

    description = ["  <description>"]
    description.extend(localized("p", translated_values("intro"), "    "))
    description.extend(localized("p", translated_values("features_heading"), "    "))
    description.append("    <ul>")
    for index in range(len(m["features"])):
        description.extend(localized("li", translated_values("features", index), "      "))
    description.append("    </ul>")
    for index in range(len(m["notes"])):
        description.extend(localized("p", translated_values("notes", index), "    "))
    description.append("  </description>")
    old = replace_once(r"^  <description>[\s\S]*?^  </description>",
                       "\n".join(description), old, "AppStream description")
    keywords = ["  <keywords>"]
    for lang, words in m["keywords"].items():
        keywords.extend(localized("keyword", {lang: word}, "    ")[0]
                        for word in words)
    keywords.append("  </keywords>")
    keyword_block = "\n".join(keywords)
    if re.search(r"^  <keywords>[\s\S]*?^  </keywords>", old, re.M):
        old = replace_once(r"^  <keywords>[\s\S]*?^  </keywords>", keyword_block, old, "AppStream keywords")
    else:
        old = replace_once(r"^  <description>", keyword_block + "\n  <description>", old, "AppStream keywords")
    screenshots = ["  <screenshots>"]
    for i, shot in enumerate(m["screenshots"]):
        attr = ' type="default"' if i == 0 else ""
        screenshots.append(f"    <screenshot{attr}>")
        url = screenshot_url(shot["url"], revision)
        screenshots.append(f"      <image type=\"source\" width=\"{shot['width']}\" height=\"{shot['height']}\">{e(url)}</image>")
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


def msix_listing(m):
    languages = {
        "en": ("English", "Title", "Summary", "Description", "Search terms", "Screenshots"),
        "pt_BR": ("Português do Brasil", "Título", "Resumo", "Descrição", "Termos de busca", "Capturas de tela"),
        "es": ("Español", "Título", "Resumen", "Descripción", "Términos de búsqueda", "Capturas de pantalla"),
        "fr": ("Français", "Titre", "Résumé", "Description", "Termes de recherche", "Captures d’écran"),
        "it": ("Italiano", "Titolo", "Riepilogo", "Descrizione", "Termini di ricerca", "Schermate"),
    }
    lines = [
        "# Ficha da Microsoft Store",
        "",
        "Ficha gerada a partir de [ovenbird.json](../metadata/ovenbird.json). "
        "Use o mesmo título, texto e imagens em todas as arquiteturas.",
        "",
        "| Campo | Valor |",
        "| --- | --- |",
        f"| Nome | {m['name']} |",
        "| Categoria | Productivity |",
        f"| Licença | {m['license']} |",
        f"| Site | {m['urls']['homepage']} |",
        f"| Suporte | {m['urls']['bugtracker']} |",
        "| Privacidade | https://diegopn.github.io/ovenbird-site/privacy/ |",
        "| Ícone da ficha | assets/ListingLogo.png |",
    ]
    for lang, labels in languages.items():
        label, title, summary, description, keywords, screenshots = labels
        lines.extend(["", f"## {label}", "", f"**{title}**", "", m["name"],
                      "", f"**{summary}**", "", m["summaries"][lang],
                      "", f"**{description}**", "", plain_description(m, lang),
                      "", f"**{keywords}**", "", "; ".join(m["keywords"][lang]),
                      "", f"**{screenshots}**", ""])
        for index, shot in enumerate(m["screenshots"], 1):
            path = "../../" + shot["path"]
            lines.append(f"{index}. [{shot['captions'][lang]}]({path})")
    return "\n".join(lines) + "\n"


def export_store(m, output):
    import zipfile

    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        listing = msix_listing(m).replace("(../../data/", "(data/")
        archive.writestr("listing.md", listing)
        archive.writestr("snap-summary.txt", m["summary"] + "\n")
        archive.writestr("snap-description.txt", plain_description(m) + "\n")
        for path in [m["icon"], m["snap_banner"], *[s["path"] for s in m["screenshots"]]]:
            archive.write(ROOT / path, path)
        archive.write(ROOT / "packaging/msix/assets/ListingLogo.png", "assets/ListingLogo.png")


def outputs(m, root=ROOT):
    read = lambda p: (root / p).read_text(encoding="utf-8")
    return {
        SNAP: snap_text(m, read(SNAP)),
        META: appstream_text(m, read(META)),
        DESKTOP: desktop_text(m),
        SPEC: spec_text(m, read(SPEC)),
        CFF: cff_text(m, read(CFF)),
        WINDOWS_RC: windows_resource(m),
        MSIX_LISTING: msix_listing(m),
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
        image = root / shot["path"]
        header = image.read_bytes()[:24]
        if header[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", header[16:24]) != (shot["width"], shot["height"]):
            raise ValueError("Screenshot dimensions do not match: " + shot["path"])
        if not (1366 <= shot["width"] <= 3840 and 768 <= shot["height"] <= 2160
                and 0.5 <= shot["width"] / shot["height"] <= 2 and image.stat().st_size <= 2 * 1024 * 1024):
            raise ValueError("Screenshot exceeds shared store limits: " + shot["path"])
        if not shot["url"].endswith("/" + shot["path"]):
            raise ValueError("Screenshot URL does not match its path: " + shot["path"])
    for size in m["icon_sizes"]:
        p = root / f"data/icons/{size}x{size}/{m['app_id']}.png"
        h = p.read_bytes()[:24]
        if h[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", h[16:24]) != (size, size):
            raise ValueError("Icon dimensions do not match: " + str(p))
    if len(m["summary"]) > 78:
        raise ValueError("Snap summary exceeds 78 characters")
    if not 1 <= len(m["screenshots"]) <= 5:
        raise ValueError("Between one and five shared screenshots are required")
    languages = set(m["summaries"])
    if languages != set(descriptions(m)) or languages != set(m["keywords"]):
        raise ValueError("Descriptions, summaries and keywords must cover the same languages")
    for lang, copy in descriptions(m).items():
        if len(copy["features"]) != len(m["features"]) or len(copy["notes"]) != len(m["notes"]):
            raise ValueError("Translated description has a different structure: " + lang)
        if not 1 <= len(m["keywords"][lang]) <= 7 or any(len(word) > 40 for word in m["keywords"][lang]):
            raise ValueError("Store keywords exceed the limit: " + lang)
    if any(set(shot["captions"]) != languages or not all(shot["captions"].values())
           for shot in m["screenshots"]):
        raise ValueError("Screenshot captions must cover all languages")


def check_wiring(m):
    """Check that packages consume the shared metadata and native assets."""
    import xml.etree.ElementTree as ET
    root = ET.parse(ROOT / META).getroot()
    if root.findtext("id") != m["app_id"]:
        raise ValueError("AppStream application ID differs from the product metadata")
    checks = {
        "data/meson.build": ["io.github.diegopn.ovenbird.metainfo.xml", "io.github.diegopn.ovenbird.desktop"],
        "packaging/deb/build.sh": ["sync.py summary", "sync.py deb-description", "sync.py debian-section"],
        "packaging/desktop/bundle.py": ['metadata["icon"]'],
        "build.rs": [m["windows_icon"], "rustc-link-arg-bins", "packaging/desktop/version.rc"],
        ".github/workflows/windows.yml": ["metadata/icons.py ico", "/DICON=", "/DAPP_NAME="],
    }
    for path, needles in checks.items():
        text = (ROOT / path).read_text(encoding="utf-8")
        if not all(needle in text for needle in needles):
            raise ValueError("Shared metadata is not wired into " + path)


def flatpark_outputs(m, directory, revision=None):
    descriptor = directory / "flatpark.yml"
    metainfo = directory / (m["app_id"] + ".metainfo.xml")
    d = descriptor.read_text(encoding="utf-8")
    for key, value in [("name", m["name"]), ("summary", m["summary"]),
                       ("website", m["urls"]["homepage"]), ("source_url", m["urls"]["vcs-browser"])]:
        d = field(d, key, json.dumps(value, ensure_ascii=False))
    d = replace_once(r"^  category: [^\n]*", "  category: " + m["flatpark_category"], d, "FlatPark category")
    for key, values in [("subcategories", m["flatpark_subcategories"]), ("tags", m["keywords"]["en"])]:
        d = replace_once(r"^  " + key + r": [^\n]*",
                         "  " + key + ": " + json.dumps(values, ensure_ascii=False), d, "FlatPark " + key)
    desktop = directory / (m["app_id"] + ".desktop")
    icon = directory / (m["app_id"] + ".svg")
    return {descriptor: d, metainfo: appstream_text(m, metainfo.read_text(encoding="utf-8"),
                                                  flatpark=True, revision=revision),
            desktop: desktop_text(m), icon: (ROOT / m["icon"]).read_text(encoding="utf-8")}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["check", "write", "name", "summary", "debian-section", "deb-description", "export-store"], nargs="?", default="check")
    parser.add_argument("--flatpark-dir", type=Path)
    parser.add_argument("--revision", help="Pin external catalog screenshots to a Git commit")
    parser.add_argument("--output", type=Path, help="Destination ZIP for export-store")
    args = parser.parse_args()
    m = read_config()
    if args.revision and not args.flatpark_dir:
        parser.error("--revision requires --flatpark-dir")
    if args.command == "export-store":
        if not args.output:
            parser.error("export-store requires --output")
        check_assets(m)
        export_store(m, args.output)
        return
    if args.command in ("name", "summary", "debian-section", "deb-description"):
        print({"name": m["name"], "summary": m["summary"], "debian-section": m["debian_section"],
               "deb-description": deb_description(m)}[args.command])
        return
    check_assets(m)
    if not args.flatpark_dir and args.command == "check":
        check_wiring(m)
    generated = ({ROOT / p: s for p, s in outputs(m).items()} if not args.flatpark_dir
                 else flatpark_outputs(m, args.flatpark_dir, args.revision))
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
