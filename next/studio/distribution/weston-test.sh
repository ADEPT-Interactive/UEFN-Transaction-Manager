#!/bin/sh
# Launch the extracted release on a private headless Weston compositor.
set -eu
[ "$(id -u)" -ne 0 ] || exit 2
umask 077
app=$(realpath "$1")
out=$(realpath "$2")
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
HOME=$(mktemp -d)
export HOME XDG_DATA_HOME="$HOME/data" XDG_STATE_HOME="$HOME/state" XDG_CONFIG_HOME="$HOME/config" XDG_CACHE_HOME="$HOME/cache"
export WAYLAND_DISPLAY=utm-rc-$$ GDK_BACKEND=wayland
unset DISPLAY
weston --backend=headless-backend.so --no-config --socket="$WAYLAND_DISPLAY" --width=1600 --height=1050 --idle-time=0 --log="$out/weston.log" &
compositor=$!
trap 'kill "$compositor" 2>/dev/null || true' EXIT
n=0
while ! test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"; do
    n=$((n+1))
    [ "$n" -lt 120 ] && kill -0 "$compositor" 2>/dev/null || exit 1
    sleep .1
done
"$app/utm-studio" --example &
pid=$!
trap 'kill "$pid" "$compositor" 2>/dev/null || true' EXIT
sleep 10
test "$(readlink "/proc/$pid/exe")" = "$app/native/utm-desktop"
ps --ppid "$pid" -o pid,comm
python3 - <<'PY'
from gi.repository import Atspi
import time
def names(obj):
    yield obj.get_name()
    for i in range(obj.get_child_count()):
        yield from names(obj.get_child_at_index(i))
for i in range(12):
    found=set(names(Atspi.get_desktop(0)))
    if 'Offers' in found and 'Store preview' in found:
        print('PASS Wayland app exposed Offers and Store preview via AT-SPI')
        break
    time.sleep(1)
else:
    raise SystemExit('Wayland accessible content not confirmed')
PY
