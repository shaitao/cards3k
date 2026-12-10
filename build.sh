#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")"

case "$(uname -s)" in
    Darwin) lib=libcards3k_gd.dylib ;;
    Linux) lib=libcards3k_gd.so ;;
    *) echo "Use scripts/build-godot-windows.ps1 on Windows." >&2; exit 1 ;;
esac

cargo build --locked --release --lib -p cards3k-gd --target-dir target
mkdir -p godot/bin
cp "target/release/$lib" godot/bin/
