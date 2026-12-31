#!/bin/sh
# Offline, one job. Run from next in an independently authenticated, newly extracted snapshot.
set -eu
[ "$(uname -sm)" = "Linux x86_64" ] && [ "$(id -u)" -ne 0 ] || { echo 'Use a normal x86-64 Linux user.' >&2; exit 2; }
[ -r ./studio/distribution/package.py ] || { echo 'Run from next.' >&2; exit 2; }
[ -z "${DOCS_RS-}" ] && [ -z "${WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS-}" ] || { echo 'Keep native linking and sandboxing enabled.' >&2; exit 2; }
export CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true PYTHONUTF8=1 UEM_TEST_NO_GLOBAL_UEFN_PROBE=1
variant=${1-build}
case "$variant" in
  build)
    rustc -vV
    pkg-config --modversion gtk+-3.0 webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0
    python3 -B tests/locked_graph.py x86_64-unknown-linux-gnu
    python3 -B launch/pass-review/workflow/test_agent_review.py
    python3 tests/linux_distribution.py
    cargo test --locked --offline -j1
    cargo test --lib --manifest-path desktop/Cargo.toml --locked --offline -j1
    cargo test --manifest-path studio/Cargo.toml --locked --offline -j1
    python3 tests/build_paths.py
    python3 release_build.py cli
    python3 release_build.py studio
    sha256sum target/release/utm studio/target/release/utm-desktop
    for app in target/release/utm studio/target/release/utm-desktop; do
        readelf --version-info "$app" | grep 'Name: GLIBC_' || true
    done
    cli=./target/release/utm
    for suite in offline parity catalog agent recovery sync; do
        python3 "tests/$suite.py" "$cli"
    done
    python3 tests/guide_history.py
    python3 tests/tagged_backup.py --verify
    python3 tests/skill.py "$cli"
    python3 tests/tagged_preset.py --cli "$cli"
    python3 tests/tagged_matrix.py "$cli"
    python3 tests/tagged_icons.py
    python3 tests/parity_inventory.py
    python3 tests/notices.py
    python3 tests/tagged_validation.py --offline --cli "$cli"
    python3 tests/editor_script.py
    python3 tests/replay.py --cli "$cli"
    python3 package_native.py
    python3 tests/native_pair.py
    python3 studio/distribution/package.py
    python3 tests/verify_linux_release.py
    cargo build --manifest-path studio/Cargo.toml --locked --offline --features acceptance -j1
    ;;
  saved-x11|matrix-x11)
    python3 tests/verify_linux_release.py --path
    set --
    if [ "$variant" = matrix-x11 ]; then set -- --matrix; fi
    dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' env UTM_SAVED_XVFB=1 python3 tests/linux_saved.py "$@"
    ;;
  interruption-x11)
    python3 tests/verify_linux_release.py --path
    dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' python3 tests/linux_interruption.py
    ;;
  x11)
    dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' \
       python3 tests/linux_studio.py ./studio/target/debug/utm-desktop --backend x11 --out target/studio-x11 --all --native
    ;;
  wayland)
    dbus-run-session -- sh tests/wayland.sh ./studio/target/debug/utm-desktop target/studio-wayland --all --native
    ;;
  release-x11|release-wayland|measure-x11)
    app=$(python3 tests/verify_linux_release.py --path)
    evidence="$PWD/target/$variant"
    mkdir "$evidence"
    case "$variant" in
      release-x11) dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' sh studio/distribution/menu-x11.sh "$app" "$evidence" ;;
      release-wayland) dbus-run-session -- sh studio/distribution/weston-test.sh "$app" "$evidence" ;;
      measure-x11) dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' python3 studio/distribution/measure-x11.py "$app" "$evidence" ;;
    esac
    ;;
  *) echo 'Use build, x11, wayland, release-x11, release-wayland, interruption-x11, saved-x11, matrix-x11 or measure-x11.' >&2; exit 2 ;;
esac
