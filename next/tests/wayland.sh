#!/bin/sh
# An existing non-root host with Weston. All compositor state is temporary.
set -eu
[ "$(id -u)" -ne 0 ] || { echo 'Run as a normal user.' >&2; exit 2; }
[ "$#" -ge 2 ] || { echo 'Usage: sh tests/wayland.sh studio/target/debug/utm-desktop NEW_OUTPUT_DIR [--all] [--native]' >&2; exit 2; }
[ ! -e "$2" ] || { echo 'Output directory already exists.' >&2; exit 2; }
umask 077
runtime=$(mktemp -d)
export XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY=utm-acceptance
unset DISPLAY GDK_BACKEND
pid=
close_test_compositor() {
    if [ -n "$pid" ]; then
        kill "$pid" 2>/dev/null || :
        wait "$pid" || :
    fi
    if [ -f "$runtime/weston.log" ]; then
        if [ -d "$2" ]; then cp "$runtime/weston.log" "$2/weston.log"; else cat "$runtime/weston.log" >&2; fi
    fi
    rm -rf -- "$runtime"
}
trap 'close_test_compositor "$@"' EXIT
trap 'exit 1' INT TERM
weston --backend=headless-backend.so --no-config --socket="$WAYLAND_DISPLAY" \
    --width=1600 --height=1050 --idle-time=0 --log="$runtime/weston.log" &
pid=$!
attempt=0
while [ ! -S "$runtime/$WAYLAND_DISPLAY" ]; do
    attempt=$((attempt+1))
    if [ "$attempt" -gt 100 ] || ! kill -0 "$pid" 2>/dev/null; then
        echo 'The private Wayland compositor did not start.' >&2
        exit 1
    fi
    sleep 0.1
done
app=$1
output=$2
shift 2
trap 'close_test_compositor "$app" "$output"' EXIT
python3 tests/linux_studio.py "$app" --backend wayland --out "$output" "$@"
