"""Check explicit Rust page references in the GPUI Kit source tree."""
from pathlib import Path
import re
import sys

from rust_tokens import tokenize


PAGES = Path("gui/kit/src/pages")
# Only paths in page code matter. The shell may coordinate multiple pages.
TOKEN = re.compile(r"(?:(?:r#)?[a-zA-Z_]\w*)|::|\S")


def paths(tokens, depth):
    """Expand use trees and account for inline modules, including cfg(test)."""
    modules = []
    prefixes = []
    aliases = set()
    path = []
    for i, word in enumerate(tokens):
        if word == "{":
            grouped = i > 0 and tokens[i - 1] in ("::", "use")
            inline = i >= 2 and tokens[i - 2] == "mod"
            modules.append((grouped, inline))
            depth += int(inline)
            if grouped:
                prefixes.append(path)
            path = []
        elif word == "}":
            if modules:
                grouped, inline = modules.pop()
                depth -= int(inline)
                if grouped:
                    prefixes.pop()
            path = []
        elif word == "::":
            continue
        elif word == "*" or word.isidentifier():
            if word in ("use", "as") or (i and tokens[i - 1] == "as"):
                path = []
                continue
            path.append(word)
            if i + 1 == len(tokens) or tokens[i + 1] != "::":
                if prefixes or len(path) > 1:
                    full = [x for prefix in prefixes for x in prefix] + path
                    if full[0] in aliases:
                        full[0] = "pages"
                    if full in (["crate", "pages"], ["crate", "pages", "self"]):
                        if tokens[i + 1:i + 2] == ["as"] and i + 2 < len(tokens):
                            aliases.add(tokens[i + 2])
                    yield full, depth
                path = []
        else:
            path = []


def page_target(parts, depth):
    if parts[0] == "crate":
        parts = parts[1:]
    elif parts[0] == "super":
        up = 0
        while up < len(parts) and parts[up] == "super":
            up += 1
        parts = parts[up:]
        if up == depth:
            parts = ["pages", *parts]
        elif up != depth + 1:
            return None
    if len(parts) >= 2 and parts[0] == "pages":
        return parts[1]
    return None


def check_imports(root):
    base = root / PAGES
    pages = {d.name for d in base.glob("*") if d.is_dir()}
    errors = set()
    edges = 0
    for source in sorted(base.glob("*/**/*.rs")):
        rel = source.relative_to(base)
        owner = rel.parts[0]
        depth = len(rel.parts) - int(source.name == "mod.rs")
        text, _ = tokenize(source.read_text(encoding="utf-8"))
        tokens = [s.removeprefix("r#") for s in TOKEN.findall(text)]
        for parts, level in paths(tokens, depth):
            target = page_target(parts, level)
            if target in pages or target == "*":
                edges += 1
                if target != owner:
                    errors.add(f"{source.relative_to(root).as_posix()} -> pages::{target}")
    if not edges:
        errors.add(f"No explicit Rust page references found under {PAGES.as_posix()}.")
    return edges, sorted(errors)


if __name__ == "__main__":
    count, errors = check_imports(Path(__file__).resolve().parents[2])
    if errors:
        print("GUI page import guard failed:", *errors, sep="\n  ", file=sys.stderr)
        sys.exit(1)
    print(f"GPUI Kit: {count} explicit page references respect page ownership.")
