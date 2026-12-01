#!/usr/bin/env bash
# A failed compiler may print zero warnings. Preserve its diagnostic and exit status.
set -euo pipefail
cd "$(dirname "$0")/../.."
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
cat > "$scratch/cargo" <<'STUB'
#!/bin/sh
echo "simulated clippy compile error" >&2
exit 42
STUB
chmod +x "$scratch/cargo"
status=0
PATH="$scratch:$PATH" bash scripts/internal/check_clippy_ratchet.sh > "$scratch/output" 2>&1 || status=$?
if [ "$status" -ne 42 ] || ! grep -q 'simulated clippy compile error' "$scratch/output"; then
  cat "$scratch/output"
  exit 1
fi
