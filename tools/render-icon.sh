#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
for name in musician instrument player; do
    base="amigo-$name"
    inkscape "packaging/linux/$base.svg" --export-width=256 --export-filename="assets/$base.png"
    magick "assets/$base.png" -define icon:auto-resize=256,128,64,48,32,24,16 "packaging/windows/$base.ico"
done
python3 tools/render-player-icon.py instrument
python3 tools/render-player-icon.py player
