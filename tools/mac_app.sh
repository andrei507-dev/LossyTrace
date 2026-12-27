#!/bin/bash
# Собирает LossyTrace.app и архив из двух готовых программ (Apple и Intel). Запуск из корня проекта.
set -euo pipefail
version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
app=LossyTrace.app
rm -rf "$app" icon.iconset
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" icon.iconset
lipo -create -output "$app/Contents/MacOS/LossyTrace" target/{aarch64,x86_64}-apple-darwin/release/LossyTrace
for s in 16 32 128 256; do
  sips -z $s $s assets/icon.png --out icon.iconset/icon_${s}x${s}.png >/dev/null
  [ $s = 256 ] || sips -z $((s*2)) $((s*2)) assets/icon.png --out icon.iconset/icon_${s}x${s}@2x.png >/dev/null
done
iconutil -c icns icon.iconset -o "$app/Contents/Resources/icon.icns"
rm -rf icon.iconset
cp LICENSE THIRD-PARTY-LICENSES.txt "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>LossyTrace</string>
  <key>CFBundleDisplayName</key><string>LossyTrace</string>
  <key>CFBundleIdentifier</key><string>io.github.andrei507-dev.lossytrace</string>
  <key>CFBundleExecutable</key><string>LossyTrace</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>ru</string></array>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© 2026 andrei507-dev, MIT</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
# Подпись «от себя»: без неё Mac на процессорах Apple программу не запустит.
codesign --force --deep -s - "$app"
codesign --verify --deep --strict "$app"
# ditto сохраняет подпись и права на запуск.
ditto -c -k --keepParent "$app" "LossyTrace-$version-mac.zip"
ls -l "LossyTrace-$version-mac.zip"
