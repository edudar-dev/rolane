"""Manual publish rules of .github/scripts/validate_release.py; no network."""

import json
import os
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / ".github" / "scripts"))

from validate_release import Refusal, check, main  # noqa: E402

OLDER = "v0.1.0"
NEWER = "v0.2.0"


def releases(latest=OLDER, **changes):
    """A reader of published stable releases, recording the paths it was asked for."""
    asked = []

    def read_release(path):
        asked.append(path)
        tag = latest if path == "latest" else path.removeprefix("tags/")
        return {"tag_name": tag, "draft": False, "prerelease": False} | changes

    read_release.asked = asked
    return read_release


class ManualPublishTests(unittest.TestCase):
    def test_publishes_an_enabled_channel_from_a_published_release(self):
        for channel in ("npm", "pypi", "homebrew"):
            with self.subTest(channel=channel):
                check(OLDER, channel, False, True, releases())

    def test_refuses_anything_but_a_stable_tag_before_reading_releases(self):
        hostile = ("", "0.1.0", "v0.1", "v0.1.0-rc.1", " v0.1.0", "v0.1.0\n",
                   "v01.0.0", "v0.1.0/../latest", "v0.1.0; id", "$(id)")
        for tag in hostile:
            with self.subTest(tag=tag):
                read_release = releases()
                with self.assertRaises(Refusal):
                    check(tag, "pypi", True, True, read_release)
                self.assertEqual(read_release.asked, [])

    def test_refuses_drafts_and_prereleases(self):
        for changes in ({"draft": True}, {"prerelease": True}):
            with self.subTest(changes=changes), self.assertRaises(Refusal):
                check(OLDER, "pypi", True, True, releases(**changes))

    def test_reports_a_release_that_cannot_be_read(self):
        def read_release(path):
            raise OSError("Not Found")

        with self.assertRaises(OSError):
            check(OLDER, "pypi", True, True, read_release)

    def test_refuses_to_publish_a_disabled_channel(self):
        with self.assertRaisesRegex(Refusal, "PUBLISH_PYPI"):
            check(OLDER, "pypi", False, False, releases())

    def test_dry_runs_a_disabled_channel(self):
        check(OLDER, "homebrew", True, False, releases(latest=NEWER))

    def test_refuses_to_downgrade_homebrew(self):
        with self.assertRaisesRegex(Refusal, NEWER):
            check(OLDER, "homebrew", False, True, releases(latest=NEWER))

    def test_publishes_an_older_release_to_the_versioned_registries(self):
        for channel in ("npm", "pypi"):
            with self.subTest(channel=channel):
                check(OLDER, channel, False, True, releases(latest=NEWER))


class DispatchEnvironmentTests(unittest.TestCase):
    ENVIRONMENT = {
        "GITHUB_REPOSITORY": "example/rolane",
        "RELEASE_TAG": OLDER,
        "CHANNEL": "pypi",
        "DRY_RUN": "false",
        "PUBLISH_PYPI": "true",
        "PUBLISH_NPM": "false",
    }

    def run_main(self, **changes):
        release = {"tag_name": OLDER, "draft": False, "prerelease": False}
        reply = subprocess.CompletedProcess([], 0, stdout=json.dumps(release))
        with patch.dict(os.environ, self.ENVIRONMENT | changes):
            with patch("subprocess.run", return_value=reply) as gh:
                main()
        return [call.args[0] for call in gh.call_args_list]

    def test_reads_the_release_from_the_running_repository(self):
        self.assertEqual(
            self.run_main(),
            [["gh", "api", f"repos/example/rolane/releases/tags/{OLDER}"]],
        )

    def test_takes_the_gate_of_the_selected_channel(self):
        with self.assertRaisesRegex(SystemExit, "PUBLISH_NPM"):
            self.run_main(CHANNEL="npm")

    def test_treats_anything_but_true_as_a_real_publish(self):
        for dry_run in ("false", ""):
            with self.subTest(dry_run=dry_run), self.assertRaises(SystemExit):
                self.run_main(DRY_RUN=dry_run, PUBLISH_PYPI="false")
        self.run_main(DRY_RUN="true", PUBLISH_PYPI="false")

    def test_fails_when_github_has_no_such_release(self):
        missing = subprocess.CalledProcessError(1, "gh")
        with patch.dict(os.environ, self.ENVIRONMENT):
            with patch("subprocess.run", side_effect=missing):
                with self.assertRaises(subprocess.CalledProcessError):
                    main()


if __name__ == "__main__":
    unittest.main()
