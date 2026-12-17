"""Read the tool versions used by every CI and release runner."""
from pathlib import Path
import re
import tomllib


def pins(root):
    with (root / "rust-toolchain.toml").open("rb") as file:
        rust = tomllib.load(file)["toolchain"]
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
    return {"channel": channel, "components": ",".join(components)}


if __name__ == "__main__":
    for name, value in pins(Path.cwd()).items():
        print(f"{name}={value}")
