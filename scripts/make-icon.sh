#!/usr/bin/env bash
# Builds crates/sdp-app/assets/icon/AppIcon.icns from the 3 SVG layer files in that folder.
#   make-icon.sh [--style full|classic]
#   full      a square picture with the background on all of it. macOS 26 and later cut the rounded shape.
#   classic   the rounded body of 824 px with its shadow on a clear canvas.
set -euo pipefail

fail() {
  echo "make-icon: $*" >&2
  exit 1
}

usage="usage: make-icon.sh [--style full|classic]"
style=full
if [ $# -gt 0 ]; then
  [ $# -eq 2 ] && [ "$1" = --style ] || fail "$usage"
  [ "$2" = full ] || [ "$2" = classic ] || fail "$usage"
  style="$2"
fi

command -v rsvg-convert >/dev/null || fail "rsvg-convert is missing. Install it with: brew install librsvg"
command -v iconutil >/dev/null || fail "iconutil is missing. It is a part of macOS."
command -v sips >/dev/null || fail "sips is missing. It is a part of macOS."

icon_dir="$(cd "$(dirname "$0")/.." && pwd)/crates/sdp-app/assets/icon"
icns="$icon_dir/AppIcon.icns"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The 10 pictures of a macOS icon set, as name:pixels.
pictures="16x16:16 16x16@2x:32 32x32:32 32x32@2x:64 128x128:128 128x128@2x:256 256x256:256 256x256@2x:512
  512x512:512 512x512@2x:1024"

# The body of a classic macOS icon: a rounded square of 824 px in the middle of the 1024 px canvas.
body="M383.41 100L640.59 100C722.19 100 763 100 806.92 113.89C854.88 131.34 892.66 169.12 910.11 217.08C924 261 924 \
301.81 924 383.41L924 640.59C924 722.19 924 763 910.11 806.92C892.66 854.88 854.88 892.66 806.92 910.11C763 924 \
722.19 924 640.59 924L383.41 924C301.81 924 261 924 217.08 910.11C169.12 892.66 131.34 854.88 113.89 806.92C100 763 \
100 722.19 100 640.59L100 383.41C100 301.81 100 261 113.89 217.08C131.34 169.12 169.12 131.34 217.08 113.89C261 100 \
301.81 100 383.41 100Z"

# Prints the whole picture as 1 SVG file: the background layer with the foreground layer $1 on top.
# The classic style cuts the body from the layers and adds the shadow and a light edge.
compose() {
  local layers
  layers="$(cat "$icon_dir/background.svg" "$icon_dir/$1")"
  if [ "$style" = full ]; then
    echo "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1024 1024\">$layers</svg>"
    return
  fi
  cat <<EOF
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<defs>
<clipPath id="body"><path d="$body"/></clipPath>
<filter id="lift" x="-15%" y="-15%" width="130%" height="135%" color-interpolation-filters="sRGB">
<feGaussianBlur in="SourceAlpha" stdDeviation="7"/><feOffset dy="10"/>
<feComponentTransfer><feFuncA type="linear" slope=".26"/></feComponentTransfer>
<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
</filter>
</defs>
<g filter="url(#lift)"><g clip-path="url(#body)"><g transform="translate(100 100) scale(0.804688)">
$layers
</g></g></g>
<path d="$body" fill="none" stroke="#FFFFFF" stroke-opacity=".07" stroke-width="3"/>
</svg>
EOF
}

compose foreground.svg >"$tmp/large.svg"
compose foreground-small.svg >"$tmp/small.svg"
mkdir "$tmp/AppIcon.iconset"
for picture in $pictures; do
  px="${picture#*:}"
  # The 16 and 32 px pictures use the small form of the mark.
  if [ "$px" -le 32 ]; then form=small; else form=large; fi
  rsvg-convert -w "$px" -h "$px" "$tmp/$form.svg" -o "$tmp/AppIcon.iconset/icon_${picture%:*}.png"
done
iconutil -c icns "$tmp/AppIcon.iconset" -o "$tmp/AppIcon.icns"

# Self-check: the new file unpacks to the 10 pictures, each with the right width.
iconutil -c iconset "$tmp/AppIcon.icns" -o "$tmp/check.iconset" || fail "check failed: cannot unpack the new file"
for picture in $pictures; do
  png="$tmp/check.iconset/icon_${picture%:*}.png"
  [ -f "$png" ] || fail "check failed: ${png##*/} is missing"
  width="$(sips -g pixelWidth "$png" | awk '/pixelWidth/ { print $2 }')"
  [ "$width" = "${picture#*:}" ] || fail "check failed: ${png##*/} is $width px wide, not ${picture#*:} px"
done
# Only a file that passed the check takes the place of the old one.
mv "$tmp/AppIcon.icns" "$icns"
echo "AppIcon.icns: 10 pictures, ok"
