from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from pins import pins


class ToolchainPins(unittest.TestCase):
    def read(self, channel="1.23.4", components='"clippy", "rustfmt"'):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "rust-toolchain.toml").write_text(
                f'[toolchain]\nchannel = "{channel}"\ncomponents = [\n{components},\n]\n'
            )
            return pins(root)

    def test_exact_pins_and_multiline_components(self):
        self.assertEqual(self.read(), {"channel": "1.23.4", "components": "clippy,rustfmt"})

    def test_rejects_inexact_or_inconsistent_tools(self):
        for edits in [
            {"channel": "1.23"}, {"channel": "1b.23.4"}, {"components": '"clippy"'},
        ]:
            with self.subTest(edits=edits), self.assertRaises(ValueError):
                self.read(**edits)


if __name__ == "__main__":
    unittest.main()
