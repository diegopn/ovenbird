#!/usr/bin/env python3
"""Assemble a relocatable GTK desktop bundle from the runner's native libraries."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess


def run(*args):
    return subprocess.check_output([str(a) for a in args], text=True)


def copy_tree(source, destination):
    if source.is_dir():
        shutil.copytree(source, destination, dirs_exist_ok=True, symlinks=False)


def resources(prefix, root, project):
    metadata = json.loads((project / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))
    share = root / "share"
    for name in ("glib-2.0/schemas", "icons/Adwaita", "icons/hicolor", "themes"):
        copy_tree(prefix / "share" / name, share / name)
    schemas = share / "glib-2.0/schemas"
    if schemas.is_dir():
        subprocess.run([str(prefix / "bin/glib-compile-schemas"), str(schemas)], check=True)
    copy_tree(project / "src/templates", share / metadata["app_id"] / "templates")
    icon = share / "icons/hicolor/scalable/apps" / (metadata["app_id"] + ".svg")
    icon.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(project / metadata["icon"], icon)
    for po in (project / "po").glob("*.po"):
        if po.name == "ovenbird.pot":
            continue
        dest = share / "locale" / po.stem / "LC_MESSAGES/ovenbird.mo"
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([str(prefix / "bin/msgfmt"), "-o", str(dest), str(po)], check=True)


def pixbuf(prefix, root):
    directory = prefix / "lib/gdk-pixbuf-2.0"
    modules = sorted(directory.glob("*/loaders/*")) if directory.is_dir() else []
    modules = [p for p in modules if p.suffix.lower() in (".dll", ".so", ".dylib")]
    if not modules:
        return []
    dests = []
    for module in modules:
        dest = root / "lib/gdk-pixbuf-2.0" / module.relative_to(directory)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(module, dest)
        dests.append(dest)
    query = shutil.which("gdk-pixbuf-query-loaders") or str(prefix / "bin/gdk-pixbuf-query-loaders")
    cache = run(query, *modules)
    mapping = {p.name.lower(): p.relative_to(root).as_posix() for p in dests}
    def replace(match):
        name = re.split(r"[/\\]+", match.group(1))[-1].lower()
        return '"@BUNDLE@/' + mapping[name] + '"' if name in mapping else match.group(0)
    cache = re.sub(r'^"([^"\n]+\.(?:dll|so|dylib))"', replace, cache, flags=re.M | re.I)
    (root / "loaders.cache.in").write_text(cache)
    return dests


def windows(prefix, root, binary, modules):
    root.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, root / "ovenbird.exe")
    available = {p.name.lower(): p for p in (prefix / "bin").glob("*") if p.suffix.lower() == ".dll"}
    queue = [root / "ovenbird.exe", *modules]
    seen = set()
    while queue:
        item = queue.pop()
        if item in seen:
            continue
        seen.add(item)
        output = run(os.environ.get("OBJDUMP", "objdump"), "-p", item)
        for name in re.findall(r"DLL Name:\s*(\S+)", output, re.I):
            source = available.get(name.lower())
            if source is None:
                continue  # Windows system DLL
            target = root / source.name
            if not target.exists():
                shutil.copy2(source, target)
            queue.append(target)


def macos(prefix, root, binary, modules):
    frameworks = root.parent / "Frameworks"
    frameworks.mkdir(parents=True, exist_ok=True)
    executable = root.parent / "MacOS/ovenbird"
    executable.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, executable)
    queue = [(binary, executable)]
    for module in modules:
        relative = module.relative_to(root / "lib/gdk-pixbuf-2.0")
        queue.append((prefix / "lib/gdk-pixbuf-2.0" / relative, module))
    copied = {}
    processed = set()
    def resolve(name, original):
        if name.startswith(("/usr/lib/", "/System/Library/")):
            return None
        if name.startswith("@loader_path/"):
            candidate = original.parent / name.removeprefix("@loader_path/")
        elif name.startswith("@rpath/"):
            tail = name.removeprefix("@rpath/")
            candidates = [original.parent / tail, prefix / "lib" / tail]
            candidates.extend((prefix / "opt").glob("*/lib/" + tail))
            candidate = next((p for p in candidates if p.exists()), None)
            if candidate is None:
                raise RuntimeError(f"Cannot resolve {name} from {original}")
        elif name.startswith("/"):
            candidate = Path(name)
        else:
            raise RuntimeError(f"Unexpected dependency {name} from {original}")
        if str(candidate).startswith(("/usr/lib/", "/System/Library/")):
            return None
        return candidate.resolve(strict=True)
    while queue:
        original, target = queue.pop()
        if target in processed:
            continue
        processed.add(target)
        target.chmod(target.stat().st_mode | 0o200)
        lines = run("otool", "-L", original).splitlines()[1:]
        for line in lines:
            name = line.strip().split(" (", 1)[0]
            if not name:
                continue
            if name == str(original) or (original.suffix == ".dylib" and name == str(original.resolve())):
                continue
            dependency = resolve(name, original)
            if dependency is None or dependency == original.resolve():
                continue
            filename = dependency.name
            if filename in copied and copied[filename] != dependency:
                raise RuntimeError(f"Conflicting libraries: {filename}")
            dest = frameworks / filename
            if filename not in copied:
                copied[filename] = dependency
                shutil.copy2(dependency, dest)
                queue.append((dependency, dest))
            relative = os.path.relpath(dest, target.parent)
            subprocess.run(["install_name_tool", "-change", name, "@loader_path/" + relative, str(target)], check=True)
        if target.parent == frameworks:
            subprocess.run(["install_name_tool", "-id", "@rpath/" + target.name, str(target)], check=True)
    for item in sorted(processed, key=lambda p: p == executable):
        subprocess.run(["codesign", "--force", "--sign", "-", str(item)], check=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("platform", choices=["windows", "macos"])
    parser.add_argument("prefix", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    args.root.mkdir(parents=True, exist_ok=True)
    resources(args.prefix, args.root, Path(__file__).resolve().parents[2])
    modules = pixbuf(args.prefix, args.root)
    {"windows": windows, "macos": macos}[args.platform](args.prefix, args.root, args.binary, modules)


if __name__ == "__main__":
    main()
