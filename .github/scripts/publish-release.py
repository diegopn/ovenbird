"""Publish already verified artifacts from one exact main commit."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

repo = os.environ["GITHUB_REPOSITORY"]
config = json.loads(Path(".github/release-publication.json").read_text())
source = config["source_sha"]
tag = config["tag"]


def command(*args):
    return subprocess.check_output(args, text=True)


def api(path):
    return json.loads(command("gh", "api", path))


if not re.fullmatch(r"[0-9a-f]{40}", source):
    raise SystemExit("Invalid source SHA")
if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
    raise SystemExit("Invalid release tag")

# The published binaries must match the application tree on main. Only the
# publication machinery may differ from the validated source commit.
subprocess.run(["git", "merge-base", "--is-ancestor", source, "HEAD"], check=True)
subprocess.run([
    "git", "diff", "--exit-code", source, "HEAD", "--", ".",
    ":!.github/release-publication.json", ":!.github/workflows/publish-release.yml",
    ":!.github/scripts/publish-release.py",
], check=True)
release = json.loads(command("gh", "release", "view", tag, "--repo", repo, "--json", "body,tagName"))
specs = {
    "release-rpm.yml": {"ovenbird-rpm-aarch64": [".rpm"], "ovenbird-rpm-x86_64": [".rpm"]},
    "release-deb.yml": {"ovenbird-deb-arm64": [".deb"], "ovenbird-deb-amd64": [".deb"]},
    "release-appimage.yml": {"ovenbird-appimage-aarch64": [".AppImage"], "ovenbird-appimage-x86_64": [".AppImage"]},
    "release-snap.yml": {"ovenbird-snap-arm64": [".snap"], "ovenbird-snap-amd64": [".snap"]},
    "windows.yml": {"ovenbird-windows-x86_64": [".exe", ".zip"],
                    "ovenbird-windows-arm64": [".exe", ".zip"]},
    "macos.yml": {"ovenbird-macos-arm64": [".dmg", ".zip"]},
}
pages = json.loads(command("gh", "api", "--paginate", "--slurp",
    f"repos/{repo}/actions/runs?head_sha={source}&event=push&per_page=100"))
runs = [run for page in pages for run in page["workflow_runs"]]

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    output = root / "assets"
    output.mkdir()
    for workflow, artifacts in specs.items():
        matches = [r for r in runs if r["path"] == ".github/workflows/" + workflow
                   and r["head_sha"] == source and r["conclusion"] == "success"
                   and r["head_branch"] == "main"]
        if not matches:
            raise SystemExit(f"No successful main run for {workflow} at {source}")
        run = max(matches, key=lambda r: r["run_number"])
        available = json.loads(command("gh", "api", f"repos/{repo}/actions/runs/{run['id']}/artifacts?per_page=100"))["artifacts"]
        for name, extensions in artifacts.items():
            if not any(a["name"] == name and not a["expired"] for a in available):
                raise SystemExit(f"Missing or expired artifact {name}")
            folder = root / name
            subprocess.run(["gh", "run", "download", str(run["id"]), "--repo", repo,
                            "--name", name, "--dir", str(folder)], check=True)
            for extension in extensions:
                files = [p for p in folder.rglob("*") if p.is_file() and p.name.endswith(extension)]
                if not files or (extension != ".rpm" and len(files) != 1):
                    raise SystemExit(f"Unexpected {extension} count in {name}: {len(files)}")
                for file in files:
                    dest = output / f"{file.name[:-len(extension)]}-{source[:7]}{extension}"
                    if dest.exists():
                        raise SystemExit(f"Duplicate asset {dest.name}")
                    shutil.copyfile(file, dest)

    sums = []
    for file in sorted(output.iterdir()):
        digest = hashlib.file_digest(file.open("rb"), "sha256").hexdigest()
        sums.append(f"{digest}  {file.name}\n")
    (output / f"SHA256SUMS-{source[:7]}.txt").write_text("".join(sums))
    subprocess.run(["gh", "release", "upload", tag, *map(str, sorted(output.iterdir())),
                    "--repo", repo, "--clobber"], check=True)
    body = release["body"] or ""
    start, end = "<!-- verified-packages:start -->", "<!-- verified-packages:end -->"
    section = (f"{start}\n### Pacotes adicionais\n\n"
               f"RPM, DEB, Snap, AppImage, Windows x64/ARM64 e macOS Apple Silicon foram "
               f"compilados e validados a partir do commit \x60{source}\x60 da \x60main\x60. "
               "A tag desta release permanece no commit original. Os Flatpaks existentes "
               f"foram preservados. Consulte o arquivo SHA256SUMS para verificar os novos pacotes.\n{end}")
    if start in body and end in body:
        body = re.sub(re.escape(start) + r".*?" + re.escape(end), lambda _: section, body, flags=re.S)
    else:
        body = body.rstrip() + "\n\n" + section + "\n"
    notes = root / "notes.md"
    notes.write_text(body)
    subprocess.run(["gh", "release", "edit", tag, "--repo", repo, "--notes-file", str(notes)], check=True)

# Delete only explicitly listed branches whose current tips are ancestors of
# both protected branches. Never delete main or develop.
for branch in config.get("remove_merged_branches", []):
    if branch in ("main", "develop"):
        raise SystemExit("Protected branch in cleanup list")
    result = subprocess.run(["gh", "api", f"repos/{repo}/git/ref/heads/{branch}"],
                            capture_output=True, text=True)
    if result.returncode:
        if "404" in result.stderr:
            print(f"Already absent: {branch}")
            continue
        raise RuntimeError(result.stderr)
    tip = json.loads(result.stdout)["object"]["sha"]
    for target in ("main", "develop"):
        comparison = api(f"repos/{repo}/compare/{tip}...{target}")
        if comparison["merge_base_commit"]["sha"] != tip:
            raise SystemExit(f"Refusing to delete {branch}: not merged into {target}")
    subprocess.run(["gh", "api", "--method", "DELETE", f"repos/{repo}/git/refs/heads/{branch}"], check=True)
    print(f"Deleted merged branch: {branch}")
