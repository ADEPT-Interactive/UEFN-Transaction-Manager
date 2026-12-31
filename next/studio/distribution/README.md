# UEFN Transaction Manager 5 · private Linux candidate

Build 5.0.0 for x86-64 GNU/Linux. Private evaluation only. Keep the folder together. The package uses the host's GTK and WebKit, with no bundled browser, Electron, Node, background service or automatic updates.

## First start

Compare the downloaded archive's SHA-256 with the separately supplied value before running any file. A checksum inside an archive alone cannot authenticate it. Extract as your normal user on an executable filesystem.

```sh
archive=UTM-5-private-linux-x86_64-REPLACE_WITH_ARCHIVE_SUFFIX.tar.xz
tar -xJf "$archive"
cd "${archive%.tar.xz}"
sha256sum -c SHA256SUMS --quiet
./utm-studio --check
./utm-studio --example
```

Stop on a checksum error. Run ./utm-studio without arguments for the home screen. Start in a terminal for error messages. The check tests dynamic links and expected WebKit helper locations. It cannot guarantee a usable display, compatible GPU or functional sandbox. Keep WebKit sandboxing enabled. A fresh session can take several seconds to paint.

Move the entire extracted folder freely. Run ./native/utm version for the standalone CLI. The CLI can work without the graphical runtime. Only use disposable examples for this candidate. The GUI keeps state in XDG_STATE_HOME/UTM-Studio or ~/.local/state/UTM-Studio. Other Studio builds may use the same state. For an isolated preview use a fresh profile:

```sh
XDG_STATE_HOME="$(mktemp -d)" ./utm-studio --example
```

## Optional menu installation

Python 3.9+ is only needed for the user installer. Run from the verified folder.

```sh
python3 user-install.py install
```

Look for **UEFN Transaction Manager 5 (Private)** in your application menu. A separate copy lives in ~/.local/opt/utm-studio-5-dev5-private. Its desktop entry lives in the applications folder under XDG_DATA_HOME or ~/.local/share. The extracted folder can then move or be removed. Keep the installed copy in place. Uninstall before changing its location, home directory or XDG_DATA_HOME. Quit Studio first.

```sh
python3 "$HOME/.local/opt/utm-studio-5-dev5-private/user-install.py" uninstall
```

Removal preserves user state and parent directories. The installer refuses existing destinations, symlinked path components, unsupported special characters and changed installations. If it refuses, inspect the files yourself before moving them. Do not run as root. No system files or shell profiles are changed.

If the menu entry disappears or installation stops after copying the app, extract the **same download** to a new location and check its original digest. Run `python3 user-install.py repair` from that extraction as the same user with the original `XDG_DATA_HOME`. Repair compares both copies, restores a missing entry and leaves a matching one alone. If installation stopped after creating the entry, repair can finish removing its temporary link. This requires matching contents, owner, package, path and the same two links to one file. It refuses unrelated links and changed entries. After an interrupted removal, inspect any reported hidden removal folder separately. Keep your data and any custom files.

## Compatibility

An earlier source snapshot and its original package layout were exercised on Debian 13.7 amd64 in Cloud with GTK 3.24.49, WebKitGTK and JavaScriptCore 2.52.6, Soup 3.6.5, virtual X11 and headless Weston. The current archive uses the new mark and keeps the independently verifiable offline update under `native/`. Test this revision separately. CachyOS, Arch, KDE Plasma, physical graphics, older distribution versions and live UEFN remain unverified. On CachyOS use the current consistent distribution packages. Avoid mixing archived libraries with a rolling system.

* Both ELF files need glibc and libgcc_s.so.1. In the earlier Cloud package the highest mandatory GLIBC version recorded by readelf -V was 2.34. Newer weak references include 2.39. This ABI floor alone does not establish compatibility with an older distro.
* Locked binding requirements include GTK 3.22+, GLib/GIO 2.70+, WebKitGTK API 4.1 and matching JavaScriptCore 4.1 with engine 2.38+ features, and libsoup 3.0+. Use maintained versions from your distribution including their dependencies, working WebKit subprocesses, session D-Bus, fonts and a Wayland or X11 display. These are build feature floors, not tested minimum package releases. GTK4 or WebKitGTK 6 alone cannot satisfy these SONAMEs.
* Debian 13 package names include libc6, libgcc-s1, libgtk-3-0t64, libwebkit2gtk-4.1-0, libjavascriptcoregtk-4.1-0 and libsoup-3.0-0. Arch equivalents include glibc, libgcc, gtk3, webkit2gtk-4.1 and libsoup3. On Arch the WebKit package includes JavaScriptCore and both subprocesses. Use the distribution's dependency resolver. Development headers and Rust are unnecessary at runtime.
* The launcher expects a POSIX shell, GNU coreutils, grep, getconf and ldd. Use tar and xz for extraction. Wine is unnecessary for offline catalogs. Live Wine editor workflows have not been validated.

Official package references

- https://packages.debian.org/trixie/libwebkit2gtk-4.1-0
- https://packages.debian.org/trixie/amd64/libwebkit2gtk-4.1-0/filelist
- https://archlinux.org/packages/extra/x86_64/webkit2gtk-4.1/
- https://archlinux.org/packages/extra/x86_64/webkit2gtk-4.1/files/
- https://archlinux.org/packages/core/x86_64/libgcc/

For an opt-in update in UTM, verify the independent digest of `native/UTM-RELEASE.json`. The manual selection only stages that sealed subfolder. Menu entries stay on the installed copy.

See native/LICENSE, native/licenses/ and native/audit/ for project terms, third-party notices and offline dependency inventories. No security-advisory clearance or public release approval is implied.
