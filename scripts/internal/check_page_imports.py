"""Run the GUI type check and enforce page ownership on its resolved imports."""
from pathlib import Path
import re
import subprocess
import sys


PAGES = Path("gui/src/pages")
IMPORTED = re.compile(r"""^\s+Imported via .+? from file '(.+?)'(?:$|\s)""")


def owner(path, root):
    path = Path(path.replace("\\", "/"))
    try:
        relative = path.relative_to(root / PAGES if path.is_absolute() else PAGES)
    except ValueError:
        return None
    return relative.parts[0] if len(relative.parts) > 1 else None


def check_imports(lines, root):
    target = target_owner = None
    edges = 0
    errors = set()
    for line in lines:
        if line and not line[0].isspace():
            target = line.strip()
            target_owner = owner(target, root)
        elif target_owner and (match := IMPORTED.match(line)):
            source = match[1]
            source_owner = owner(source, root)
            if source_owner:
                edges += 1
                if source_owner != target_owner:
                    errors.add(f"{source} -> {target}")
    if edges == 0:
        errors.add("No resolved imports between GUI page files were found in the TypeScript output.")
    return edges, sorted(errors)


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[2]
    result = subprocess.run(
        ["nsh", "check", "gui", "--", "--explainFiles", "--locale", "en"],
        cwd=root, stdout=subprocess.PIPE, encoding="utf-8",
    )
    if result.returncode:
        print(result.stdout, file=sys.stderr)
        sys.exit(result.returncode)
    count, errors = check_imports(result.stdout.splitlines(), root)
    if errors:
        print("GUI page import guard failed:", *errors, sep="\n  ", file=sys.stderr)
        sys.exit(1)
    print(f"GUI type check passed; {count} resolved page imports respect page ownership.")
