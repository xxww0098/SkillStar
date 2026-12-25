from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from pins import pins


class ToolchainPins(unittest.TestCase):
    def read(
        self,
        channel="1.23.4",
        components='"clippy", "rustfmt"',
        core='"=12.34.56"',
        base="=12.34.56",
        engine="=12.34.56",
        testing="=12.34.56",
        platform="=12.34.56",
    ):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "rust-toolchain.toml").write_text(
                f'[toolchain]\nchannel = "{channel}"\ncomponents = [\n{components},\n]\n'
            )
            (root / "Cargo.toml").write_text(
                "[workspace.dependencies]\n"
                f"nsh-core = {core}\n"
                f'nsh-base = {{ version = "{base}" }}\n'
                f'nsh-engine = {{ version = "{engine}" }}\n'
                f'nsh-testing = {{ version = "{testing}" }}\n'
                f'nsh-platform-macos = {{ version = "{platform}" }}\n'
            )
            return pins(root)

    def test_exact_pins_and_multiline_components(self):
        self.assertEqual(
            self.read(core='{ version = "=12.34.56" }'),
            {"channel": "1.23.4", "components": "clippy,rustfmt", "nsh": "v12.34.56"},
        )

    def test_rejects_inexact_or_inconsistent_tools(self):
        for edits in [
            {"channel": "1.23"},
            {"channel": "1b.23.4"},
            {"core": '"^12.34.56"'},
            {"components": '"clippy"'},
            {"base": "=12.34.55"},
            {"engine": "=12.34.55"},
            {"testing": "=12.34.55"},
            {"platform": "=12.34.55"},
        ]:
            with self.subTest(edits=edits), self.assertRaises(ValueError):
                self.read(**edits)


if __name__ == "__main__":
    unittest.main()
