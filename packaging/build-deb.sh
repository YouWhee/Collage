#!/usr/bin/env bash
# Baut ein .deb-Paket (Ubuntu 24.04 / Linux Mint 22). Einmalig: cargo install cargo-deb
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo-deb >/dev/null || { echo "cargo-deb fehlt: cargo install cargo-deb"; exit 1; }
cargo deb -p collage-app
echo "Fertig:"; ls -1 target/debian/*.deb
