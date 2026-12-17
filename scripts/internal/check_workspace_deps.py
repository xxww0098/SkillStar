"""Verify the Cargo workspace's dependency directions and lockfile ownership."""

import json
from pathlib import Path
import sys


# Every workspace edge is opt-in, including dev/build/target dependencies.
# Unknown packages must first establish ownership here and in boundaries.md.
ALLOWED = {
    "ss-core": set(),
    "ss-git": {"ss-core"},
    "ss-accounts": {"ss-core"},
    "ss-marketplace": {"ss-core"},
    "ss-skills": {"ss-core", "ss-git"},
    "ss-channels": {"ss-core", "ss-git", "ss-skills"},
    "ss-mcp": {"ss-core", "ss-skills"},
    "ss-mcp-hub": {"ss-core"},
    # ss-app -> ss-accounts is only the check-in wake calling the account facade
    # (the way skill_wake calls ss-skills); nothing else in ss-app reads accounts.
    "ss-app": {"ss-core", "ss-git", "ss-skills", "ss-channels", "ss-mcp", "ss-mcp-hub", "ss-marketplace", "ss-accounts"},
    # The GPUI Kit GUI (D-137): directly calls ss-* domain facades.
    "ss-gui-kit": {"ss-accounts", "ss-app", "ss-core", "ss-marketplace", "ss-mcp-hub", "ss-skills"},
    "ss-bin": {"ss-git", "ss-mcp", "ss-app", "ss-gui-kit"},
}

DEV_EDGES = {("ss-mcp", "ss-git")}


def boundary_errors(packages):
    errors = []
    for name in sorted(ALLOWED.keys() - packages.keys()):
        errors.append(f"removed workspace package: {name}; update its domain boundary")
    for name, package in packages.items():
        if name not in ALLOWED:
            errors.append(f"unclassified workspace package: {name}; declare its domain boundary")
            continue
        for dep in package["dependencies"]:
            target = dep["name"]
            kind = dep.get("kind") or "normal"
            if target not in packages or target in ALLOWED[name]:
                continue
            if kind == "dev" and (name, target) in DEV_EDGES:
                continue
            errors.append(f"forbidden edge: {name} -> {target} ({kind})")

    app = packages.get("ss-app", {})
    binaries = [t["name"] for t in app.get("targets", []) if "bin" in t["kind"]]
    if binaries:
        errors.append(f"ss-app still has bin targets: {binaries}")
    return errors


def lockfile_errors(root, member_dirs):
    errors = [] if (root / "Cargo.lock").is_file() else ["missing root Cargo.lock"]
    crates = root / "crates"
    trees = {crates}
    trees.update(p for p in member_dirs if p != root and crates not in p.parents)
    for tree in sorted(trees):
        for lock in sorted(tree.rglob("Cargo.lock")):
            if lock.is_file():
                errors.append(f"nested Cargo.lock: {lock.relative_to(root)}")
    return errors


if __name__ == "__main__":
    metadata = json.load(sys.stdin)
    members = set(metadata["workspace_members"])
    packages = {p["name"]: p for p in metadata["packages"] if p["id"] in members}
    root = Path(metadata["workspace_root"])
    directories = (Path(p["manifest_path"]).parent for p in packages.values())
    errors = lockfile_errors(root, directories) + boundary_errors(packages)
    if errors:
        print("workspace dep guard FAILED:", *errors, sep="\n - ")
        sys.exit(1)
    print("workspace dep guard OK")
