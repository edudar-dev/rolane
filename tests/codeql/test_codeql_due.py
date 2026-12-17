"""Skip rule of .github/scripts/codeql_due.py; no network."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / ".github" / "scripts"))

from codeql_due import analysis_due, main  # noqa: E402

ANALYZED = "a" * 40
NEWER = "b" * 40


class AnalysisDueTests(unittest.TestCase):
    def test_a_scheduled_run_skips_the_commit_already_analyzed(self):
        self.assertIs(analysis_due("schedule", ANALYZED, lambda: ANALYZED), False)

    def test_a_scheduled_run_analyzes_a_new_commit(self):
        self.assertIs(analysis_due("schedule", NEWER, lambda: ANALYZED), True)

    def test_a_scheduled_run_analyzes_when_no_run_has_succeeded(self):
        self.assertIs(analysis_due("schedule", ANALYZED, lambda: None), True)

    def test_a_manual_run_analyzes_without_reading_earlier_runs(self):
        def read_last_analyzed():
            self.fail("a manual run read earlier runs")

        due = analysis_due("workflow_dispatch", ANALYZED, read_last_analyzed)
        self.assertIs(due, True)


class MainTests(unittest.TestCase):
    def run_main(self, runs):
        """Run main() for a schedule at ANALYZED; return its output and gh command."""
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "output"
            environment = {
                "GITHUB_EVENT_NAME": "schedule",
                "GITHUB_SHA": ANALYZED,
                "GITHUB_REPOSITORY": "myname/project",
                "GITHUB_OUTPUT": str(output),
            }
            reply = subprocess.CompletedProcess(
                [], 0, stdout=json.dumps({"workflow_runs": runs})
            )
            with patch.dict(os.environ, environment), patch(
                "subprocess.run", return_value=reply
            ) as run:
                main()
            return output.read_text(), run.call_args.args[0]

    def test_asks_for_the_last_successful_run_of_this_workflow_on_main(self):
        _, command = self.run_main([])
        self.assertEqual(
            command,
            [
                "gh",
                "api",
                "repos/myname/project/actions/workflows/codeql.yml/runs"
                "?branch=main&status=success&per_page=1",
            ],
        )

    def test_reports_not_due_when_that_run_analyzed_this_commit(self):
        output, _ = self.run_main([{"head_sha": ANALYZED}])
        self.assertEqual(output, "due=false\n")

    def test_reports_due_when_there_is_no_such_run(self):
        output, _ = self.run_main([])
        self.assertEqual(output, "due=true\n")

    def test_fails_when_the_runs_cannot_be_read(self):
        failure = subprocess.CalledProcessError(1, "gh")
        environment = {
            "GITHUB_EVENT_NAME": "schedule",
            "GITHUB_SHA": ANALYZED,
            "GITHUB_REPOSITORY": "myname/project",
            "GITHUB_OUTPUT": os.devnull,
        }
        with patch.dict(os.environ, environment), patch(
            "subprocess.run", side_effect=failure
        ), self.assertRaises(subprocess.CalledProcessError):
            main()


if __name__ == "__main__":
    unittest.main()
