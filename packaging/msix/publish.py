"""Publish an MSIX bundle and localized listings through the Store submission API."""

import argparse
import copy
from email.utils import formatdate
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import struct
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[2]
API = "https://manage.devcenter.microsoft.com/v1.0/my/applications"
LOCALES = {"en": "en-us", "pt_BR": "pt-br", "es": "es-es", "fr": "fr-fr", "it": "it-it"}
BUNDLE_NS = "http://schemas.microsoft.com/appx/2013/bundle"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def load_listing(version, root=ROOT):
    require(re.fullmatch(r"\d+\.\d+\.\d+\.0", version), "Expected a four-part Store version")
    metadata = json.loads((root / "packaging/metadata/ovenbird.json").read_text(encoding="utf-8"))
    require(set(metadata["summaries"]) == set(LOCALES), "Expected five Store summaries")
    require(set(metadata["keywords"]) == set(LOCALES), "Expected five Store keyword lists")
    require(set(metadata["translations"]) == set(LOCALES) - {"en"}, "Missing Store translations")
    shots = metadata["screenshots"]
    require(1 <= len(shots) <= 10, "Expected 1 to 10 desktop screenshots")
    paths = set()
    for shot in shots:
        relative = shot["path"]
        require(re.fullmatch(r"data/screenshots/store/[A-Za-z0-9_-]+\.png", relative), "Invalid screenshot path")
        require(relative not in paths, "Duplicate screenshot")
        paths.add(relative)
        path = root / relative
        data = path.read_bytes()
        require(len(data) <= 50 * 1024 * 1024 and data[:8] == b"\x89PNG\r\n\x1a\n"
                and data[12:16] == b"IHDR", "Invalid screenshot PNG")
        width, height = struct.unpack(">II", data[16:24])
        require((width, height) == (shot["width"], shot["height"]) and width >= 1366 and height >= 768,
                "Invalid screenshot dimensions")
        require(hashlib.sha256(data).hexdigest() == metadata["asset_sha256"].get(relative),
                "Screenshot checksum mismatch")
        require(set(shot["captions"]) == set(LOCALES)
                and all(0 < len(c) <= 200 for c in shot["captions"].values()), "Invalid screenshot captions")
    listings = {}
    for lang, locale in LOCALES.items():
        content = metadata if lang == "en" else metadata["translations"][lang]
        keywords = metadata["keywords"][lang]
        features = content["features"]
        description = "\n\n".join([content["intro"], content["features_heading"] if lang != "en" else "Features",
                                     "\n".join("- " + f for f in features), *content["notes"]])
        require(0 < len(description) <= 10000 and 0 < len(features) <= 20
                and all(0 < len(f) <= 200 for f in features), "Invalid Store description or features")
        require(0 < len(keywords) <= 7 and all(0 < len(k) <= 40 for k in keywords)
                and sum(len(k.split()) for k in keywords) <= 21, "Invalid Store keywords")
        require(metadata["name"] and 0 < len(metadata["summaries"][lang]) <= 500, "Invalid Store title or summary")
        images = [{"fileName": f"Images/{locale}/{version}-{i:02d}-{Path(s['path']).name}",
                   "fileStatus": "PendingUpload", "imageType": "Screenshot", "description": s["captions"][lang]}
                  for i, s in enumerate(shots, 1)]
        listings[locale] = {"title": metadata["name"], "shortDescription": metadata["summaries"][lang],
                            "description": description, "features": features, "keywords": keywords, "images": images}
    return listings, [root / s["path"] for s in shots]


