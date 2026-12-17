"""Shared Rust source masking for the module and GUI page checks."""
from __future__ import annotations

import re

# --- tokenizer -------------------------------------------------------------
# Replace comments with whitespace and string bodies with an opaque index
# token, so that neither can masquerade as a `mod` declaration while
# `#[path = "..."]` values stay recoverable.

CHAR_LIT = re.compile(r"'(?:\\.|[^'\\])'")


def tokenize(src: str) -> tuple[str, list[str]]:
    out: list[str] = []
    strings: list[str] = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif c == "/" and src.startswith("/*", i):
            depth, i = 1, i + 2
            while i < n and depth:
                if src.startswith("/*", i):
                    depth += 1
                    i += 2
                elif src.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif c in "rb" and (m := re.match(r'[rb]{1,2}(#*)"', src[i:])):
            # raw string: r"…", r#"…"#, br#"…"#
            hashes = m.group(1)
            start = i + m.end()
            close = f'"{hashes}'
            j = src.find(close, start)
            end = n if j < 0 else j + len(close)
            strings.append(src[start : (j if j >= 0 else n)])
            out.append(f'"\x00{len(strings) - 1}\x00"')
            i = end
        elif c == '"':
            i += 1
            buf: list[str] = []
            while i < n:
                if src[i] == "\\":
                    buf.append(src[i : i + 2])
                    i += 2
                    continue
                if src[i] == '"':
                    break
                buf.append(src[i])
                i += 1
            i += 1
            strings.append("".join(buf))
            out.append(f'"\x00{len(strings) - 1}\x00"')
        elif c == "'" and (m := CHAR_LIT.match(src, i)):
            # char literal (not a lifetime) — swallow it whole so that '"'
            # cannot open a phantom string.
            out.append("' '")
            i = m.end()
        else:
            out.append(c)
            i += 1
    return "".join(out), strings
