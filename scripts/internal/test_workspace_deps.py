"""Regression tests for the workspace boundary policy."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from check_workspace_deps import ALLOWED, boundary_errors, lockfile_errors


def metadata():
    return {name: {"dependencies": [], "targets": []} for name in ALLOWED}


def edge(meta, source, dependency, **fields):
    meta[source]["dependencies"].append({"name": dependency, **fields})


class WorkspaceBoundaries(unittest.TestCase):
    def test_current_domain_directions(self):
        meta = metadata()
        for source, target in [
            ("ss-skills", "ss-git"),
            ("ss-accounts", "ss-core"),
            ("ss-channels", "ss-skills"),
            ("ss-mcp", "ss-skills"),
            ("ss-mcp-hub", "ss-core"),
            ("ss-app", "ss-skills"),
            ("ss-app", "ss-channels"),
            ("ss-app", "ss-mcp"),
            ("ss-app", "ss-mcp-hub"),
            ("ss-app", "ss-marketplace"),
            ("ss-app", "ss-accounts"),
            ("ss-bin", "ss-mcp"),
            ("ss-bin", "ss-gui-nsh"),
            ("ss-gui-nsh", "ss-gui-nshm"),
            ("ss-gui-nsh", "ss-app"),
            ("ss-gui-nsh", "ss-core"),
            ("ss-gui-nshm", "ss-accounts"),
            ("ss-gui-nshm", "ss-app"),
            ("ss-gui-nshm", "ss-skills"),
        ]:
            edge(meta, source, target)
        edge(meta, "ss-mcp", "ss-git", kind="dev")
        self.assertEqual(boundary_errors(meta), [])

    def test_rejects_domain_inversions_even_for_dev_build_and_renamed_deps(self):
        for source, target in [
            ("ss-core", "ss-accounts"), ("ss-skills", "ss-marketplace"),
            ("ss-skills", "ss-channels"), ("ss-mcp", "ss-app"),
            ("ss-mcp-hub", "ss-mcp"), ("ss-mcp-hub", "ss-skills"),
            ("ss-accounts", "ss-app"),
            ("ss-gui-nsh", "ss-accounts"), ("ss-gui-nsh", "ss-skills"),
        ]:
            for kind in [None, "dev", "build"]:
                with self.subTest(source=source, target=target, kind=kind):
                    meta = metadata()
                    edge(meta, source, target, kind=kind, rename="alias", target="cfg(windows)")
                    self.assertIn(f"forbidden edge: {source} -> {target} ({kind or 'normal'})", boundary_errors(meta))

    def test_new_or_removed_crate_requires_an_explicit_boundary(self):
        for name in ["ss-oauth", "skillstar-channels", "skill-spec", "new-domain"]:
            meta = metadata()
            meta[name] = {"dependencies": []}
            self.assertTrue(any(name in error for error in boundary_errors(meta)))
        meta = metadata()
        del meta["ss-app"]
        self.assertTrue(any("removed workspace package: ss-app" in e for e in boundary_errors(meta)))

    def test_app_cannot_gain_a_second_binary(self):
        meta = metadata()
        meta["ss-app"]["targets"] = [
            dict(name="alternate-entry", kind=["bin"]),
        ]
        self.assertIn("ss-app still has bin targets: ['alternate-entry']", boundary_errors(meta))

    def test_mcp_git_is_a_test_only_edge(self):
        for kind in (None, "build"):
            meta = metadata()
            edge(meta, "ss-mcp", "ss-git", kind=kind)
            self.assertTrue(boundary_errors(meta))

    def test_lockfile_checks_gui_and_crates_but_skips_nonmember_trees(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            gui = root / "gui/nsh"
            members = [root, gui, root / "crates/ss-core"]
            self.assertEqual(lockfile_errors(root, members), ["missing root Cargo.lock"])
            (root / "Cargo.lock").touch()
            for path in (gui, gui / "nested", root / "crates/old/nested", root / "target/generated"):
                path.mkdir(parents=True)
                (path / "Cargo.lock").touch()
            self.assertEqual(set(lockfile_errors(root, members)), {
                f"nested Cargo.lock: {path / 'Cargo.lock'}"
                for path in map(Path, ["gui/nsh", "gui/nsh/nested", "crates/old/nested"])
            })

    def test_lockfile_check_skips_the_nsh_cli_generated_workspace(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "Cargo.lock").touch()
            gui = root / "gui/nsh"
            generated = gui / ".nsh/rust-describe"
            generated.mkdir(parents=True)
            (generated / "Cargo.lock").touch()
            (gui / "nested").mkdir()
            (gui / "nested/Cargo.lock").touch()
            self.assertEqual(lockfile_errors(root, [root, gui]), [
                "nested Cargo.lock: gui/nsh/nested/Cargo.lock"
            ])


if __name__ == "__main__":
    unittest.main()
