#!/usr/bin/env bash
# Package the Linux release of SkillStar: the skillstar binary as a Debian
# package and an RPM. This build is the CLI; the GUI ships on macOS and Windows.
#
# Usage: scripts/release/linux-packages.sh <skillstar binary> <version> "<maintainer>" <out dir>
# Writes <out dir>/skillstar_<version>_amd64.deb and
#         <out dir>/skillstar-<version>-1.x86_64.rpm, and prints both paths.
#
# Needs dpkg-deb, dpkg-shlibdeps and rpmbuild (Debian/Ubuntu:
# apt install dpkg-dev rpm binutils xz-utils). Build on the oldest system you
# still support: the binary brings that system's glibc along as a dependency.
#
# The assets' names are what the About page's upgrade card looks for (the
# Debian package): ss-core's infra/release_check.rs names the same template,
# and a test there keeps the two in step. Change the name here and there
# together.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LICENSE="$REPO_ROOT/LICENSE"

PACKAGE="skillstar"
# The release assets' names; `{version}` is the product version.
ASSET_TEMPLATE_DEB="skillstar_{version}_amd64.deb"
ASSET_TEMPLATE_RPM="skillstar-{version}-1.x86_64.rpm"
HOMEPAGE="https://github.com/xxww0098/SkillStar"
DESCRIPTION="SkillStar desktop shell and CLI"
LONG_DESCRIPTION=(
  "SkillStar manages the skills of agent coding tools (find, install and"
  "share them through channels), the accounts of their providers and their"
  "quotas. This package is the CLI; the desktop app ships for macOS and Windows."
)

die() {
  echo "linux-packages.sh: $*" >&2
  exit 1
}

[ "$#" -eq 4 ] || die "usage: linux-packages.sh <skillstar binary> <version> \"<maintainer>\" <out dir>"
binary="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
version="$2"
maintainer="$3"
out_dir="$(cd "$4" && pwd)"

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "version must be MAJOR.MINOR.PATCH, got '$version'"
[[ "$maintainer" == *@* ]] || die "maintainer must be \"Name <email>\", got '$maintainer'"
[ -x "$binary" ] || die "$binary is not an executable"
[ -s "$LICENSE" ] || die "$LICENSE is missing"
for tool in objdump dpkg-deb dpkg-shlibdeps rpmbuild rpm; do
  command -v "$tool" >/dev/null || die "$tool is not installed (Debian/Ubuntu: apt install dpkg-dev rpm binutils)"
done

# Both packages are for the x86-64 PC: the workflow builds for
# x86_64-unknown-linux-gnu.
header="$(objdump -f "$binary")"
# "<path>:     file format elf64-x86-64"
grep -q ': *file format elf64-x86-64$' <<<"$header" ||
  die "the binary is not an x86-64 ELF executable; objdump says: $(sed -n 's/^.*file format //p' <<<"$header")"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# --- Debian package --------------------------------------------------------

root="$work/deb/$PACKAGE"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/doc/$PACKAGE"
install -m 0755 "$binary" "$root/usr/bin/$PACKAGE"

# What the binary links at run time, as package names (libc6, libssl3, ...),
# read from the build machine's package database. dpkg-shlibdeps wants the
# package's stanza in debian/control even when it only prints (-O).
mkdir -p "$work/shlibs/debian"
cat >"$work/shlibs/debian/control" <<CONTROL
Source: $PACKAGE
Section: utils
Priority: optional
Maintainer: $maintainer
Description: $DESCRIPTION
 ${LONG_DESCRIPTION[0]}
CONTROL
if ! shlibs="$(cd "$work/shlibs" &&
  dpkg-shlibdeps --ignore-missing-info -O -e"$root/usr/bin/$PACKAGE" 2>&1)"; then
  die "dpkg-shlibdeps could not read the binary's shared libraries: $shlibs"
fi
depends="$(sed -n 's/^shlibs:Depends=//p' <<<"$shlibs")"
[ -n "$depends" ] || die "dpkg-shlibdeps named no shared library for the binary: $shlibs"

