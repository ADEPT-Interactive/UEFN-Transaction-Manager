# Set up UTM 5 on Windows or Linux

Choose your desktop archive on the [UTM 5.0.0 release page](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v5.0.0). That page lists both archive and offline manifest checksums. Existing 4.x clients can use the [Windows compatibility update](UPGRADING-UTM.md) once published, or keep [4.6.1 for Windows](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1). These direct native downloads still run in a separate folder and leave the 4.x updater in place.

Choose **Explore Summit Isles** on the home screen or use the example commands below to open it directly. Pick a bundle in **Store preview**, give the sample player one of its items, and compare what they can buy. In **Test bench**, try canceling a purchase, then check the player's inventory. The sample runs locally without UEFN. No payment is made.

## Choose the right package

| If you want to… | Use | What to expect |
| --- | --- | --- |
| Open UTM on Windows x64 | `UEFN-Transaction-Manager-5.0.0-Windows-x64.zip` | Extract the entire folder. The desktop uses the system WebView2 runtime. |
| Open UTM on Linux x86-64 | `UEFN-Transaction-Manager-5.0.0-Linux-x86_64.tar.xz` | Includes the launcher, a runtime check and an optional application menu installer. |
| Work from a terminal on Linux | `native/utm` inside the desktop folder | The local catalog CLI needs no running graphical desktop or Wine. |
| Update an existing 4.x installation | [Windows upgrade guide](UPGRADING-UTM.md) | Keep the installed and portable versions separate. Never point a 4.x updater at a native ZIP or Linux package. |

Before extracting, compare the **archive SHA-256** with a trusted copy of the published checksum. Stop if it differs. Keep the original app and project backup. Use a new folder and a disposable project copy. Two UTM 5 folders can share the same local settings and drafts.

## Windows

In PowerShell, run `Get-FileHash -Algorithm SHA256 -LiteralPath '.\UEFN-Transaction-Manager-5.0.0-Windows-x64.zip'`. The Windows executables are unsigned. Stop if you cannot verify the source or Windows blocks the launch. After verification, choose **Extract All**. Keep both executables, `WebView2Loader.dll` and all accompanying files together. Open `utm-desktop.exe` or run these commands in PowerShell inside the extracted folder.

```powershell
.\utm.exe version
.\utm-desktop.exe --example
```

If the loader is missing, check that the ZIP was fully extracted. The loader and the Windows WebView2 runtime are separate components. A working CLI alone doesn't establish that the desktop runtime is present. UTM 5 state lives under `%LOCALAPPDATA%\UTM-Studio`.

## Linux

The desktop needs a graphical session, GTK 3, WebKitGTK 4.1 with matching JavaScriptCore and helper processes, and libsoup 3. Keep the WebKit sandbox enabled. See the [distribution library names](../next/studio/distribution/README.md#compatibility) if a runtime component is missing.

Use `sha256sum -- UEFN-Transaction-Manager-5.0.0-Linux-x86_64.tar.xz`. After verification, extract the desktop archive as a normal user, preserving Unix permissions. Open a terminal inside the folder containing `utm-studio`. Run these checks in order and stop if any fails.

```sh
sha256sum --check SHA256SUMS --quiet
./utm-studio --check
./native/utm version
./utm-studio --example
```

The `utm-studio` launcher checks runtime links before starting `native/utm-desktop`. The sample should open in a visible window. If the terminal reports no display, open it inside your desktop session. If it reports a missing WebKit helper, check the system WebKitGTK 4.1 package.

To keep the sample's UTM state separate from other copies, replace the last command with the following. Keep the printed folder path to reopen the same drafts later.

```sh
utm_state="$(mktemp -d)" && printf '%s\n' "$utm_state" &&
    XDG_STATE_HOME="$utm_state" ./utm-studio --example
```

**Adding a menu entry is optional.** Close UTM and run `python3 user-install.py install` from the extracted desktop folder with Python 3.9 or newer. This adds **UEFN Transaction Manager 5** to your menu and a per-user copy in `~/.local/opt/utm-studio-5`.

If the shortcut goes missing, extract the same verified download in a new folder and run `python3 user-install.py repair` from there. Stop if it reports a modified installation or customized shortcut. To remove the installed copy, close UTM and run `python3 "$HOME/.local/opt/utm-studio-5/user-install.py" uninstall`. Removal preserves state in `$XDG_STATE_HOME/UTM-Studio` or `~/.local/state/UTM-Studio`.

Native Linux catalog editing and simulation work independently of the Windows editor. Physical CachyOS/KDE, system forced colors, and UEFN discovery, project writes, compilation and reconnect through Wine remain unverified. Keep those workflows on your established setup.

## Keep a way back

Before syncing, compare offers, bundles, generated Verse, public names and retired keys. The app can remember a draft separately from saved Verse. Check the actual managed file on disk after a restore. Use the [recovery guide](UPGRADING-UTM.md#if-something-went-wrong) if the saved file changed.

UTM 5's [offline package selection](../next/OFFLINE-UPDATES.md) is opt-in. It needs a separate trusted hash for `UTM-RELEASE.json`. The Linux desktop folder keeps that file inside `native/`. Selecting a copy records the choice for manual launch. It doesn't update an existing menu entry, change 4.x or restore your project.
