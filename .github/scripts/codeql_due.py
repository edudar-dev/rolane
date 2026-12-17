"""Decide whether a CodeQL run has anything new on main to analyze."""

import json
import os
import subprocess


def analysis_due(event, head, read_last_analyzed):
    """Whether the run started by `event` should analyze the commit `head`.

    `read_last_analyzed()` returns the commit of the last successful run of the
    workflow on main, or None if there is none.
    """
    # A run that skips also succeeds, but only at a commit an earlier run analyzed.
    return event != "schedule" or read_last_analyzed() != head


def main():
    """Write `due` for codeql.yml to GITHUB_OUTPUT."""
    repository = os.environ["GITHUB_REPOSITORY"]

    def read_last_analyzed():
        runs = (
            f"repos/{repository}/actions/workflows/codeql.yml/runs"
            "?branch=main&status=success&per_page=1"
        )
        command = ["gh", "api", runs]
        reply = subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True)
        found = json.loads(reply.stdout)["workflow_runs"]
        return found[0]["head_sha"] if found else None

    due = analysis_due(
        os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_SHA"], read_last_analyzed
    )
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"due={'true' if due else 'false'}\n")


if __name__ == "__main__":
    main()
