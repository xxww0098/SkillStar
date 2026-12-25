#!/usr/bin/env bash
# Package the macOS release of SkillStar: the skillstar binary as SkillStar.app,
# signed ad hoc, in a disk image the user drags into Applications.
#
# Usage: scripts/release/macos-dmg.sh <skillstar binary> <version> <arm64|x86_64> <out dir>
# Writes <out dir>/SkillStar-<version>-macos-<arch>.dmg and prints its path.
#
# The app carries no Developer ID signature (this repo has no certificate), so
# Gatekeeper holds a downloaded copy until the user lets it open (README,
# "安装与桌面使用"). The asset's name is what the About page's upgrade card
# looks for: ss-core's infra/release_check.rs names the same template, and a
# test there keeps the two in step. Change the name here and there together.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ICON="$REPO_ROOT/gui/nsh/assets/brand/skillstar.png"

APP_NAME="SkillStar"
# Keep the desktop identity used by gui/nsh/src/single_instance.rs.
BUNDLE_ID="dev.skillstar.gui"
EXECUTABLE="skillstar"
HOMEPAGE="https://github.com/xxww0098/SkillStar"
# Preserve the supported macOS minimum.
MIN_MACOS="14.0"
# The release asset's name for each processor; `{version}` is the product
# version. The About page's upgrade card looks for these names (see above).
asset_template() {
  case "$1" in
    arm64) echo "SkillStar-{version}-macos-arm64.dmg" ;;
    x86_64) echo "SkillStar-{version}-macos-x86_64.dmg" ;;
    *) return 1 ;;
  esac
}

die() {
  echo "macos-dmg.sh: $*" >&2
  exit 1
}

[ "$#" -eq 4 ] || die "usage: macos-dmg.sh <skillstar binary> <version> <arm64|x86_64> <out dir>"
binary="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
version="$2"
arch="$3"
out_dir="$(cd "$4" && pwd)"

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "version must be MAJOR.MINOR.PATCH, got '$version'"
template="$(asset_template "$arch")" || die "arch must be arm64 or x86_64, got '$arch'"
asset="${template//\{version\}/$version}"
[ -x "$binary" ] || die "$binary is not an executable"
[ -s "$ICON" ] || die "$ICON is missing"

work="$(mktemp -d)"
mount=""
cleanup() {
  if [ -n "$mount" ]; then
    hdiutil detach "$mount" -quiet || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

# --- SkillStar.app ---------------------------------------------------------

app="$work/app/$APP_NAME.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "$binary" "$contents/MacOS/$EXECUTABLE"
chmod 755 "$contents/MacOS/$EXECUTABLE"

# A disk image named for one processor must hold a binary of that processor.
built="$(lipo -archs "$contents/MacOS/$EXECUTABLE")"
[ "$built" = "$arch" ] || die "the binary is built for '$built', not '$arch'"

# The .icns from the app icon, in the sizes Finder and the Dock ask for.
icon_side="$(sips -g pixelWidth "$ICON" | awk '/pixelWidth/ { print $2 }')"
[ "${icon_side:-0}" -ge 512 ] || die "$ICON is ${icon_side:-?} px wide; 512 or more are needed"
iconset="$work/icon.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ICON" --out "$iconset/icon_${size}x${size}.png" >/dev/null
done
for size in 32 64 256 512; do
  half=$((size / 2))
  sips -z "$size" "$size" "$ICON" --out "$iconset/icon_${half}x${half}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$contents/Resources/icon.icns"

cat >"$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundleExecutable</key>
    <string>$EXECUTABLE</string>
    <key>CFBundleIconFile</key>
    <string>icon.icns</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>$MIN_MACOS</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST
printf 'APPL????' >"$contents/PkgInfo"
plutil -lint "$contents/Info.plist" >/dev/null

# Ad hoc: a valid signature with no identity, which seals the bundle's files.
# The app runs wherever it is copied to; only Gatekeeper wants more.
codesign --force --sign - "$app" 2>/dev/null
codesign --verify --strict "$app"

# The CLI works from inside the bundle, and reports the packaged version.
# Skipped where this processor cannot run the packaged one.
if [ "$arch" = "$(uname -m)" ] || arch "-$arch" /usr/bin/true 2>/dev/null; then
  reported="$(HOME="$work/home" "$contents/MacOS/$EXECUTABLE" --version)"
  [ "$reported" = "$EXECUTABLE $version" ] ||
    die "the packaged binary reports '$reported', expected '$EXECUTABLE $version'"
else
  echo "macos-dmg.sh: cannot run a $arch binary here; skipping the launch check"
fi

# --- The disk image --------------------------------------------------------

staging="$work/dmg"
mkdir -p "$staging"
ditto "$app" "$staging/$APP_NAME.app"
ln -s /Applications "$staging/Applications"

dmg="$out_dir/$asset"
# UDZO: a compressed, read-only image.
hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$staging" \
  -ov -format UDZO -fs HFS+ "$dmg"
hdiutil verify -quiet "$dmg"

# What the user will see once the image is mounted.
mount_point="$work/mount"
hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$mount_point" "$dmg"
mount="$mount_point"
[ -L "$mount_point/Applications" ] || die "the image has no Applications link"
codesign --verify --strict --deep "$mount_point/$APP_NAME.app"
defaults="$(defaults read "$mount_point/$APP_NAME.app/Contents/Info" CFBundleShortVersionString)"
[ "$defaults" = "$version" ] || die "the packaged app reports version '$defaults'"
hdiutil detach -quiet "$mount_point"
mount=""

echo "$dmg"
