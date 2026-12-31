import copy
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

SPEC = importlib.util.spec_from_file_location(
    "msix_publish", Path(__file__).resolve().parents[1] / "publish.py"
)
publish = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(publish)

VERSION = "1.8.42.0"
IDENTITY = {"Name": "Example.Ovenbird", "Publisher": "CN=Example"}
ENV = {"PRODUCT": "9NBLGGH4R315", "TENANT": "1" * 36, "CLIENT": "2" * 36, "CLIENT_SECRET": "secret"}


def bundle(path, architectures=("x64", "arm64"), version=VERSION):
    packages = "".join(f'<Package Type="application" Architecture="{arch}" Version="{version}" '
                       f'FileName="{arch}.msix" />' for arch in architectures)
    manifest = (f'<Bundle xmlns="{publish.BUNDLE_NS}"><Identity Name="Example.Ovenbird" '
                f'Publisher="CN=Example" Version="{version}"/><Packages>{packages}</Packages></Bundle>')
    with zipfile.ZipFile(path, "w") as archive:
        archive.writestr("AppxMetadata/AppxBundleManifest.xml", manifest)
        for arch in architectures:
            archive.writestr(f"{arch}.msix", b"package")


class PublishTests(unittest.TestCase):
    def test_listings_and_archive_use_identical_local_images(self):
        listings, images = publish.load_listing(VERSION)
        self.assertEqual(set(listings), set(publish.LOCALES.values()))
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source, archive = root / "input.msixbundle", root / "submission.zip"
            bundle(source)
            self.assertEqual(publish.inspect_bundle(source, VERSION), IDENTITY | {"Version": VERSION})
            publish.make_archive(archive, source, "Ovenbird.msixbundle", listings, images)
            with zipfile.ZipFile(archive) as z:
                self.assertEqual(len(z.namelist()), 1 + 5 * len(images))
                for listing in listings.values():
                    self.assertEqual(listing["title"], "Ovenbird")
                    for image, path in zip(listing["images"], images, strict=True):
                        self.assertEqual(z.read(image["fileName"]), path.read_bytes())

    def test_wrong_bundle_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "input.msixbundle"
            bundle(source, ("x64",))
            with self.assertRaisesRegex(ValueError, "exactly x64 and arm64"):
                publish.inspect_bundle(source, VERSION)
            bundle(source)
            with self.assertRaisesRegex(ValueError, "version differs"):
                publish.inspect_bundle(source, "1.8.43.0")

    def test_draft_replaces_only_target_screenshots_and_packages(self):
        listings, _ = publish.load_listing(VERSION)
        draft = {"status": "PendingCommit", "pricing": {"priceId": "Free"}, "listings": {
            "en-us": {"baseListing": {"images": [
                {"imageType": "Screenshot", "id": "1", "fileStatus": "Uploaded"},
                {"imageType": "Icon", "id": "2", "fileStatus": "Uploaded"}]}}},
            "applicationPackages": [{"fileName": "old.msixbundle", "fileStatus": "Uploaded"}]}
        original = copy.deepcopy(draft)
        updated = publish.update_submission(draft, listings, "new.msixbundle")
        self.assertEqual(draft, original)
        self.assertEqual(updated["pricing"], draft["pricing"])
        self.assertEqual(updated["targetPublishMode"], "Immediate")
        images = updated["listings"]["en-us"]["baseListing"]["images"]
        self.assertEqual([(i["imageType"], i["fileStatus"]) for i in images[:2]],
                         [("Icon", "Uploaded"), ("Screenshot", "PendingDelete")])
        self.assertEqual([p["fileStatus"] for p in updated["applicationPackages"]],
                         ["PendingDelete", "PendingUpload"])

    def test_pending_submission_is_never_overwritten(self):
        app = {"primaryName": "Ovenbird", "publisherName": IDENTITY["Publisher"],
               "packageFamilyName": "Example.Ovenbird_hash", "lastPublishedApplicationSubmission": {"id": "1"},
               "pendingApplicationSubmission": {"id": "2"}}
        with patch.object(publish, "request_json", side_effect=[{"access_token": "token"}, app]) as request:
            with self.assertRaisesRegex(ValueError, "already pending"):
                publish.publish("new.msixbundle", VERSION, IDENTITY, {}, Path("unused"), ENV)
            self.assertEqual([call.args[0] for call in request.call_args_list], ["POST", "GET"])

    def test_published_version_must_be_older(self):
        app = {"primaryName": "Ovenbird", "publisherName": IDENTITY["Publisher"],
               "packageFamilyName": "Example.Ovenbird_hash", "lastPublishedApplicationSubmission": {"id": "1"}}
        with patch.object(publish, "request_json", side_effect=[{"access_token": "token"}, app,
                          {"applicationPackages": [{"version": VERSION}]}]) as request:
            with self.assertRaisesRegex(ValueError, "newer one"):
                publish.publish("new.msixbundle", VERSION, IDENTITY, {}, Path("unused"), ENV)
            self.assertEqual(request.call_count, 3)

    def test_publish_updates_uploads_and_commits_in_order(self):
        app = {"primaryName": "Ovenbird", "publisherName": IDENTITY["Publisher"],
               "packageFamilyName": "Example.Ovenbird_hash", "lastPublishedApplicationSubmission": {"id": "1"}}
        draft = {"id": "2", "status": "PendingCommit", "fileUploadUrl": "https://example.invalid/secret",
                 "listings": {}, "applicationPackages": [{"fileName": "old.msixbundle"}]}
        responses = [{"access_token": "token"}, app, {"applicationPackages": [{"version": "1.8.41.0"}]},
                     draft, {}, {}, {"status": "PreProcessing"}]
        listings, _ = publish.load_listing(VERSION)
        calls = []

        def request(method, *args, **kwargs):
            calls.append(method)
            return responses.pop(0)

        with patch.object(publish, "request_json", side_effect=request), \
             patch.object(publish, "upload_archive", side_effect=lambda *args: calls.append("UPLOAD")):
            publish.publish("new.msixbundle", VERSION, IDENTITY, listings, Path("unused"), ENV)
        self.assertEqual(calls, ["POST", "GET", "GET", "POST", "PUT", "UPLOAD", "POST", "GET"])

    def test_untrusted_upload_url_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "Unexpected Store upload URL"):
            publish.upload_archive("https://example.com/blob?secret=1", Path("unused"))


if __name__ == "__main__":
    unittest.main()
