#!/usr/bin/env bash
#
# Attach the installers of a dry run to the release of the same commit.
#
# A dry run of .github/workflows/release.yml — a manual run with `publish`
# unchecked — builds the installers and attaches them to its run. A tag on
# that commit would build the very same files from the same commit with the
# same workflow file, so release.yml takes them from the dry run and skips its
# build legs. Without a usable dry run it says so, and the legs build.
#
# Usage: scripts/release/reuse-dry-run.sh <tag> <output directory> [--upload]
# Environment: GH_TOKEN, GH_REPO; REUSE_DRY_RUN_SHA to name the commit the tag
# points at instead of asking GitHub.
# Without --upload, finds the dry run, downloads its installers into the
# output directory and checks them: half of the job, to try by hand. With it,
# uploads them to the release of <tag> as well.
# What it does it reports on stderr. Its only line on stdout is `reused=true`
# or `reused=false`, and either way it exits 0: no usable dry run is a normal
# outcome (the legs build), not a failed release. Bad arguments exit with 2.
#
# Which dry run counts: a successful manual run on the commit the tag names,
# whose four `installers-*` artifacts are all there and not expired (they last
# 14 days). A manual run with `publish` ticked uploads to a release instead
# and has none, so it does not count.
#
# The check on the downloaded files is by kind and version, not by exact name:
# the names are the packaging scripts's, pinned to the product's table by a
# test that ran on this very commit before the dry run was allowed to pass.

set -euo pipefail

tag="${1:-}"
out="${2:-}"
mode="${3:-}"
if [ -z "$tag" ] || [ -z "$out" ] || { [ -n "$mode" ] && [ "$mode" != "--upload" ]; }; then
  echo "usage: scripts/release/reuse-dry-run.sh <tag> <output directory> [--upload]" >&2
  exit 2
fi
repo="${GH_REPO:-}"
if [ -z "$repo" ]; then
  echo "::error::GH_REPO names the repository" >&2
  exit 2
fi

# How the run ends: the result for release.yml on stdout, the reason on stderr.
finish() {
  echo "reused=$1"
  exit 0
}
refuse() {
  echo "no dry run to reuse: $1" >&2
  finish false
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# The first line that starts with one: [package].version.
version="$(awk -F'"' '/^version = "/ { print $2; exit }' "$root/Cargo.toml")"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "::error::Cargo.toml [package].version is '$version', not MAJOR.MINOR.PATCH" >&2
  exit 2
fi

# The commits endpoint dereferences an annotated tag to the commit it names.
sha="${REUSE_DRY_RUN_SHA:-}"
if [ -z "$sha" ]; then
  sha="$(gh api "repos/${repo}/commits/${tag}" --jq '.sha' 2>/dev/null)" || sha=""
fi
[ -n "$sha" ] || refuse "GitHub has no commit for $tag"

artifacts_of() {
  gh api "repos/${repo}/actions/runs/$1/artifacts?per_page=100" \
    --jq '.artifacts[] | select(.expired == false) | .name' 2>/dev/null || true
}

legs="installers-macos-arm64 installers-macos-x86_64 installers-linux-x86_64 installers-windows-x86_64"

# The newest successful dry run on the commit that has all four installers.
dry_run=""
runs="$(gh api "repos/${repo}/actions/workflows/release.yml/runs?head_sha=${sha}&event=workflow_dispatch&per_page=20" \
  --jq '.workflow_runs[] | select(.status == "completed" and .conclusion == "success") | .id' 2>/dev/null)" || runs=""
for run in $runs; do
  names="$(artifacts_of "$run")"
  complete=true
  for leg in $legs; do
    printf '%s\n' "$names" | grep -qx "$leg" || complete=false
  done
  if [ "$complete" = true ]; then
    dry_run="$run"
    break
  fi
done
[ -n "$dry_run" ] || refuse "no successful dry run on $sha has the four installers-* artifacts"
echo "dry run $dry_run on $sha" >&2

shopt -s nullglob
count() {
  local files
  files=("$1"/$2)
  echo "${#files[@]}"
}

# A leg's directory holds the installers of the release: exactly one file of
# each kind that leg packages, every file named after the version, none empty.
# Kinds are the rest of the arguments.
checked() {
  local leg="$1" dir="$out/$1" kind file
  shift
  for kind in "$@"; do
    if [ "$(count "$dir" "*.${kind}")" -ne 1 ]; then
      echo "$leg does not hold exactly one .$kind" >&2
      return 1
    fi
  done
  while IFS= read -r file; do
    case "$(basename "$file")" in
      *"$version"*) ;;
      *) echo "$file is not named after $version" >&2; return 1 ;;
    esac
    if [ ! -s "$file" ]; then
      echo "$file is empty" >&2
      return 1
    fi
  done < <(find "$dir" -type f)
}

mkdir -p "$out"
for leg in $legs; do
  if ! gh run download "$dry_run" --repo "$repo" --name "$leg" --dir "$out/$leg" 2>/dev/null; then
    refuse "could not download $leg"
  fi
  case "$leg" in
    installers-macos-*) kinds="dmg" ;;
    installers-linux-*) kinds="deb rpm" ;;
    installers-windows-*) kinds="exe" ;;
  esac
  # shellcheck disable=SC2086  # the kinds are separate words
  checked "$leg" $kinds || refuse "its $leg does not look built for $version"
done

if [ "$mode" = "--upload" ]; then
  installers=("$out"/installers-*/*)
  failed=false
  for asset in "${installers[@]}"; do
    uploaded=false
    for attempt in 1 2 3; do
      if gh release upload "$tag" "$asset" --clobber --repo "$repo"; then
        uploaded=true
        break
      fi
      if [ "$attempt" -lt 3 ]; then
        sleep "$((attempt * 5))"
      fi
    done
    if [ "$uploaded" != true ]; then
      echo "could not upload $(basename "$asset")" >&2
      failed=true
    fi
  done
  # A leg uploads with --clobber, so one that runs after a partial upload
  # replaces what is there.
  [ "$failed" = false ] || refuse "an installer could not be uploaded; the legs upload again"
fi

finish true
