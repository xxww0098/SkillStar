from pathlib import Path
import unittest

from check_page_imports import check_imports


class PageImports(unittest.TestCase):
    def test_checks_the_resolved_target_and_ignores_shell_consumers(self):
        lines = [
            "gui/src/pages/skills/detail.ts",
            """   Imported via "./detail" from file 'gui/src/pages/skills/index.ts'""",
            """   Imported via "@detail" from file 'gui/src/pages/projects/view.tsx'""",
            """   Imported via "../pages/skills/detail" from file 'gui/src/shell/index.tsx'""",
        ]
        self.assertEqual(check_imports(lines, Path.cwd()), (2, [
            "gui/src/pages/projects/view.tsx -> gui/src/pages/skills/detail.ts",
        ]))
        self.assertTrue(check_imports(["unrecognized compiler output"], Path.cwd())[1])


if __name__ == "__main__":
    unittest.main()