def inspect_bundle(bundle, version):
    require(bundle.is_file() and bundle.suffix.lower() == ".msixbundle", "Expected an MSIX bundle")
    require(re.fullmatch(r"\d+\.\d+\.\d+\.0", version), "Expected a four-part Store version")
    with zipfile.ZipFile(bundle) as archive:
        manifest = ET.fromstring(archive.read("AppxMetadata/AppxBundleManifest.xml"))
        files = set(archive.namelist())
    identity = manifest.find(f"{{{BUNDLE_NS}}}Identity")
    packages = manifest.findall(f"{{{BUNDLE_NS}}}Packages/{{{BUNDLE_NS}}}Package")
    require(identity is not None and identity.get("Name") and identity.get("Publisher"), "Invalid bundle identity")
    require(identity.get("Version") == version, "Bundle version differs from release version")
    architectures = [p.get("Architecture", "").lower() for p in packages if p.get("Type", "application").lower() == "application"]
    require(sorted(architectures) == ["arm64", "x64"], "Bundle must contain exactly x64 and arm64 applications")
    require(all(p.get("Version") == version and p.get("FileName") in files for p in packages),
            "Bundle package version or contents do not match the manifest")
    return identity.attrib


def update_submission(submission, listings, bundle_name):
    result = copy.deepcopy(submission)
    require(result.get("status") == "PendingCommit", "New submission is not a draft")
    result["targetPublishMode"] = "Immediate"
    require(isinstance(result.get("listings"), dict), "Missing Store listings")
    for locale, fields in listings.items():
        listing = result["listings"].setdefault(locale, {"baseListing": {}, "platformOverrides": {}})
        base = listing["baseListing"]
        old_images = base.get("images") or []
        kept = [image for image in old_images if image.get("imageType") != "Screenshot"]
        deleted = [dict(image, fileStatus="PendingDelete") for image in old_images
                   if image.get("imageType") == "Screenshot"]
        base.update(copy.deepcopy(fields))
        base["images"] = kept + deleted + copy.deepcopy(fields["images"])
    packages = result.get("applicationPackages")
    require(isinstance(packages, list) and packages, "Draft has no existing packages to replace")
    require(all(p.get("fileName") != bundle_name for p in packages), "Bundle filename already exists in draft")
    for package in packages:
        package["fileStatus"] = "PendingDelete"
    packages.append({"fileName": bundle_name, "fileStatus": "PendingUpload",
                     "minimumDirectXVersion": "None", "minimumSystemRam": "None"})
    return result


def make_archive(destination, bundle, bundle_name, listings, images):
    with zipfile.ZipFile(destination, "w", compression=zipfile.ZIP_STORED, allowZip64=True) as archive:
        archive.write(bundle, bundle_name)
        for listing in listings.values():
            for image, path in zip(listing["images"], images, strict=True):
                archive.write(path, image["fileName"])


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def request_json(method, url, data=None, token=None, form=False):
    headers = {"Accept": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if data is not None:
        headers["Content-Type"] = "application/x-www-form-urlencoded" if form else "application/json"
        data = urllib.parse.urlencode(data).encode() if form else json.dumps(data).encode()
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.build_opener(NoRedirect).open(request, timeout=120) as response:
            body = response.read()
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"Store API {method} failed with HTTP {error.code}") from None
    except (urllib.error.URLError, TimeoutError, OSError):
        raise RuntimeError(f"Store API {method} connection failed") from None
    return json.loads(body) if body else {}


def upload_archive(url, archive):
    target = urllib.parse.urlsplit(url)
    require(target.scheme == "https" and target.hostname and target.hostname.endswith(".blob.core.windows.net")
            and not target.username and not target.password and target.port in (None, 443)
            and target.query, "Unexpected Store upload URL")
    size = archive.stat().st_size
    require(size <= 5000 * 1024 * 1024, "Submission ZIP exceeds the single-blob upload limit")
    connection = http.client.HTTPSConnection(target.hostname, timeout=900)
    try:
        with archive.open("rb") as file:
            connection.request("PUT", target.path + "?" + target.query, body=file,
                               headers={"x-ms-blob-type": "BlockBlob", "x-ms-version": "2019-12-12",
                                        "x-ms-date": formatdate(usegmt=True),
                                        "Content-Type": "application/zip", "Content-Length": str(size)})
            response = connection.getresponse()
            response.read()
            require(response.status == 201, f"Store upload failed with HTTP {response.status}")
    except (OSError, http.client.HTTPException):
        raise RuntimeError("Store upload connection failed") from None
    finally:
        connection.close()


