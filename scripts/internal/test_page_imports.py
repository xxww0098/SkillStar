from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from check_page_imports import PAGES, check_imports


class PageImports(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.pages = self.root / PAGES
        for page in ("skills", "projects"):
            (self.pages / page).mkdir(parents=True)
        self.file = self.pages / "skills" / "detail.rs"

    def check(self, source):
        self.file.write_text(source, encoding="utf-8")
        return check_imports(self.root)

    def test_explicit_and_grouped_paths(self):
        (self.pages.parent / "shell.rs").write_text("use crate::pages::projects;", encoding="utf-8")
        count, errors = self.check("""
            use crate::{theme::Token, pages::{skills::Name, projects::{View as Foreign, State}}};
            fn show() { crate::pages::skills::render(); }
        """)
        self.assertEqual(count, 4)
        self.assertEqual(errors, ["gui/kit/src/pages/skills/detail.rs -> pages::projects"])

    def test_relative_paths_and_inline_modules(self):
        count, errors = self.check("""
            use super::view;
            mod tests {
                use super::super::projects::Local;
                use super::super::super::r#projects::Foreign;
            }
            use super::super::super::pages::skills::State;
        """)
        self.assertEqual(count, 2)
        self.assertEqual(len(errors), 1)

    def test_comments_strings_and_no_input(self):
        self.assertTrue(check_imports(self.root)[1])
        self.assertEqual(self.check('''
            /* nested /* use crate::pages::projects; */ */
            // use crate::pages::projects::Bad;
            const EXAMPLE: &str = r#"crate::pages::projects::Bad"#;
            use crate::pages::skills::View;
        '''), (1, []))

    def test_alias_of_page_namespace(self):
        count, errors = self.check("use crate::pages as p; p::projects::render();")
        self.assertEqual(count, 1)
        self.assertEqual(len(errors), 1)

    def test_glob_and_reexport(self):
        _, errors = self.check("pub use crate::pages::*; pub use crate::pages::projects as p;")
        self.assertEqual(len(errors), 2)


if __name__ == "__main__":
    unittest.main()
