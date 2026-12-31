#!/usr/bin/env bash
# Builds Voxarium.app and its disk image. Usage: package-mac.sh <path to THIRD-PARTY.txt>
# Not signed by Apple: only the seal without a name, which chips made by Apple ask of every program.
set -euo pipefail
notices=$1 work=$(mktemp -d)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
disk=$work/disk app=$work/disk/Voxarium.app
mkdir -p dist "$app/Contents/MacOS" "$app/Contents/Resources/licenses"

cp target/release/voxarium "$app/Contents/MacOS/voxarium"
cp LICENSE NOTICE TERMS.md PRIVACY.md docs/user-guide.md "$app/Contents/Resources/"
cp THIRD_PARTY_NOTICES.md ui/LICENSE-*.txt "$notices" "$app/Contents/Resources/licenses/"
cp vendor/voxcpm-rs/LICENSE "$app/Contents/Resources/licenses/LICENSE-voxcpm-rs.txt"
lame=$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*/mp3lame-sys-*/lame/COPYING' | head -n 1)
cp "$lame" "$app/Contents/Resources/licenses/LICENSE-LAME-LGPL.txt"

icons=$work/voxarium.iconset; mkdir "$icons"
for s in 16 32 128 256 512; do
  sips -z $s $s risorse/icona.png --out "$icons/icon_${s}x$s.png" >/dev/null
  [ $s = 512 ] || sips -z $((s * 2)) $((s * 2)) risorse/icona.png --out "$icons/icon_${s}x$s@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/voxarium.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Voxarium</string>
<key>CFBundleDisplayName</key><string>Voxarium</string>
<key>CFBundleIdentifier</key><string>com.enricoschintu.voxarium</string>
<key>CFBundleExecutable</key><string>voxarium</string>
<key>CFBundleIconFile</key><string>voxarium</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.music</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Voxarium records your voice only when you press Record, to clone it. The recording stays on this Mac.</string>
<key>NSHumanReadableCopyright</key><string>Copyright (c) 2026 Enrico Schintu. PolyForm Noncommercial 1.0.0</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"

ln -s /Applications "$disk/Applications"
cat > "$disk/Read me - Leggimi.txt" <<'TEXT'
VOXARIUM FOR MAC, TRIAL VERSION

1. Drag Voxarium into the Applications folder, then open it from there.
2. The app is not signed with Apple, so the first time macOS says that it cannot check it. Close the message, open
   System Settings, Privacy & Security, scroll down and press "Open Anyway".

Please report what does not work: https://github.com/Schengatto/voxarium/issues


VOXARIUM PER MAC, VERSIONE DI PROVA

1. Trascina Voxarium nella cartella Applicazioni, poi aprilo da lì.
2. L'app non è firmata con Apple, quindi la prima volta macOS dice che non può controllarla. Chiudi il messaggio, apri
   Impostazioni di Sistema, Privacy e sicurezza, scorri in basso e premi "Apri comunque".

Segnala quello che non funziona: https://github.com/Schengatto/voxarium/issues
TEXT
# With no size, hdiutil sometimes makes the image too small for what it holds.
hdiutil create -size "$(($(du -sm "$disk" | cut -f1) + 60))m" -volname Voxarium -srcfolder "$disk" -ov -format UDZO dist/voxarium-mac.dmg
ls -l dist
