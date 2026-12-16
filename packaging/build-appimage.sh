#!/usr/bin/env bash
# Baut ein AppImage. Benötigt appimagetool im PATH
# (https://github.com/AppImage/appimagetool/releases, als "appimagetool" ausführbar ablegen).
set -euo pipefail
cd "$(dirname "$0")/.."
command -v appimagetool >/dev/null || { echo "appimagetool fehlt (siehe Kommentar im Skript)"; exit 1; }
cargo build --release -p collage-app
APPDIR=target/Collage.AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
cp target/release/collage "$APPDIR/usr/bin/collage"
cp packaging/collage.desktop "$APPDIR/collage.desktop"
cp packaging/collage.desktop "$APPDIR/usr/share/applications/collage.desktop"
cp packaging/collage.svg "$APPDIR/collage.svg"
cp packaging/collage.png "$APPDIR/collage.png"
mkdir -p "$APPDIR/usr/share/metainfo"
cp packaging/collage.metainfo.xml "$APPDIR/usr/share/metainfo/collage.appdata.xml"
cp packaging/collage.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/collage.svg"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/collage" "$@"
EOF
chmod +x "$APPDIR/AppRun"
ARCH=x86_64 appimagetool --no-appstream "$APPDIR" target/Collage-x86_64.AppImage
echo "Fertig: target/Collage-x86_64.AppImage"
