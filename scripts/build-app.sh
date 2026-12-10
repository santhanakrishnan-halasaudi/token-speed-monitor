#!/bin/sh
# Builds the release binary and assembles "Token Speed Monitor.app" next to it.
set -e
cd "$(dirname "$0")/.."
cargo build --release

APP="dist/Token Speed Monitor.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp target/release/token-speed-monitor "$APP/Contents/MacOS/"
cp scripts/icon.icns "$APP/Contents/Resources/" 2>/dev/null || true
cp scripts/token-speed-bridge "$APP/Contents/Resources/token-speed-bridge"
chmod +x "$APP/Contents/Resources/token-speed-bridge"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>              <string>Token Speed Monitor</string>
    <key>CFBundleDisplayName</key>       <string>Token Speed Monitor</string>
    <key>CFBundleIdentifier</key>        <string>com.abilitycoding.token-speed-monitor</string>
    <key>CFBundleVersion</key>            <string>0.1.0</string>
    <key>CFBundleShortVersionString</key> <string>0.1.0</string>
    <key>CFBundleExecutable</key>        <string>token-speed-monitor</string>
    <key>CFBundleIconFile</key>          <string>icon</string>
    <key>CFBundlePackageType</key>       <string>APPL</string>
    <key>LSUIElement</key>               <true/>
    <key>NSHighResolutionCapable</key>  <true/>
</dict>
</plist>
PLIST

touch "$APP"
echo "built $APP"