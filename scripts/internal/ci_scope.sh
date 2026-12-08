#!/usr/bin/env bash
#
# The CI fast path: says which gates a push needs.
#
# ci.yml and windows-ci.yml skip the gates that compile, test and lint the
# product when a push cannot have changed what they say. That is so only when
# all three hold:
#
#   1. It is a push to main. A pull request and a manual run run in full.
#   2. The newest commit with a successful run of the calling workflow is an
#      ancestor of the pushed commit, so the product underneath has been
#      through these gates. A push cancels the run still in progress on main
#      (`cancel-in-progress`): without this condition a docs push on top of an
#      unchecked product push would go green and hand require-green-ci
#      (release.yml) a success nobody earned.
#   3. Nothing changed since that commit but files no gate reads: docs, the
#      release workflow, and the packaging scripts.
#
# The gates that do read the changed files still run. The structural guards
# run on every push (the dependency-graph one reads docs/boundaries.md), and
# the test that pins the release asset names to the packaging scripts runs
# whenever those scripts changed (`packaging`).
#
# Usage: scripts/internal/ci_scope.sh <workflow file>
# Environment: GH_TOKEN and GH_REPO for the API; CI_SCOPE_EVENT, CI_SCOPE_REF
# and CI_SCOPE_HEAD as the workflow passes them; CI_SCOPE_GREEN to name the
# checked commit instead of asking the API (the tests do).
# Prints `product=<true|false>` and `packaging=<true|false>`. Whatever cannot
# be decided is a full run: the script exits 0 with product=true.

set -euo pipefail

# Every gate: the gates below compile, test and lint everything.
full() {
  printf 'product=true\npackaging=true\n'
  exit 0
}

# The files a push changed, one per line on stdin.
classify() {
  local product=false packaging=false path
  while IFS= read -r path; do
    case "$path" in
      # Read by asset_templates_match_the_packaging_scripts (ss-core).
      scripts/release/*) packaging=true ;;
      # Read by no gate that compiles, tests or lints.
      docs/*|*.md) ;;
      # Runs on a tag or by hand; the dry run is its test.
      .github/workflows/release.yml) ;;
      *) product=true ;;
    esac
  done
  if [ "$product" = true ]; then
    packaging=true
  fi
  printf 'product=%s\npackaging=%s\n' "$product" "$packaging"
}

[ "$#" -eq 1 ] || full
[ "${CI_SCOPE_EVENT:-}" = "push" ] || full
[ "${CI_SCOPE_REF:-}" = "refs/heads/main" ] || full

head="${CI_SCOPE_HEAD:-$(git rev-parse HEAD 2>/dev/null || true)}"
[ -n "$head" ] || full

green="${CI_SCOPE_GREEN:-}"
if [ -z "$green" ]; then
  green="$(gh api "repos/${GH_REPO:-}/actions/workflows/${1}/runs?branch=main&event=push&per_page=20" \
    --jq '[.workflow_runs[] | select(.conclusion == "success")] | sort_by(.created_at) | last | .head_sha // empty' \
    2>/dev/null)" || green=""
fi
[ -n "$green" ] || full

git merge-base --is-ancestor "$green" "$head" 2>/dev/null || full
# --no-renames: a renamed file counts as its old path and its new one, so a
# source file moved under docs/ is a product change.
changed="$(git diff --name-only --no-renames "$green" "$head" 2>/dev/null)" || full

printf '%s\n' "$changed" | classify
