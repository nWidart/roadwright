import unittest
from unittest.mock import Mock, patch, mock_open

from android_release import API, next_code, promotion, check_destination, publish


def play_session(result):
    # Create an edit, read the empty destination, upload or look up a build,
    # then update the destination and commit the edit.
    session = Mock()
    session.request.side_effect = [
        Mock(**{"json.return_value": body}) for body in [{"id": "42"}, {}, result, {}, {}]
    ]
    return session


class AndroidRelease(unittest.TestCase):
    def test_code_uses_all_android_versions(self):
        tags = ["web-v2.0.0", "ios-v3.0.0-b100", "android-v1.0.0-b12", "android-v2.0.0-b9"]
        self.assertEqual(next_code(tags), 13)
        self.assertEqual(next_code(tags, "50"), 51)
        self.assertEqual(next_code([]), 1)
        for floor in ["-1", "2100000000", "bad"]:
            with self.assertRaises(ValueError):
                next_code([], floor)

    def test_promote_only_the_reviewed_build(self):
        release = dict(versionCodes=["23"], status="completed", releaseNotes=[{"text": "Test"}])
        self.assertEqual(promotion([release], 23), release)
        for change in [dict(status="draft"), dict(versionCodes=["24"]), dict(versionCodes=["23", "24"])]:
            with self.assertRaises(ValueError):
                promotion([{**release, **change}], 23)

    def test_never_replace_a_rollout_or_downgrade(self):
        check_destination([], 23)
        check_destination([dict(status="completed", versionCodes=["22"])], 23)
        for status, code in [("halted", "22"), ("inProgress", "22"), ("completed", "24"), ("draft", "21")]:
            with self.assertRaises(ValueError):
                check_destination([dict(status=status, versionCodes=[code])], 23)

    def test_promote_without_rebuilding_or_uploading(self):
        for track, source, destination in [("closed", "internal", "alpha"), ("production", "alpha", "production")]:
            release = dict(versionCodes=["23"], status="completed", releaseNotes=[{"text": "Test"}])
            session = play_session({"releases": [release]})
            publish(session, track, 23)
            calls = session.request.call_args_list
            self.assertEqual([call.args for call in calls], [
                ("POST", API), ("GET", f"{API}/42/tracks/{destination}"),
                ("GET", f"{API}/42/tracks/{source}"), ("PUT", f"{API}/42/tracks/{destination}"),
                ("POST", f"{API}/42:commit"),
            ])
            self.assertEqual(calls[3].kwargs["json"]["releases"], [release])

    @patch("android_release.Path.open", mock_open(read_data=b"bundle"))
    @patch("android_release.Path.read_text", return_value="Player notes")
    def test_internal_upload_checks_bundle_before_committing(self, notes):
        for code in [23, 24]:
            session = play_session({"versionCode": code})
            if code == 23:
                publish(session, "internal", 23)
                body = session.request.call_args_list[3].kwargs["json"]
                self.assertEqual(body["track"], "internal")
                self.assertEqual(body["releases"][0]["releaseNotes"][0]["text"], "Player notes")
                self.assertEqual(session.request.call_args.args, ("POST", f"{API}/42:commit"))
            else:
                with self.assertRaises(ValueError):
                    publish(session, "internal", 23)
                self.assertEqual(session.request.call_count, 3)


if __name__ == "__main__":
    unittest.main()
