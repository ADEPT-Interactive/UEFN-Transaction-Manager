# Native Linux verification of the shared desktop

**Use [the current package runbook](LINUX-RUN.md) for the new acceptance pass.**

[Recorded Debian 13.7 results](LINUX-PROOF.md) apply to the exact earlier snapshot identified there. This guide also covers subsequent builds which need their own receipts.

This archive is an unpublished source snapshot of UEFN Transaction Manager 5. The current desktop is `next/studio`. It embeds the same offline interface, review, artwork, store preview, test bench, economy audit and HTTP model as Windows. `next/desktop` contributes its **library** only. Its Win32 binary and the older `next/linux` GTK4 experiment are separate regression targets. Do not use those binaries for this acceptance run.

No login, paid service, new OS, UE process, Epic account, external project or production update is required. The Windows cross-check was a Rust type check. Use the installed host libraries for a genuine Linux link and runtime test. Do not set `DOCS_RS`, suppress the WebKit sandbox or run the GUI as root. Never use the provided test modes with a personal project.

## Host requirements

Use x86_64 GNU/Linux, a recent stable Rust toolchain including Cargo (snapshot created with 1.101.0), system C linker, pkg-config, Python 3.11+, coreutils and the archive extractor. Use a writable filesystem with locks. GTK 3, WebKitGTK API 4.1 with JavaScriptCore, Soup 3 and their development metadata are needed to link. Runtime access to these services, the WebKit subprocesses and fonts is required. No browser, Node, Electron or GTK 4 installation is part of this desktop package.

On Debian or Ubuntu, check for `build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libsoup-3.0-dev`. Under Arch or CachyOS look for `base-devel pkgconf gtk3 webkit2gtk-4.1 libsoup3`. Use the package names and versions on the actual distribution. The commands below install nothing. The loopback transport regression and optional live Wine texture checks use the distribution’s existing `/usr/bin/curl` 7.84 or newer with proxies, user curl configuration and redirects disabled. The offline desktop never needs curl to open a catalog. For the optional headless X11 run, use an already available Xvfb, xauth and dbus-run-session. A Wayland test needs an actual compositor and session socket. Xvfb cannot verify Wayland.

## Check, build and test

Start at the extracted archive root. The external ZIP digest should match the supplied hash. Each manifest is locked. Only fetch crates if a network-enabled dependency fetch is authorized. With a populated Cargo cache the build and all fixtures run offline.

```sh
set -eu
sha256sum -c SHA256SUMS
cd next
unset DOCS_RS
export CARGO_BUILD_JOBS=1
rustc -Vv
cargo -V
sha256sum Cargo.lock desktop/Cargo.lock studio/Cargo.lock linux/Cargo.lock
pkg-config --modversion gtk+-3.0 webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0
# Skip this loop if the locked crate archives are present already.
for m in Cargo.toml desktop/Cargo.toml studio/Cargo.toml; do
    cargo fetch --locked --manifest-path "$m" --target x86_64-unknown-linux-gnu
done
export CARGO_NET_OFFLINE=true
cargo test --locked -j1
cargo build --locked -j1
for suite in offline parity catalog agent recovery sync; do
    python3 tests/$suite.py ./target/debug/utm
done
python3 tests/tagged_validation.py --offline --cli target/debug/utm
python3 tests/editor_script.py
python3 tests/replay.py --cli ./target/debug/utm
cargo test --lib --locked --manifest-path desktop/Cargo.toml -j1
cargo test --locked --manifest-path studio/Cargo.toml -j1
cargo build --locked --manifest-path studio/Cargo.toml --features acceptance -j1
ldd studio/target/debug/utm-desktop
```

The core runs independently of the GTK and WebKit prerequisites. The editor script test uses doubles. The replay streams reconstruct result shapes and outcomes in LIVE.md. They contain no captured user or player data. The development binary explicitly includes an acceptance feature. Production builds omit it.

## Exercise the actual UI

Run only commands supported by the available session. Use a fresh output directory each time. The runner starts one native application at a time and supplies its own temporary HOME, state, cache, synthetic descriptor, image and response files. The developer case briefly serves MCP on loopback on a free port. It closes on completion. Results contain the viewport, revision, controls, overflow failures and console traces. Preserve the original logs with the WebKit view snapshots. Check tab order, visual focus, assistive names and reduced motion, icon upload, pricing, bundle details, simulated checkout, graph links and draft review.

