"""Check explicit Rust and TSX page references in the GUI source trees."""
import os
from pathlib import Path
import re
import sys

from rust_tokens import tokenize


PAGES = Path("gui/nsh/ext/skillstar-native/src/pages")
TSX_PAGES = Path("gui/nsh/src/pages")
# Every GUI tree whose pages must not import each other (AGENTS.md).
TREES = {"nshm-rust": PAGES}
TSX_TREES = {"nsh-tsx": TSX_PAGES}
# Only paths in page code matter. The shell may coordinate multiple pages.
TOKEN = re.compile(r"(?:(?:r#)?[a-zA-Z_]\w*)|::|\S")
TSX_SPEC = re.compile(r"""(?:from\s*["'](\.[^"']+)["']|import\s*\(\s*["'](\.[^"']+)["']\s*\))""")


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


def check_imports(root, pages=PAGES):
    base = root / pages
    names = {d.name for d in base.glob("*") if d.is_dir()}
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
            if target in names or target == "*":
                edges += 1
                if target != owner:
                    errors.add(f"{source.relative_to(root).as_posix()} -> pages::{target}")
    if not edges:
        errors.add(f"No explicit Rust page references found under {pages.as_posix()}.")
    return edges, sorted(errors)


def strip_ts_comments(source):
    """Remove JS/TS line and block comments while keeping string literals intact."""
    out = []
    i = 0
    n = len(source)
    quote = None
    while i < n:
        ch = source[i]
        nxt = source[i + 1] if i + 1 < n else ""
        if quote:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(nxt)
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
        elif ch in ("'", '"', "`"):
            quote = ch
            out.append(ch)
            i += 1
        elif ch == "/" and nxt == "/":
            i += 2
            while i < n and source[i] != "\n":
                i += 1
        elif ch == "/" and nxt == "*":
            i += 2
            while i + 1 < n and not (source[i] == "*" and source[i + 1] == "/"):
                i += 1
            i += 2
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def check_tsx_imports(root, pages=TSX_PAGES):
    resolved_root = Path(root).resolve()
    base = resolved_root / pages
    names = {d.name for d in base.glob("*") if d.is_dir()}
    errors = set()
    edges = 0
    for ext in ("*.ts", "*.tsx"):
        for source in sorted(base.glob(f"*/**/{ext}")):
            rel = source.relative_to(base)
            owner = rel.parts[0]
            text = strip_ts_comments(source.read_text(encoding="utf-8"))
            for match in TSX_SPEC.finditer(text):
                spec = match.group(1) or match.group(2)
                resolved = Path(os.path.normpath(source.parent / spec))
                try:
                    target_rel = resolved.relative_to(base)
                except ValueError:
                    continue
                if not target_rel.parts:
                    continue
                target = target_rel.parts[0]
                if target in names:
                    edges += 1
                    if target != owner:
                        errors.add(f"{source.relative_to(resolved_root).as_posix()} -> pages/{target}")
    if not edges:
        errors.add(f"No explicit TSX page references found under {pages.as_posix()}.")
    return edges, sorted(errors)


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[2]
    failed = False
    for tree, pages in TREES.items():
        count, errors = check_imports(root, pages)
        if errors:
            failed = True
            print(f"{tree} GUI page import guard failed:", *errors, sep="\n  ", file=sys.stderr)
        else:
            print(f"{tree}: {count} explicit page references respect page ownership.")
    for tree, pages in TSX_TREES.items():
        count, errors = check_tsx_imports(root, pages)
        if errors:
            failed = True
            print(f"{tree} GUI page import guard failed:", *errors, sep="\n  ", file=sys.stderr)
        else:
            print(f"{tree}: {count} explicit page references respect page ownership.")
    sys.exit(1 if failed else 0)
