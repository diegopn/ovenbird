"""Propose Ovenbird catalog metadata to FlatPark without merging it."""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import sys
import tempfile
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import Request, urlopen
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "packaging/metadata"))
import sync

UPSTREAM = "flatpark/flatpark"
FORK = "diegopn/flatpark"
BRANCH = "ovenbird-catalog-sync"
APP = "io.github.diegopn.ovenbird"
DIRECTORY = "registry/" + APP
FILES = (DIRECTORY + "/flatpark.yml", DIRECTORY + "/" + APP + ".metainfo.xml")


def api(path, data=None, method=None, missing=False):
    token = os.environ.get("FLATPARK_CATALOG_TOKEN")
    if not token:
        raise RuntimeError("Configure the FLATPARK_CATALOG_TOKEN repository secret")
    request = Request("https://api.github.com/" + path,
                      data=json.dumps(data).encode() if data is not None else None,
                      method=method,
                      headers={"Authorization": "Bearer " + token,
                               "Accept": "application/vnd.github+json",
                               "Content-Type": "application/json",
                               "X-GitHub-Api-Version": "2022-11-28"})
    try:
        with urlopen(request, timeout=30) as response:
            return json.load(response)
    except HTTPError as error:
        if missing and error.code == 404:
            return None
        raise RuntimeError(f"GitHub API returned HTTP {error.code} for {path}") from None


def read_file(repo, path, ref):
    result = api(f"repos/{repo}/contents/{path}?ref={quote(ref, safe='')}")
    if result.get("encoding") != "base64":
        raise ValueError("Unexpected file encoding: " + path)
    return base64.b64decode(result["content"]).decode("utf-8")


def generate(originals, revision):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("Expected a full release commit SHA")
    metadata = sync.read_config()
    sync.check_assets(metadata)
    if metadata["app_id"] != APP or metadata["urls"]["vcs-browser"] != "https://github.com/diegopn/ovenbird":
        raise ValueError("Unexpected application identity")
    with tempfile.TemporaryDirectory() as temporary:
        directory = Path(temporary)
        (directory / "flatpark.yml").write_text(originals[FILES[0]], encoding="utf-8")
        (directory / (APP + ".metainfo.xml")).write_text(originals[FILES[1]], encoding="utf-8")
        output = sync.flatpark_outputs(metadata, directory, revision)
        result = {FILES[0]: output[directory / "flatpark.yml"],
                  FILES[1]: output[directory / (APP + ".metainfo.xml")]}
    old = ET.fromstring(originals[FILES[1]])
    new = ET.fromstring(result[FILES[1]])
    if new.findtext("id") != APP:
        raise ValueError("Unexpected AppStream ID")
    if ET.tostring(old.find("releases")) != ET.tostring(new.find("releases")):
        raise ValueError("Catalog synchronization must preserve release history")
    images = new.findall("./screenshots/screenshot/image")
    prefix = "https://raw.githubusercontent.com/diegopn/ovenbird/" + revision + "/"
    if len(images) != len(metadata["screenshots"]) or not all(
            (image.text or "").startswith(prefix) for image in images):
        raise ValueError("Screenshots must be pinned to the release commit")
    return result


def run(revision):
    if api("user")["login"].lower() != "diegopn":
        raise ValueError("The catalog token must belong to the fork owner")
    upstream = api(f"repos/{UPSTREAM}/git/ref/heads/main")["object"]["sha"]
    base = api(f"repos/{UPSTREAM}/git/commits/{upstream}")["tree"]["sha"]
    originals = {path: read_file(UPSTREAM, path, upstream) for path in FILES}
    desired = generate(originals, revision)
    pulls_path = f"repos/{UPSTREAM}/pulls?state=open&base=main&head=diegopn%3A{BRANCH}"
    pulls = api(pulls_path)
    if desired == originals:
        print("The FlatPark catalog is already synchronized.")
        if pulls:
            print("An existing catalog PR remains open:", pulls[0]["html_url"])
        return

    ref = api(f"repos/{FORK}/git/ref/heads/{BRANCH}", missing=True)
    parents = [upstream]
    if ref:
        tip = ref["object"]["sha"]
        commit = api(f"repos/{FORK}/git/commits/{tip}")
        if not re.fullmatch(r"Synchronize Ovenbird catalog metadata \([0-9a-f]{40}\)", commit["message"]):
            raise ValueError("Catalog branch has unrecognized changes; review it before retrying")
        comparison = api(f"repos/{FORK}/compare/{upstream}...{tip}")
        if "files" not in comparison or any(
                item["filename"] not in FILES or item["status"] != "modified"
                for item in comparison["files"]):
            raise ValueError("Catalog branch contains changes outside the allowed files")
        current = {path: read_file(FORK, path, tip) for path in FILES}
        if current == desired:
            if pulls:
                print("Catalog PR is already current:", pulls[0]["html_url"])
                return
        else:
            parents = [tip, upstream] if tip != upstream else [tip]
    else:
        current = None

    if not ref or current != desired:
        # Git objects are shared across the fork network. Never force-update the branch.
        tree = api(f"repos/{FORK}/git/trees", {
            "base_tree": base,
            "tree": [{"path": path, "mode": "100644", "type": "blob", "content": desired[path]}
                     for path in FILES]})["sha"]
        commit = api(f"repos/{FORK}/git/commits", {
            "message": f"Synchronize Ovenbird catalog metadata ({revision})",
            "tree": tree, "parents": parents})["sha"]
        if ref:
            api(f"repos/{FORK}/git/refs/heads/{BRANCH}", {"sha": commit, "force": False}, "PATCH")
        else:
            api(f"repos/{FORK}/git/refs", {"ref": "refs/heads/" + BRANCH, "sha": commit})

    if not pulls:
        pull = api(f"repos/{UPSTREAM}/pulls", {
            "title": "Update Ovenbird catalog metadata",
            "head": "diegopn:" + BRANCH, "base": "main", "maintainer_can_modify": False,
            "body": f"Synchronize the description, search terms and screenshots from "
                    f"diegopn/ovenbird at `{revision}`. Release pins and history remain unchanged."})
        print("Catalog PR created:", pull["html_url"])
    else:
        print("Catalog PR updated:", pulls[0]["html_url"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("revision")
    args = parser.parse_args()
    try:
        run(args.revision)
    except (RuntimeError, ValueError, OSError) as error:
        sys.exit(str(error))
