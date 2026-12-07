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
            ("ss-gui-bridge", "ss-accounts"),
            ("ss-gui-bridge", "ss-mcp-hub"),
            ("ss-gui-host", "ss-gui-bridge"),
            ("ss-bin", "ss-mcp"),
            ("ss-bin", "ss-gui-host"),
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
            ("ss-gui-bridge", "ss-gui-host"),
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

    def test_lockfile_checks_members_and_excludes_the_nsh_build_project(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            host, bridge = root / "gui/host", root / "gui/native"
            members = [root, host, bridge, root / "crates/ss-core"]
            self.assertEqual(lockfile_errors(root, members), ["missing root Cargo.lock"])
            (root / "Cargo.lock").touch()
            for path in (host, bridge, root / "crates/old/nested", root / "gui/.nsh/rust"):
                path.mkdir(parents=True)
                (path / "Cargo.lock").touch()
            self.assertEqual(set(lockfile_errors(root, members)), {
                f"nested Cargo.lock: {path / 'Cargo.lock'}"
                for path in map(Path, ["gui/host", "gui/native", "crates/old/nested"])
            })


if __name__ == "__main__":
    unittest.main()
