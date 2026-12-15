#!/bin/bash
# Package Atramentum for macOS.
#
# Assembles Atramentum.app (Info.plist, .icns icon, Doc/), ad-hoc signs it and
# zips it with `ditto` (keeps the extended attributes codesign needs) plus a
# SHA-256 file in the same format the in-app updater parses.
#
#   ./package-macos.sh            # host arch (Apple Silicon → arm64)
#   UNIVERSAL=1 ./package-macos.sh  # arm64 + x86_64
#
# Ad-hoc signing is enough for personal use. A public release needs a
# Developer ID certificate + notarization (see Doc/MacOS-Port-Study.md §3.3).

set -euo pipefail
cd "$(dirname "$0")"

APP_NAME="Atramentum"
BIN="target/release/atramentum"
VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
BUNDLE_ID="io.github.alepani70.atramentum"
DIST="atramentum-dist-macos"
APP="$DIST/$APP_NAME.app"

echo "Packaging Atramentum $VERSION for macOS…"

if [ ! -f "$BIN" ]; then
    echo "ERROR: $BIN not found. Build first: cargo build --release" >&2
    exit 1
fi

rm -rf "$DIST"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/atramentum"
cp -R Doc "$APP/Contents/Resources/Doc"

# --- icon ------------------------------------------------------------------
# app_icon.png is 256 px; a 1024 px source is better for Retina, so upscale
# once (sips) and let iconutil pick every size it needs from the iconset.
ICONSET="$DIST/AppIcon.iconset"
mkdir -p "$ICONSET"
sips -z 1024 1024 crates/atramentum/assets/app_icon.png --out "$ICONSET/icon_512x512@2x.png" >/dev/null
for size in 16 32 128 256 512; do
    sips -z $size $size "$ICONSET/icon_512x512@2x.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z $double $double "$ICONSET/icon_512x512@2x.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

# --- Info.plist ------------------------------------------------------------
# CFBundleDocumentTypes makes Finder offer Atramentum for the file types the
# editor highlights; CFBundleVersion must stay numeric-only.
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Atramentum</string>
    <key>CFBundleDisplayName</key><string>Atramentum</string>
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleExecutable</key><string>atramentum</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Text document</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>public.plain-text</string>
                <string>public.source-code</string>
                <string>public.data</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
PLIST

# --- sign ------------------------------------------------------------------
# Ad-hoc: required on Apple Silicon; enough to run locally.
codesign --force --deep --sign - "$APP" 2>&1 | tail -1
codesign --verify --verbose "$APP" 2>&1 | tail -1

# --- zip + checksum --------------------------------------------------------
ZIP="atramentum-macos.zip"
rm -f "$ZIP" "$ZIP.sha256"
ditto -c -k --keepParent "$APP" "$ZIP"
shasum -a 256 "$ZIP" | awk '{printf "%s", $1}' > "$ZIP.sha256"

echo
echo "Done:"
echo "  - $ZIP ($(du -h "$ZIP" | cut -f1))"
echo "  - $ZIP.sha256"
echo "Run it with: open $APP"
