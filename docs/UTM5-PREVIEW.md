# Try the UTM 5 desktop preview

**For a live island, use [UEFN Transaction Manager 4.6.1 for Windows](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1).** The regular download links still lead to 4.x. These instructions are for reviewers who already have a private UTM 5 package.

Choose **Explore Summit Isles** on the home screen or use the example commands below to open it directly. Pick a bundle in **Store preview**, give the sample player one of its items, and compare what they can buy. In **Test bench**, try canceling a purchase, then check the player's inventory. The sample runs locally without UEFN. No payment is made.

## Choose the right package

| If you want to… | Use | What to expect |
| --- | --- | --- |
| Open the preview on Windows x64 | Native Windows ZIP | Extract the entire folder. The desktop uses the system WebView2 runtime. |
| Open the preview on Linux x86-64 | Linux **desktop** `.tar.xz` | Includes the launcher, a runtime check and an optional application menu installer. |
| Work from a terminal on Linux | `native/utm` inside the desktop folder, or `utm` in the separate native archive | Local catalog and command-line work needs no running graphical desktop or Wine. |
| Update an existing 4.x installation | [Windows upgrade guide](UPGRADING-UTM.md) | Keep the installed and portable versions separate. Never point a 4.x updater at a native ZIP or Linux package. |

Before extracting, compare the **archive SHA-256** against the exact value from the person who supplied your build, through an independent trusted channel. Stop if it differs. Keep the original app and project backup. Use a new folder and a disposable project copy. Two preview folders can share the same local settings and drafts.

## Windows

In PowerShell, `Get-FileHash -Algorithm SHA256 -LiteralPath '.\your-download.zip'` displays the archive digest. Substitute the actual filename. After verification, choose **Extract All**. Keep the two executables, the supplied WebView2 loader if present, and all accompanying files together. Open PowerShell in that extracted folder.

```powershell
.\utm.exe version
.\utm-desktop.exe --example
```

If a build that ships a separate loader reports it missing, check that the ZIP was fully extracted. The loader and the Windows WebView2 runtime are separate components. A working CLI alone doesn't establish that the desktop runtime is present. Preview state lives under `%LOCALAPPDATA%\UTM-Studio`.

## Linux

Earlier preview builds were tested on **Debian 13.7 with virtual X11 and Wayland**. The desktop needs a graphical session, GTK 3, WebKitGTK 4.1 with matching JavaScriptCore and helper processes, and libsoup 3. Keep the WebKit sandbox enabled. See the [distribution library names](../next/studio/distribution/README.md#compatibility) if a runtime component is missing.

Use `sha256sum -- your-download.tar.xz` with the actual filename. After verification, extract the **desktop** archive as a normal user, preserving Unix permissions. Open a terminal inside the folder containing `utm-studio`. Run these checks in order and stop if any fails.

```sh
sha256sum --check SHA256SUMS --quiet
./utm-studio --check
./native/utm version
./utm-studio --example
```

The `utm-studio` launcher checks runtime links before starting `native/utm-desktop`. The sample should open in a visible window. If the terminal reports no display, open it inside your desktop session. If it reports a missing WebKit helper, check the system WebKitGTK 4.1 package. The Linux native-only archive doesn't contain the launcher.

To keep the sample's UTM state separate from other previews, replace the last command with the following. Keep the printed folder path to reopen the same drafts later.

```sh
utm_state="$(mktemp -d)" && printf '%s\n' "$utm_state" &&
    XDG_STATE_HOME="$utm_state" ./utm-studio --example
```

**Adding a menu entry is optional.** From the extracted desktop folder, `python3 user-install.py install` adds **UEFN Transaction Manager 5 (Private)** to your menu. It creates a per-user copy in `~/.local/opt/utm-studio-5-dev5-private`. Close Studio before removing that copy with `python3 "$HOME/.local/opt/utm-studio-5-dev5-private/user-install.py" uninstall`. Removal preserves state in `$XDG_STATE_HOME/UTM-Studio` or `~/.local/state/UTM-Studio`.

Native Linux catalog editing and simulation work independently of the Windows editor. Physical CachyOS/KDE, system forced colors, and UEFN discovery, project writes, compilation and reconnect through Wine remain unverified. Keep those workflows on your established setup.

## Keep a way back

For the first review, compare offers, bundles, generated Verse, public names and retired keys before saving. The app can remember a draft separately from saved Verse. Use [project recovery](../next/MIGRATION.md) if the saved file changed.

UTM 5's [offline package selection](../next/OFFLINE-UPDATES.md) is opt-in. It needs a separate trusted hash for `UTM-RELEASE.json`. The Linux desktop folder keeps that file inside `native/`. Selecting a copy records the choice for manual launch. It doesn't update an existing menu entry, change 4.x or restore your project.
