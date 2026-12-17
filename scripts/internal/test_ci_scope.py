"""The CI fast path's classifier: scripts/internal/ci_scope.sh.

Each case builds two commits in a throwaway repository, the one the gates
passed on and the pushed one, and classifies between them with the API step
replaced by CI_SCOPE_GREEN. The conditions before the classification (the
event and the ref) reach the script the same way the workflow passes them.
"""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

SCRIPT = Path(__file__).with_name("ci_scope.sh")

# Git variables that pin a command to the *calling* repository; the same list
# as HOST_GIT_ENV_VARS in crates/ss-core/src/infra/path_env.rs. A hook passes
# them on, and in a linked worktree GIT_DIR and GIT_INDEX_FILE are absolute
# paths into the real repository: inherited by the fixture's git, they turn its
# `init`, `config`, `add` and `commit` against that repository.
HOST_GIT_ENV_VARS = (
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
)


def fixture_env():
    """The environment, without what would pin the fixture's commands elsewhere."""
    return {key: value for key, value in os.environ.items() if key not in HOST_GIT_ENV_VARS}


def git(root, *args):
    """git in the fixture, checked; returns the completed process."""
    return subprocess.run(["git", *args], cwd=root, check=True, capture_output=True,
                          encoding="utf-8", env=fixture_env())


class CiScope(unittest.TestCase):
    def setUp(self):
        self.stack = tempfile.TemporaryDirectory()
        self.addCleanup(self.stack.cleanup)
        folder = Path(self.stack.name)
        self.root = folder / "repo"
        self.root.mkdir()
        git(self.root, "init", "-q")
        git(self.root, "config", "user.email", "ci-scope@example.invalid")
        git(self.root, "config", "user.name", "CI scope")
        git(self.root, "config", "commit.gpgsign", "false")
        # An empty gh configuration: without CI_SCOPE_GREEN the API step has
        # no credentials and the answer is a full run.
        self.empty_gh = folder / "gh"
        self.empty_gh.mkdir()
        self.checked = self.commit("docs/kept.md")

    def commit(self, *paths):
        """One commit adding each path; returns its hash."""
        for path in paths:
            file = self.root / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(path + "\n", encoding="utf-8")
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", " ".join(paths))
        return git(self.root, "rev-parse", "HEAD").stdout.strip()

    def scope(self, head, base=None, event="push", ref="refs/heads/main"):
        env = {key: value for key, value in fixture_env().items()
               if not key.startswith("CI_SCOPE_")}
        env.update(
            CI_SCOPE_EVENT=event,
            CI_SCOPE_REF=ref,
            CI_SCOPE_HEAD=head,
            GH_CONFIG_DIR=str(self.empty_gh),
        )
        if base is not None:
            env["CI_SCOPE_GREEN"] = base
        out = subprocess.run([str(SCRIPT), "ci.yml"], cwd=self.root, env=env, check=True,
                             capture_output=True, encoding="utf-8")
        return dict(line.split("=") for line in out.stdout.splitlines())

    def test_docs_and_the_release_workflow_leave_the_product_gates_off(self):
        head = self.commit("docs/errors.md", "docs/diagram.png", "README.md", "AGENTS.md",
                           ".github/workflows/release.yml")
        self.assertEqual(self.scope(head, self.checked),
                         {"product": "false", "packaging": "false"})

    def test_packaging_scripts_keep_the_test_that_reads_them(self):
        head = self.commit("scripts/release/linux-packages.sh", "docs/errors.md")
        self.assertEqual(self.scope(head, self.checked),
                         {"product": "false", "packaging": "true"})

    def test_anything_else_runs_in_full(self):
        for path in ("crates/ss-core/src/lib.rs", "gui/kit/src/shell.rs", "gui/theme.json", "Cargo.lock",
                     ".github/workflows/ci.yml", ".github/actions/setup-toolchain/action.yml",
                     "scripts/internal/ci_scope.sh", "assets/diagram.png"):
            with self.subTest(path=path):
                head = self.commit(path)
                self.assertEqual(self.scope(head, self.checked),
                                 {"product": "true", "packaging": "true"})
                git(self.root, "reset", "-q", "--hard", self.checked)

    def test_a_renamed_file_counts_as_both_of_its_paths(self):
        (self.root / "crates").mkdir()
        (self.root / "crates" / "moved.rs").write_text("pub fn f() {}\n", encoding="utf-8")
        head = self.commit("crates/moved.rs")
        git(self.root, "mv", "crates/moved.rs", "docs/moved.md")
        git(self.root, "commit", "-q", "-m", "move it under docs")
        # Old and new path differ in kind: the old one is a product file.
        self.assertEqual(self.scope("HEAD", head), {"product": "true", "packaging": "true"})

    def test_a_pull_request_and_a_manual_run_have_no_fast_path(self):
        head = self.commit("docs/a.md")
        for event in ("pull_request", "workflow_dispatch"):
            with self.subTest(event=event):
                self.assertEqual(self.scope(head, self.checked, event=event),
                                 {"product": "true", "packaging": "true"})

    def test_a_push_to_another_branch_has_no_fast_path(self):
        head = self.commit("docs/a.md")
        self.assertEqual(self.scope(head, self.checked, ref="refs/heads/topic"),
                         {"product": "true", "packaging": "true"})

    def test_an_unchecked_ancestor_runs_in_full(self):
        # The push under test sits on a commit the gates never passed on.
        git(self.root, "checkout", "-q", "-b", "topic", self.checked)
        unchecked = self.commit("crates/new/src/lib.rs")
        head = self.commit("docs/a.md")
        self.assertEqual(self.scope(head, self.checked),
                         {"product": "true", "packaging": "true"})
        # A checked commit that is not an ancestor says nothing either.
        self.assertEqual(self.scope(head, "0000000000000000000000000000000000000001"),
                         {"product": "true", "packaging": "true"})
        self.assertEqual(self.scope(head, unchecked),
                         {"product": "false", "packaging": "false"})

    def test_without_a_checked_commit_the_api_decides_and_a_failure_is_a_full_run(self):
        head = self.commit("docs/a.md")
        self.assertEqual(self.scope(head),
                         {"product": "true", "packaging": "true"})

    def test_the_fixture_ignores_the_repository_of_the_caller(self):
        # A hook in a linked worktree exports GIT_DIR and GIT_INDEX_FILE as
        # absolute paths into the repository it runs for. Inherited, the
        # fixture's git acts on that repository instead (2026-12-10: a commit
        # from a linked worktree marked the main repository bare, replaced its
        # user and left a `topic` branch behind).
        host = Path(self.stack.name) / "host"
        host.mkdir()
        git(host, "init", "-q")
        caller = {"GIT_DIR": str(host / ".git"), "GIT_INDEX_FILE": str(host / ".git" / "index")}
        with mock.patch.dict(os.environ, caller):
            head = self.commit("docs/a.md")
            self.assertEqual(self.scope(head, self.checked),
                             {"product": "false", "packaging": "false"})
        landed = subprocess.run(["git", "rev-parse", "--verify", "HEAD"], cwd=host,
                                capture_output=True, env=fixture_env())
        self.assertNotEqual(landed.returncode, 0,
                            "the fixture's commit landed in the caller's repository")


if __name__ == "__main__":
    unittest.main()