def publish(bundle_name, version, identity, listings, archive, env=os.environ):
    product = env.get("PRODUCT", "")
    tenant, client, secret = (env.get(k, "") for k in ("TENANT", "CLIENT", "CLIENT_SECRET"))
    require(re.fullmatch(r"9[A-Z0-9]{11}", product), "PRODUCT must be a Store product ID")
    require(all(re.fullmatch(r"[0-9a-fA-F-]{36}", v) for v in (tenant, client)) and secret,
            "TENANT, CLIENT and CLIENT_SECRET are required")
    token = request_json("POST", f"https://login.microsoftonline.com/{tenant}/oauth2/token",
                         {"grant_type": "client_credentials", "client_id": client, "client_secret": secret,
                          "resource": "https://manage.devcenter.microsoft.com"}, form=True)["access_token"]
    url = f"{API}/{product}"
    app = request_json("GET", url, token=token)
    require(app.get("primaryName") == "Ovenbird" and app.get("publisherName") == identity["Publisher"]
            and app.get("packageFamilyName", "").rsplit("_", 1)[0] == identity["Name"],
            "Store product does not match bundle identity")
    require(app.get("lastPublishedApplicationSubmission"), "Publish the first submission in Partner Center first")
    require(not app.get("pendingApplicationSubmission"), "A Store submission is already pending; inspect it first")
    published_id = str(app["lastPublishedApplicationSubmission"].get("id", ""))
    require(re.fullmatch(r"\d+", published_id), "Invalid published submission ID")
    published = request_json("GET", url + "/submissions/" + published_id, token=token)
    packages = published.get("applicationPackages")
    require(isinstance(packages, list) and packages, "Cannot verify published packages")
    for package in packages:
        previous = package.get("version", "")
        require(re.fullmatch(r"\d+\.\d+\.\d+\.\d+", previous), "Cannot verify published package version")
        require(tuple(map(int, previous.split("."))) < tuple(map(int, version.split("."))),
                "Store already has this version or a newer one")
    draft = request_json("POST", url + "/submissions", token=token)
    draft_id = str(draft.get("id", ""))
    require(re.fullmatch(r"\d+", draft_id), "Invalid Store submission ID")
    print(f"Created Store draft {draft_id}; inspect this draft if the workflow fails", flush=True)
    submission_url = url + "/submissions/" + draft_id
    updated = update_submission(draft, listings, bundle_name)
    upload_url = draft.get("fileUploadUrl", "")
    request_json("PUT", submission_url, updated, token)
    upload_archive(upload_url, archive)
    request_json("POST", submission_url + "/commit", token=token)
    for _ in range(80):
        status = request_json("GET", submission_url + "/status", token=token).get("status")
        if status in ("PreProcessing", "Certification", "Release", "Publishing", "Published", "PendingPublication"):
            print(f"Store accepted submission {draft_id}: {status}")
            return
        require(status in ("CommitStarted", "PendingCommit"), f"Store submission {draft_id} failed or needs review")
        time.sleep(15)
    raise RuntimeError(f"Timed out checking submission {draft_id}; inspect it before retrying")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--version", required=True, help="Expected four-part MSIX bundle version")
    parser.add_argument("--publish", action="store_true", help="Create and commit a real Store submission")
    args = parser.parse_args()
    listings, images = load_listing(args.version)
    identity = inspect_bundle(args.bundle, args.version)
    if not args.publish:
        print("Local validation passed for five Store listings and both bundle architectures")
        return
    with tempfile.TemporaryDirectory() as directory:
        archive = Path(directory) / "submission.zip"
        bundle_name = f"Ovenbird_{args.version}.msixbundle"
        make_archive(archive, args.bundle, bundle_name, listings, images)
        publish(bundle_name, args.version, identity, listings, archive)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, zipfile.BadZipFile, ET.ParseError, RuntimeError) as error:
        raise SystemExit(f"Store publication stopped: {error}") from None
