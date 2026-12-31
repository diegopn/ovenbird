"""Update Snap Store screenshots with conflict checks."""

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.request
import uuid


ROOT = Path(__file__).resolve().parents[2]
STORE = "https://dashboard.snapcraft.io/dev/api"


def screenshots(root):
    metadata = json.loads((root / "packaging/metadata/ovenbird.json").read_text())
    images = []
    for entry in metadata["screenshots"]:
        path = (root / entry["path"]).resolve()
        if path.parent != (root / "data/screenshots/store").resolve() or not re.fullmatch(
            r"[A-Za-z0-9._-]+\.png", path.name
        ):
            raise ValueError("Invalid screenshot path")
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if not data.startswith(b"\x89PNG\r\n\x1a\n") or digest != metadata["asset_sha256"][entry["path"]]:
            raise ValueError(f"Invalid screenshot or checksum: {path.name}")
        images.append((path.name, digest, data))
    if not 1 <= len(images) <= 5 or len({image[1] for image in images}) != len(images):
        raise ValueError("Expected one to five distinct screenshots")
    return images


def authorization(encoded):
    # Snapcraft exports Ubuntu One root and discharge macaroons as base64 JSON.
    try:
        from pymacaroons import Macaroon

        credentials = json.loads(base64.b64decode(encoded, validate=True))
        if credentials["t"] != "u1-macaroon":
            raise ValueError()
        root, discharge = credentials["v"]["r"], credentials["v"]["d"]
        bound = Macaroon.deserialize(root).prepare_for_request(
            Macaroon.deserialize(discharge)
        ).serialize()
        return f"Macaroon root={root}, discharge={bound}"
    except Exception:
        raise ValueError("Invalid Snap Store credentials or missing pymacaroons") from None


class AuthenticationRequired(ValueError):
    pass


def refresh_credentials(encoded):
    try:
        credentials = json.loads(base64.b64decode(encoded, validate=True))
        discharge = credentials["v"]["d"]
        req = urllib.request.Request(
            "https://login.ubuntu.com/api/v2/tokens/refresh",
            data=json.dumps({"discharge_macaroon": discharge}).encode(),
            headers={"Content-Type": "application/json", "Accept": "application/json"},
            method="POST",
        )
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60) as response:
            refreshed = json.load(response)["discharge_macaroon"]
        if not isinstance(refreshed, str) or not refreshed:
            raise ValueError()
        credentials["v"]["d"] = refreshed
        return base64.b64encode(json.dumps(credentials).encode()).decode()
    except (ValueError, KeyError, TypeError, urllib.error.URLError, TimeoutError):
        raise ValueError("Could not refresh Snap Store credentials") from None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def request(url, auth, data=None, content_type=None):
    headers = {"Authorization": auth, "Accept": "application/json"}
    if content_type:
        headers["Content-Type"] = content_type
    req = urllib.request.Request(url, data=data, headers=headers)
    try:
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        if error.code == 401:
            raise AuthenticationRequired("Snap Store authentication expired") from None
        if error.code == 409:
            raise ValueError("Snap Store media conflict; review the listing before retrying") from None
        raise ValueError(f"Snap Store request failed (HTTP {error.code})") from None
    except (urllib.error.URLError, TimeoutError):
        raise ValueError("Could not reach the Snap Store") from None


def media_plan(current, images):
    # Keep icons and banners while replacing screenshots in the shared order.
    preserved = []
    existing = {}
    for item in current:
        kind, digest, filename = item.get("type"), item.get("hash"), item.get("filename")
        if (kind not in ("icon", "banner", "screenshot") or
                not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest) or
                not isinstance(filename, str) or not filename):
            raise ValueError("Unrecognized existing store media; review the listing manually")
        record = {"type": kind, "hash": digest, "filename": filename}
        if kind == "screenshot":
            if digest in existing:
                raise ValueError("Duplicate store screenshots; review the listing manually")
            existing[digest] = record
        else:
            preserved.append(record)
    uploads = {}
    for index, (filename, digest, data) in enumerate(images):
        if digest in existing:
            preserved.append(existing[digest])
        else:
            key = f"screenshot_{index}"
            preserved.append({"type": "screenshot", "hash": digest, "filename": filename, "key": key})
            uploads[key] = (filename, data)
    return preserved, uploads


def multipart(info, uploads):
    boundary = "ovenbird-" + uuid.uuid4().hex
    parts = [
        f'--{boundary}\r\nContent-Disposition: form-data; name="info"\r\n\r\n'.encode(),
        json.dumps(info).encode(), b"\r\n",
    ]
    for key, (filename, data) in uploads.items():
        parts.extend([
            (f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"; '
             f'filename="{filename}"\r\nContent-Type: image/png\r\n\r\n').encode(),
            data, b"\r\n",
        ])
    parts.append(f"--{boundary}--\r\n".encode())
    return b"".join(parts), f"multipart/form-data; boundary={boundary}"


def publish(root, auth, send=request):
    images = screenshots(root)
    info = send(f"{STORE}/snaps/info/ovenbird", auth)
    snap_id = info.get("snap_id", "")
    if info.get("snap_name") != "ovenbird" or not re.fullmatch(r"[A-Za-z0-9]+", snap_id):
        raise ValueError("Could not identify the ovenbird Snap")
    url = f"{STORE}/snaps/{snap_id}/binary-metadata"
    current = send(url, auth)
    plan, uploads = media_plan(current, images)
    previous_order = [item["hash"] for item in current if item["type"] == "screenshot"]
    planned_order = [item["hash"] for item in plan if item["type"] == "screenshot"]
    if uploads or previous_order != planned_order:
        data, content_type = multipart(plan, uploads)
        send(url, auth, data, content_type)
        updated = send(url, auth)
        expected = {(item["type"], item["hash"]) for item in plan}
        actual = {(item["type"], item["hash"]) for item in updated}
        order = [item["hash"] for item in updated if item["type"] == "screenshot"]
        if not expected <= actual or order != planned_order:
            raise ValueError("Store did not confirm the requested media and order; review the listing")
    print("Snap Store screenshots match the shared listing.")


def publish_with_refresh(root, credentials):
    try:
        publish(root, authorization(credentials))
    except AuthenticationRequired:
        publish(root, authorization(refresh_credentials(credentials)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="Release source directory")
    args = parser.parse_args()
    try:
        publish_with_refresh(args.root, os.environ.get("SNAPCRAFT_STORE_CREDENTIALS", ""))
    except (ValueError, OSError, KeyError, TypeError) as error:
        print(f"Snap Store listing update stopped: {error}", file=sys.stderr)
        sys.exit(1)
