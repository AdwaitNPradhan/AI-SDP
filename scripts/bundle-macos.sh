#!/usr/bin/env bash
# Makes the signed AI-SDP.app bundle for macOS from the sdp-app binary and the icon.
#   bundle-macos.sh [--debug] [--out <dir>] [--no-build]
#   --debug      use the debug profile, not the release profile
#   --out <dir>  make <dir>/AI-SDP.app. The default is target/release/bundle (target/debug/bundle with --debug).
#                It replaces an app of the same name in <dir>.
#   --no-build   do not run cargo build. Use the binary that is there.
# SDP_SIGN_ID names the certificate for the signature. With no SDP_SIGN_ID the signature is ad hoc.
# The script writes only inside the repo or inside <dir>. It installs nothing.
set -euo pipefail

fail() {
  echo "bundle-macos: $*" >&2
  exit 1
}

usage="usage: bundle-macos.sh [--debug] [--out <dir>] [--no-build]"
bundle_id=com.fleapo.ai-sdp
profile=release
build=yes
out=
while [ $# -gt 0 ]; do
  case "$1" in
    --debug) profile=debug ;;
    --no-build) build=no ;;
    --out)
      [ $# -ge 2 ] && [ -n "$2" ] || fail "$usage"
      out="$2"
      shift
      ;;
    *) fail "$usage" ;;
  esac
  shift
done

for tool in cargo jq plutil vtool codesign; do
  command -v "$tool" >/dev/null || fail "$tool is missing."
done

repo="$(cd "$(dirname "$0")/.." && pwd)"
# cargo runs inside the repo, so it uses the toolchain of rust-toolchain.toml from any current folder.
meta="$(cd "$repo" && cargo metadata --no-deps --format-version 1)"
version="$(printf '%s' "$meta" | jq -r '.packages[] | select(.name == "sdp-app") | .version')"
[ -n "$version" ] || fail "cannot read the version of sdp-app from cargo metadata"

# The binary is where cargo puts it. That is target/ in the repo, unless CARGO_TARGET_DIR is set.
bin="$(printf '%s' "$meta" | jq -r '.target_directory')/$profile/sdp-app"
icns="$repo/crates/sdp-app/assets/icon/AppIcon.icns"

if [ "$build" = yes ]; then
  if [ "$profile" = release ]; then
    (cd "$repo" && cargo build --release -p sdp-app)
  else
    (cd "$repo" && cargo build -p sdp-app)
  fi
fi
[ -f "$bin" ] || fail "the binary $bin is missing. Run the script without --no-build."
[ -f "$icns" ] || fail "the icon $icns is missing. Make it with scripts/make-icon.sh."
# shortcut: reads only LC_BUILD_VERSION, which every arm64 binary has. Read LC_VERSION_MIN_MACOSX also if a
# build for an Intel Mac with a target below macOS 10.14 is needed.
minos="$(vtool -show-build "$bin" | awk '$1 == "minos" { print $2; exit }')"
[ -n "$minos" ] || fail "cannot read the minos value of $bin"

out="${out:-$repo/target/$profile/bundle}"
mkdir -p "$out"
app="$(cd "$out" && pwd)/AI-SDP.app"
plist="$app/Contents/Info.plist"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/sdp-app"
cp "$icns" "$app/Contents/Resources/AppIcon.icns"
cat >"$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleName</key><string>AI-SDP</string>
  <key>CFBundleDisplayName</key><string>AI-SDP</string>
  <key>CFBundleExecutable</key><string>sdp-app</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$minos</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
</dict>
</plist>
EOF

# Prints the value of the key $1 of Info.plist, or nothing.
plist_value() {
  /usr/libexec/PlistBuddy -c "Print :$1" "$plist" 2>/dev/null || true
}

# Self-check, before the signature: the bundle is whole.
plutil -lint -s "$plist" || fail "check failed: $plist is not a valid property list"
[ "$(plist_value CFBundleIdentifier)" = "$bundle_id" ] || fail "check failed: CFBundleIdentifier is not $bundle_id"
[ "$(plist_value CFBundleShortVersionString)" = "$version" ] ||
  fail "check failed: CFBundleShortVersionString is not $version"
[ -f "$app/Contents/MacOS/sdp-app" ] && [ -x "$app/Contents/MacOS/sdp-app" ] ||
  fail "check failed: Contents/MacOS/sdp-app is missing or is not executable"
[ -f "$app/Contents/Resources/AppIcon.icns" ] || fail "check failed: Contents/Resources/AppIcon.icns is missing"

sign=(--force --sign "${SDP_SIGN_ID:--}" --identifier "$bundle_id")
# Notarization needs the hardened runtime and a secure timestamp. An ad hoc signature cannot have a timestamp.
[ -z "${SDP_SIGN_ID:-}" ] || sign+=(--options runtime --timestamp)
codesign "${sign[@]}" "$app"

# Self-check, after the signature.
codesign --verify --strict "$app" || fail "check failed: the signature of $app is not valid"

echo "Built: $app"
echo "To open it: double-click the app. If macOS blocks it: System Settings, Privacy & Security, Open Anyway."
echo "To install it: drag AI-SDP.app into the Applications folder."
echo "To sign and notarize it later (needs an Apple Developer ID):" \
  "SDP_SIGN_ID=\"Developer ID Application: <name>\" scripts/bundle-macos.sh, then xcrun notarytool submit."
