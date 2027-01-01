#!/bin/sh
# Use only in a fresh, disposable 1600x1050 X11 session.
set -eu
[ "$(id -u)" -ne 0 ] || exit 2
umask 077
app=$(realpath "$1")
out=$(realpath "$2")
export HOME="$(mktemp -d)/Test User"
mkdir "$HOME"
export XDG_DATA_HOME="$HOME/Data Space" XDG_STATE_HOME="$HOME/State" XDG_CONFIG_HOME="$HOME/Config" XDG_CACHE_HOME="$HOME/Cache" GDK_BACKEND=x11
python3 "$app/user-install.py" install
installed="$HOME/.local/opt/utm-studio-5-dev5-private"
entry="$XDG_DATA_HOME/applications/utm-studio-5-dev5-private.desktop"
desktop-file-validate "$entry"
cp "$entry" "$HOME/menu-original.desktop"
printf '%s\n' '# local change' >> "$entry"
if python3 "$app/user-install.py" repair; then
    echo "Repair accepted a customized desktop entry" >&2
    exit 1
fi
grep -Fxq '# local change' "$entry"
mv "$entry" "$HOME/custom.desktop"
python3 "$app/user-install.py" repair
cmp "$entry" "$HOME/menu-original.desktop"
desktop-file-validate "$entry"
python3 "$app/user-install.py" repair
cmp "$entry" "$HOME/menu-original.desktop"
(cd "$installed" && sha256sum --check --quiet SHA256SUMS)
cat "$entry"
gio launch "$entry"
win=$(timeout 20 xdotool search --onlyvisible --sync --name 'UEFN Transaction Manager' |head -1)
test -n "$win"
pid=$(xdotool getwindowpid "$win")
test "$(readlink "/proc/$pid/exe")" = "$installed/native/utm-desktop"
trap 'kill "$pid" 2>/dev/null || true' EXIT
sleep 8
import -window "$win" "$out/menu.png"
xdotool windowfocus "$win"
xdotool key F1
sleep 2
import -window "$win" "$out/menu-shortcuts.png"
kill "$pid"
trap - EXIT
sleep 1
python3 "$installed/user-install.py" uninstall
test ! -e "$entry"
test ! -e "$installed"
test -d "$XDG_STATE_HOME/UTM-Studio"
grep -Fxq '# local change' "$HOME/custom.desktop"
echo 'PASS exact menu repair, customized entry protection, launch, executable identity, uninstall and state preservation'
