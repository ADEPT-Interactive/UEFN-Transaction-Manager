# UEFN Transaction Manager 5 for Linux

Start with the included Summit Isles store or review an existing catalog on this computer. The desktop uses system libraries. The command line works without a running desktop. Both work without Wine for local catalogs.

## First launch

Use an ordinary x86-64 Linux desktop account. Compare the archive hash with the SHA-256 from an independent trusted source before extracting. Choose an empty location on a filesystem that allows execution. Stop if verification fails.

```sh
archive={{ARCHIVE}}
sha256sum "$archive"
```

After confirming the hash, run each command in order.

```sh
tar -xJf "$archive"
cd "${archive%.tar.xz}"
sha256sum --check --quiet SHA256SUMS
./utm-studio --check
./utm-studio --example
```

Run `./utm-studio` for the home screen or `./native/utm version` for the CLI. Keep the whole folder together. [Try the sample review](native/README.md) or [compare a price change in the terminal](native/EXAMPLE.md).

## Optional application menu entry

Install a copy for the current user with Python 3.9 or later. Close UTM and run this command from the verified folder.

```sh
python3 user-install.py install
```

Open **UEFN Transaction Manager 5** in your application menu. The installed copy lives under `~/.local/opt/{{NAME}}`. The installer refuses to replace an existing folder, an existing menu item, a modified installation or a symbolic link. Keep the installed path and your desktop data directory in place.

**If the shortcut is missing**, verify and extract the same download in a fresh folder. Keep the original user and `XDG_DATA_HOME`. Run this command from the fresh extraction.

```sh
python3 user-install.py repair
```

Repair compares both copies. It can restore a missing menu entry or finish an interrupted installation that left a temporary link to the same entry. You can repeat the command safely. If it reports a different version, a changed file or a customized shortcut, stop and keep your files. Check that you chose the original archive. If removing a copy previously stopped during cleanup, inspect any reported removal folder separately.

To remove the installed copy, close UTM and run the following command. Removal preserves your settings and drafts.

```sh
python3 "$HOME/.local/opt/{{NAME}}/user-install.py" uninstall
```

The desktop stores state in `$XDG_STATE_HOME/UTM-Studio` or `~/.local/state/UTM-Studio`. A second copy may use the same state. Back up projects separately. To select a different package, follow [Offline updates](native/OFFLINE-UPDATES.md) with `native/UTM-RELEASE.json` and its independent manifest digest. Selecting a package for manual launch leaves existing menu entries unchanged.

## Runtime and troubleshooting

The desktop requires GTK 3, WebKitGTK 4.1 and its helper processes, matching JavaScriptCore 4.1, libsoup 3, fonts, a session bus and an X11 or Wayland display. Keep WebKit sandboxing enabled. Run `./utm-studio --check` in your desktop session for missing-library and helper diagnostics.

| Distribution | System packages |
| --- | --- |
| Debian 13 x86-64 | `libc6`, `libgcc-s1`, `libgtk-3-0t64`, `libwebkit2gtk-4.1-0`, `libjavascriptcoregtk-4.1-0`, `libsoup-3.0-0` |
| Arch and CachyOS | `glibc`, `libgcc`, `gtk3`, `webkit2gtk-4.1`, `libsoup3` |

Use consistent packages from your distribution. The launcher also needs a POSIX shell, GNU coreutils, grep, getconf and ldd. The package names above help diagnose missing dependencies. They do not establish compatibility on an untested installation. Earlier Debian checks used virtual displays. Physical KDE and CachyOS sessions and UEFN through Wine still need verification.

[License](native/LICENSE) · [Third-party software](native/DEPENDENCIES.md) · [Backups and recovery](native/MIGRATION.md)
