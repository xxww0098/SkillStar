#!/usr/bin/env bash
# Guard used by CI and the installed Git hooks.
set -euo pipefail
cd "$(dirname "$0")/../.."
export PYTHONIOENCODING=utf-8
cargo metadata --no-deps --format-version 1 --locked | python3 scripts/internal/check_workspace_deps.py
python3 -B scripts/internal/test_workspace_deps.py
