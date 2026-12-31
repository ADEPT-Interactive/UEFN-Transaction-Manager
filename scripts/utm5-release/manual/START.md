# UEFN Transaction Manager 5

Build your island’s catalog, compare the store for different players and review the Verse before saving. The desktop and command line share the same Rust engine.

**Keep your current UTM and project backup.** Check the download against its independently supplied SHA-256 before opening any files. Extract into a new folder and keep its contents together. Never extract this download over an installed or portable 4.x client. If a security check fails, stop and verify the source of the file.

## Open the example

- **Windows x64** — Open `utm-desktop.exe`. Keep the adjacent `utm.exe` and any supplied loader in place. The desktop needs the system WebView2 runtime.
- **Linux x86-64** — Start `./utm-studio --check` in the desktop folder and then `./utm-studio --example`. The native folder here contains the two executables. See the outer guide for system libraries and optional menu installation. The local catalog tools work independently of Wine. UEFN running through Wine remains unverified.

Choose **Explore Summit Isles** for a fictional catalog. No account, payment, game or editor session is needed for the example.

### Compare a pass for two players

1. In **Store preview**, select **Expedition Pass**. A new player can buy one. Give the test player a pass and open Mountain Lodge. The Weekend Pass grants the same item, so both listings are blocked for that player.
2. In **Test bench**, compare **Buy** with **Capacity**. The latter starts at the limit. A passed guard check means the attempt was blocked as expected. Inspect the events to see whether a prompt ran.
3. Save a first purchase and a cancellation. Change the pass price from 750 to 700 in the draft. In **Saved checks**, the first purchase now spends 50 fewer V-Bucks. The canceled prompt shows a lower listing price and still spends zero.
4. Choose **Undo change** and rerun the checks. In **Economy audit**, compare a bundle with its separate items and follow the links back to the underlying offers.

[Run the pass review from a terminal](EXAMPLE.md) · [More scenarios](QA.md) · [Command reference](CONTRACT.md)

The terminal example creates its own working folder. Compare `baseline.json`, `proposal.json` and `replay.json` there or give those files to a coding agent. No project path or account is needed.

## Open an existing island

Begin with a [copy of your project](MIGRATION.md). Check the descriptor, target Verse file, storefronts, published identifiers, module names and retired keys. **Changes** compares the fields and generated Verse. Resolve validation errors before syncing. Keep custom gameplay in separate files. Simulation cannot verify real player eligibility, payment or fulfillment.

**Ctrl+Shift+S** saves a local draft. Apply pending fields in the inspector first. On reopening, **Compare draft** lets you review an interrupted change against the saved project. Syncing the project is a separate decision.

With [Agent access](AGENTS-HTTP.md) enabled, a project-scoped client can work on the same draft. Ask for a preview, inspect **Changes → Activity**, then decide which edits to keep. Treat a project configuration as private.

## Keep a way back

[Offline updates](OFFLINE-UPDATES.md) verifies a native copy against a trusted manifest digest. It stages files for manual launch. Selecting a previous package does not undo changes to project files. Keep a separate known-working copy and a complete project backup.

The [source-available license](LICENSE), [dependency notes](DEPENDENCIES.md), reviewed feature reports in `audit/` and notices in `licenses/` accompany this build.
