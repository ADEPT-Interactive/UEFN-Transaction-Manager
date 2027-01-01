#!/bin/sh
set -eu
cd "$(dirname "$0")"
export CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
binary="$CARGO_TARGET_DIR/release/utm-linux"
pkg-config --modversion gtk4
cargo fmt --check
cargo test --locked --manifest-path ../Cargo.toml
cargo test --locked --manifest-path ../desktop/Cargo.toml --lib
cargo test --locked --release
cargo build --locked --release
cargo tree --locked -e normal,build --prefix none --format '{p}' > "$CARGO_TARGET_DIR/linux-tree.txt"
sort -u "$CARGO_TARGET_DIR/linux-tree.txt"
wc -c "$binary"
ldd "$binary"
if [ -n "${GDK_BACKEND:-}" ]; then
  result=$(timeout 45 "$binary" --smoke)
elif command -v xvfb-run >/dev/null; then
  result=$(GDK_BACKEND=x11 timeout 45 xvfb-run -a "$binary" --smoke)
elif [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
  result=$(timeout 45 "$binary" --smoke)
else
  echo "GTK smoke blocked. Use a desktop session or provide xvfb-run." >&2
  exit 1
fi
printf '%s\n' "$result"
printf '%s\n' "$result" | grep -Fxq 'GTK smoke passed'
