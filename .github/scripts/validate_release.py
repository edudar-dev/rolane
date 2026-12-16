"""Refuse an unsafe manual publish of an existing release before any channel runs."""

import json
import os
import re
import subprocess
import sys

STABLE_TAG = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


class Refusal(Exception):
    """The release must not be published as requested."""


def check(tag, channel, dry_run, enabled, read_release):
    """Raise Refusal unless `tag` may be published to `channel`.

    `read_release(path)` returns the GitHub API reply for `releases/<path>`.
    `enabled` is whether the channel's PUBLISH_* variable is true.
    """
    # Checked first: the tag becomes part of an API path.
    if not STABLE_TAG.fullmatch(tag):
        raise Refusal(f"release_tag must be a stable tag such as v1.2.3, not {tag!r}")
    release = read_release(f"tags/{tag}")
    if release["draft"] or release["prerelease"]:
        raise Refusal(f"release {tag} is a draft or a prerelease")
    if dry_run:
        return
    if not enabled:
        raise Refusal(f"set the variable PUBLISH_{channel.upper()} to true to publish")
    # The tap holds one formula, so any release but the latest would downgrade it.
    # npm and PyPI keep every version and refuse the ones they already have.
    if channel == "homebrew":
        latest = read_release("latest")["tag_name"]
        if latest != tag:
            raise Refusal(f"Homebrew takes only the latest release, {latest}, not {tag}")


def main():
    """Check the dispatch inputs that release.yml passes in the environment."""
    repository = os.environ["GITHUB_REPOSITORY"]
    channel = os.environ["CHANNEL"]

    def read_release(path):
        command = ["gh", "api", f"repos/{repository}/releases/{path}"]
        reply = subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True)
        return json.loads(reply.stdout)

    try:
        check(
            os.environ["RELEASE_TAG"],
            channel,
            os.environ["DRY_RUN"] == "true",
            os.environ[f"PUBLISH_{channel.upper()}"] == "true",
            read_release,
        )
    except Refusal as refusal:
        sys.exit(f"::error::{refusal}")


if __name__ == "__main__":
    main()
