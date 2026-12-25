#!/usr/bin/env bash
# dev.sh — pull the latest code and launch the desktop shell in TSX + nshm mode.
#
#   ./dev.sh               pull + hooks + nsh build + optimized SkillStar (release-fast)
#   ./dev.sh --no-pull     skip the pull, just build and launch TSX + nshm mode
#   ./dev.sh --debug       use Cargo's unoptimized dev profile for debugging
#   ./dev.sh --hot         launch the NSH development host with TSX hot reload (nsh run gui/nsh)
#
# Package ss-bin builds the product binary skillstar, embedding the compiled TSX
# bundle (gui/nsh/gen/bundle.js) and linking the skillstar-native nshm crate.
set -euo pipefail

die() { printf 'dev.sh: %s\n' "$1" >&2; exit 1; }

command -v git >/dev/null 2>&1 || die "git not found on PATH"
command -v cargo >/dev/null 2>&1 || die "cargo not found on PATH (https://rustup.rs)"

# Ensure user-local nsh installs are discoverable.
for dir in "$HOME/.local/bin" "$HOME/.nsh/bin"; do
  if [ -d "$dir" ] && [[ ":$PATH:" != *":$dir:"* ]]; then
    export PATH="$dir:$PATH"
  fi
done
command -v nsh >/dev/null 2>&1 || die "nsh not found on PATH (https://nsh.dev)"

ROOT="$(git rev-parse --show-toplevel 2>/dev/null)" \
  || die "not inside a git work tree — run this from the SkillStar clone"
cd "$ROOT"

PULL=1
HOT=0
PROFILE=release-fast
for arg in "$@"; do
  case "$arg" in
    --no-pull)    PULL=0 ;;
    --hot)        HOT=1 ;;
    --debug)      PROFILE=dev ;;
    -h|--help)    sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *)            die "unknown argument: $arg (try --help)" ;;
  esac
done

if [ "$PULL" -eq 1 ]; then
  branch="$(git branch --show-current)"
  printf '==> git pull --ff-only (%s)\n' "${branch:-detached HEAD}"
  # A diverged branch stops here instead of silently creating a merge commit;
  # rebase or merge is the developer's explicit choice, not this script's.
  git pull --ff-only
fi

# Hooks are per-clone and do not survive a checkout of a branch that has never
# carried them. Reinstall whenever the managed marker is missing so a pull
# always ends up guarded.
HOOKS_DIR="$(git rev-parse --git-path hooks)"
if ! grep -qF "# skillstar-managed-hook v1" "$HOOKS_DIR/pre-commit" 2>/dev/null; then
  printf '==> git hooks missing, installing\n'
  bash scripts/internal/install_hooks.sh
fi

if [ "$HOT" -eq 1 ]; then
  printf '==> nsh run gui/nsh (TSX + nshm hot reload)\n'
  exec nsh run gui/nsh
fi

printf '==> nsh build -o gui/nsh/gen gui/nsh\n'
nsh build -o gui/nsh/gen gui/nsh

printf '==> cargo run -p ss-bin --bin skillstar --locked --profile %s (TSX + nshm)\n' "$PROFILE"
exec cargo run -p ss-bin --bin skillstar --locked --profile "$PROFILE"