{
  echo "Package: $PACKAGE"
  echo "Version: $version"
  echo "Architecture: amd64"
  echo "Maintainer: $maintainer"
  echo "Installed-Size: $(du -sk "$root" | cut -f1)"
  echo "Depends: $depends"
  echo "Section: utils"
  echo "Priority: optional"
  echo "Homepage: $HOMEPAGE"
  echo "Description: $DESCRIPTION"
  for line in "${LONG_DESCRIPTION[@]}"; do
    echo " $line"
  done
} >"$root/DEBIAN/control"

# Debian wants /share/doc/<package>/copyright; the licence file carries the
# copyright line in its appendix.
{
  echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
  echo "Upstream-Name: SkillStar"
  echo "Source: $HOMEPAGE"
  echo
  echo "Files: *"
  sed -n 's/^Copyright (c) \(.*\)/Copyright: \1/p' "$LICENSE"
  echo "License: LicenseRef-MITNC-1.0"
  echo " The complete text of the MITNC-1.0 license follows."
  echo
  sed 's/^/ /' "$LICENSE"
} >"$root/usr/share/doc/$PACKAGE/copyright"
chmod 0644 "$root/DEBIAN/control" "$root/usr/share/doc/$PACKAGE/copyright"

deb="$out_dir/${ASSET_TEMPLATE_DEB//\{version\}/$version}"
dpkg-deb --root-owner-group --build -Zxz "$root" "$deb" >/dev/null

# --- RPM -------------------------------------------------------------------

top="$work/rpm"
mkdir -p "$top/BUILD" "$top/BUILDROOT" "$top/RPMS" "$top/SOURCES" "$top/SPECS" "$top/SRPMS"
install -m 0755 "$binary" "$top/SOURCES/$PACKAGE"
# `%doc LICENSE` reads the file from the build directory.
install -m 0644 "$LICENSE" "$top/BUILD/LICENSE"
# Requires come from the binary's NEEDED entries. A prebuilt binary gets no
# debuginfo package, and none of the distro's post-processing (stripping, man
# page compression) runs on it: the package holds the binary as built.
cat >"$top/SPECS/$PACKAGE.spec" <<SPEC
Name: $PACKAGE
Version: $version
Release: 1
Summary: $DESCRIPTION
License: LicenseRef-MITNC-1.0
URL: $HOMEPAGE
Source0: $PACKAGE

%global debug_package %{nil}
%global __os_install_post %{nil}

%description
${LONG_DESCRIPTION[*]}

%install
install -D -m 0755 %{SOURCE0} %{buildroot}%{_bindir}/$PACKAGE

%files
%{_bindir}/$PACKAGE
%doc LICENSE
SPEC
# rpmbuild echoes every scriptlet it runs; that is for the log, not here.
if ! rpmbuild --define "_topdir $top" -bb "$top/SPECS/$PACKAGE.spec" >"$work/rpmbuild.log" 2>&1; then
  die "rpmbuild failed: $(tail -n 15 "$work/rpmbuild.log")"
fi

rpm="$out_dir/${ASSET_TEMPLATE_RPM//\{version\}/$version}"
mv "$top/RPMS/x86_64/$PACKAGE-$version-1.x86_64.rpm" "$rpm"
chmod 0644 "$deb" "$rpm"

# --- What the packages say -------------------------------------------------

# dpkg-deb prints "Field: value" when asked for more than one field.
deb_id="$(dpkg-deb --field "$deb" Package Version Architecture | sed 's/^[A-Za-z-]*: //' | tr '\n' ' ')"
[ "$deb_id" = "$PACKAGE $version amd64 " ] || die "the Debian package is '$deb_id', not '$PACKAGE $version amd64'"
rpm_id="$(rpm -qp --qf '%{NAME} %{VERSION} %{RELEASE} %{ARCH}' "$rpm")"
[ "$rpm_id" = "$PACKAGE $version 1 x86_64" ] || die "the RPM is '$rpm_id', not '$PACKAGE $version 1 x86_64'"

echo "linux-packages.sh: $PACKAGE needs $(dpkg-deb --field "$deb" Depends)" >&2
echo "linux-packages.sh: $PACKAGE needs $(rpm -qp --requires "$rpm" | tr '\n' ' ')" >&2

echo "$deb"
echo "$rpm"
