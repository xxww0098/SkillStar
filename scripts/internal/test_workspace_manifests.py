"""Check workspace inheritance with the TOML parser installed by CI (Python 3.11+)."""
from pathlib import Path
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]


def manifest(directory):
    with (directory / "Cargo.toml").open("rb") as file:
        return tomllib.load(file)


class WorkspaceManifests(unittest.TestCase):
    def test_members_inherit_shared_policy_and_versions(self):
        workspace = manifest(ROOT)["workspace"]
        shared = workspace["dependencies"]
        shared_packages = {
            dep.get("package", name) if isinstance(dep, dict) else name
            for name, dep in shared.items()
        }
        for member in workspace["members"]:
            data = manifest(ROOT / member)
            with self.subTest(member=member):
                self.assertIs(data.get("lints", {}).get("workspace"), True)
                for field in ("edition", "rust-version", "license-file"):
                    self.assertEqual(data["package"].get(field), {"workspace": True}, field)
            for platform, table in [("all", data), *data.get("target", {}).items()]:
                for scope in ("dependencies", "dev-dependencies", "build-dependencies"):
                    for name, dep in table.get(scope, {}).items():
                        spec = dep if isinstance(dep, dict) else {}
                        if spec.get("package", name) in shared_packages:
                            with self.subTest(member=member, platform=platform, scope=scope, dep=name):
                                self.assertIs(spec.get("workspace"), True)


if __name__ == "__main__":
    unittest.main()
