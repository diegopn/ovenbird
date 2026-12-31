import hashlib
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("snap_metadata", ROOT / "packaging/snap/publish_metadata.py")
snap_metadata = importlib.util.module_from_spec(spec)
spec.loader.exec_module(snap_metadata)


def media(kind, digest, name):
    return {"type": kind, "hash": digest * 64, "filename": name}


class SnapMetadataTests(unittest.TestCase):
    def test_official_images_match_shared_checksums(self):
        images = snap_metadata.screenshots(ROOT)
        config = json.loads((ROOT / "packaging/metadata/ovenbird.json").read_text())
        self.assertEqual([name for name, _, _ in images],
                         [Path(item["path"]).name for item in config["screenshots"]])
        for _, digest, data in images:
            self.assertEqual(digest, hashlib.sha256(data).hexdigest())

    def test_preserves_existing_media_and_orders_screenshots(self):
        current = [media("icon", "a", "icon.svg"), media("banner", "b", "banner.png"),
                   media("screenshot", "d", "other.png"), media("screenshot", "c", "first.png")]
        images = [("first.png", "c" * 64, b"first"), ("second.png", "e" * 64, b"second")]
        plan, uploads = snap_metadata.media_plan(current, images)
        self.assertEqual([item["hash"] for item in plan],
                         [letter * 64 for letter in "abce"])
        self.assertEqual(uploads, {"screenshot_1": ("second.png", b"second")})
        body, content_type = snap_metadata.multipart(plan, uploads)
        self.assertIn(b'name="info"', body)
        self.assertIn(b'filename="second.png"', body)
        self.assertIn(b"second", body)
        self.assertIn("multipart/form-data; boundary=", content_type)

    def test_replaces_only_screenshots_and_rejects_unknown_media_types(self):
        current = [media("screenshot", letter, letter + ".png") for letter in "abcd"]
        images = [("new.png", "e" * 64, b""), ("another.png", "f" * 64, b"")]
        plan, uploads = snap_metadata.media_plan(current, images)
        self.assertEqual([item["hash"] for item in plan], ["e" * 64, "f" * 64])
        self.assertEqual(len(uploads), 2)
        with self.assertRaisesRegex(ValueError, "Unrecognized"):
            snap_metadata.media_plan([{"type": "unknown"}], images)

    def test_refuses_duplicate_existing_screenshots(self):
        current = [media("screenshot", "a", "first.png"), media("screenshot", "a", "other.png")]
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            snap_metadata.media_plan(current, [])

    def test_does_not_write_when_listing_already_matches(self):
        images = snap_metadata.screenshots(ROOT)
        current = [media("icon", "a", "icon.svg")] + [
            {"type": "screenshot", "hash": digest, "filename": name} for name, digest, _ in images
        ]
        calls = []

        def send(url, auth, *args):
            calls.append((url, args))
            return {"snap_name": "ovenbird", "snap_id": "abc123"} if url.endswith("/info/ovenbird") else current

        snap_metadata.publish(ROOT, "test", send)
        self.assertEqual(len(calls), 2)
        self.assertTrue(all(not args for _, args in calls))

    def test_updates_with_post_and_checks_the_result(self):
        images = snap_metadata.screenshots(ROOT)
        original = [media("icon", "a", "icon.svg"), media("banner", "b", "banner.png"),
                    media("screenshot", "c", "old.png")]
        updated = original[:2] + [
            {"type": "screenshot", "hash": digest, "filename": name} for name, digest, _ in images
        ]
        calls = []

        def send(url, auth, *args):
            calls.append((url, args))
            if url.endswith("/info/ovenbird"):
                return {"snap_name": "ovenbird", "snap_id": "abc123"}
            if args:
                self.assertIn(b"image/png", args[0])
                return {}
            return updated if len(calls) > 3 else original

        snap_metadata.publish(ROOT, "test", send)
        self.assertEqual([len(args) for _, args in calls], [0, 0, 2, 0])

    def test_refreshes_expired_credentials_once(self):
        with patch.object(snap_metadata, "authorization", side_effect=lambda value: value), \
             patch.object(snap_metadata, "refresh_credentials", return_value="fresh") as refresh, \
             patch.object(snap_metadata, "publish", side_effect=[snap_metadata.AuthenticationRequired(), None]) as publish:
            snap_metadata.publish_with_refresh(ROOT, "original")
        refresh.assert_called_once_with("original")
        self.assertEqual([call.args for call in publish.call_args_list], [(ROOT, "original"), (ROOT, "fresh")])

    def test_does_not_retry_other_errors(self):
        with patch.object(snap_metadata, "authorization", return_value="auth"), \
             patch.object(snap_metadata, "refresh_credentials") as refresh, \
             patch.object(snap_metadata, "publish", side_effect=ValueError("conflict")):
            with self.assertRaisesRegex(ValueError, "conflict"):
                snap_metadata.publish_with_refresh(ROOT, "original")
        refresh.assert_not_called()

    def test_conflicts_are_reported_without_a_forced_retry(self):
        calls = []

        def send(url, auth, *args):
            calls.append((url, args))
            if url.endswith("/info/ovenbird"):
                return {"snap_name": "ovenbird", "snap_id": "abc123"}
            if args:
                raise ValueError("Snap Store media conflict")
            return []

        with self.assertRaisesRegex(ValueError, "conflict"):
            snap_metadata.publish(ROOT, "test", send)
        self.assertEqual([len(args) for _, args in calls], [0, 0, 2])


if __name__ == "__main__":
    unittest.main()