```sh
app=./studio/target/debug/utm-desktop
python3 tests/linux_studio.py "$app" --backend x11 --out target/x11-test
python3 tests/linux_studio.py "$app" --backend wayland --out target/wayland-test
python3 tests/linux_studio.py "$app" --backend wayland --out target/wayland-sizes \
  --modes compact labcompact matrixpages matrixpagescompact reviewcompact developercompact artworkcompact checkscompact labmedium developermedium
# If X11 is available only through Xvfb, record the result as virtual X11.
dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' \
  python3 tests/linux_studio.py "$app" --backend x11 --out target/xvfb-test
```

For a disposable virtual Wayland run with an already installed headless-capable Weston, use `dbus-run-session -- sh tests/wayland.sh ./studio/target/debug/utm-desktop target/headless-wayland`. This creates a private compositor and closes that process only. It does not exercise the physical display or a CachyOS desktop session.

For final local binary measurements, without the acceptance feature, run the following.

```sh
python3 tests/build_paths.py
python3 release_build.py cli
python3 release_build.py studio
sha256sum target/release/utm studio/target/release/utm-desktop
stat -c '%s %n' target/release/utm studio/target/release/utm-desktop
./target/release/utm doctor tests/catalog.json
./target/release/utm lab audit tests/catalog.json
./target/release/utm lab matrix tests/catalog.json
```

For each run `tests/linux_studio.py` requires the matching GTK display type, GTK and WebKit versions, a completed interaction sequence, no horizontal overflow and actual PNG captures from that app’s WebKit surface. It never captures a shared screen. Inspect those images for font coverage, cropping, layout and contrast. The optional `webkit2gtk` reference is the exact library already used by Wry and adds no new locked package. Release builds omit the capture module.

Record the distro, exact library and toolchain versions, backend and resolution, build status and first failing step. A headless failure must not be counted as a native GUI pass. Keep default sandbox protections. Display and sandbox hints in the doctor command describe the environment only. A valid Linux result does not prove Wine.

## Wine is a separate, pending test

Native offline catalog operations need no Wine. `src/wine.rs` and `src/host.rs` handle Wine drive resolution, UID, namespace, process start identity, editor descriptor, same-process log and Workflow listener checks. Access to the exact prefix, project, /proc process data and open file descriptors is necessary. Do not loosen sandbox or listener checks to produce a passing result. The live protocol, UEFN startup and editor import gates are excluded from this run. Wine support is unofficial. No launcher, purchase, session or anti-cheat action is part of the harness.

### Separate live protocol acceptance, after authorization

1. Use an unpublished disposable project. Select its descriptor in the native desktop. In Editor, enter the absolute native prefix, Linux process ID and path of the active log. Check the Workflow connection. This uses a specific process only. After a restart enter its new PID. Automatic checks are optional for the current window and stop on a mismatched identity.
2. `utm wine-workflow status PROJECT PREFIX PID LOG` rechecks the command line’s mapped descriptor, the exact process prefix, same user and network namespace, owned log, most recent project event, birth time and owned 127.0.0.1 port 1962. If Wine’s server holds the descriptors instead, the operation is unavailable with this configuration. No fallback accepts an unowned port.
3. When explicitly authorized, use **Verify** for the selected project or `utm wine-verify-texture PROJECT PREFIX PID LOG Icons.Pass`. The separate, editor-owned port 8000 has to complete the MCP exchange. A read-only script checks the selected descriptor, mount and open world, obtains the guest PID, then repeats the check for the texture request. A mapped PNG path must resolve back to its original native file. UTM never adds a drive mapping. Review the editor’s Python permission prompts. An interrupted import is uncertain until the project is inspected.
4. Repeat for a mismatched descriptor, wrong prefix and missing or wrong-class texture. Preserve before/after digests and confirm denial. Only on the matching project exercise the reviewed first save, explicit Workflow compile, reconnect and rollback. Ordinary offline edits and file-only tests do not establish any of these live outcomes.
