"""Read the tool versions used by every CI and release runner."""
from pathlib import Path
import re
import tomllib


def pins(root):
    with (root / "rust-toolchain.toml").open("rb") as file:
        rust = tomllib.load(file)["toolchain"]
    with (root / "Cargo.toml").open("rb") as file:
        dependencies = tomllib.load(file)["workspace"]["dependencies"]

    def requirement(name):
        dependency = dependencies[name]
        return dependency["version"] if isinstance(dependency, dict) else dependency

    nsh = requirement("nsh-core")

    channel = rust["channel"]
    components = rust["components"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", channel):
        raise ValueError("rust-toolchain.toml must pin an exact x.y.z channel")
    if not isinstance(components, list) or not components or not all(
        isinstance(c, str) and re.fullmatch(r"[a-zA-Z0-9_-]+", c) for c in components
    ):
        raise ValueError("rust-toolchain.toml must specify the required components")
    if not {"clippy", "rustfmt"}.issubset(components):
        raise ValueError("rust-toolchain.toml must include clippy and rustfmt")
    if not re.fullmatch(r"=[0-9]+\.[0-9]+\.[0-9]+", nsh):
        raise ValueError("Cargo.toml must pin nsh-core to =x.y.z")
    for name in dependencies:
        if (
            name in {"nsh-base", "nsh-engine", "nsh-testing"}
            or name.startswith("nsh-platform-")
        ) and requirement(name) != nsh:
            raise ValueError(f"{name} must use the same exact version as nsh-core")
    return {"channel": channel, "components": ",".join(components), "nsh": "v" + nsh[1:]}


if __name__ == "__main__":
    for name, value in pins(Path.cwd()).items():
        print(f"{name}={value}")
