# UEFN Transaction Manager • private native preview

Keep the extracted folder together. Check the archive SHA-256 against an independent trusted record before opening anything. The `SHA256SUMS` inside the package helps detect extraction errors. The preview is unsigned. Leave your existing 4.x installation or portable folder intact.

## Try the desktop

1. Run `utm-desktop.exe` on Windows x64 or `./utm-desktop` on Linux x86-64. Windows uses an existing WebView2 runtime. Linux uses system GTK 3, WebKitGTK 4.1, JavaScriptCore, Soup 3, a desktop session and the WebKit subprocesses. Keep OS sandboxing enabled. A Linux desktop test does not imply UEFN through Wine has been validated.
2. Choose **Explore Summit Isles**. Open **Store preview** and give the test player an Expedition Pass. Check the Weekend Pass at Mountain Lodge. It grants the same item.
3. In **Test bench**, choose **Cancel prompt**, run the scenario and select **Save check**. Edit the price, apply it, then open **Saved checks**. The price should change while simulated spend stays at zero. Undo the price edit and run the local matrix. In **Economy audit**, compare the Base Camp Bundle with its individual prices. See [QA.md](QA.md) for more scenarios.
4. In **Changes**, preview an edit to nine prices. Inspect the field and Verse differences and undo the draft. The fictional catalog needs no UEFN session, account or payment.

## Create and review an offer

In the offer editor, start from a blank entry or choose a template for a permanent unlock, consumable, timed benefit, random item or paid area. Set the price and select an icon for your project. Enter the actual duration or odds when prompted. **Show in All Offers** adds the listing with the offer in one undo step. Check the ownership and price in **Store preview** before syncing.

Use `utm help` in a terminal for command discovery, or `utm help --json` to inspect each command and its effects. Run `utm doctor` to check the local setup without contacting UEFN.

## Work with a project

Use disposable project copies for evaluation. Open the matching project descriptor, a managed Verse source or a supported catalog. Check the selected module, original keys and backup location before writing. Avoid concurrent editors of the same file. Keep independent copies of any hand-written Verse. Local validation, purchase simulation and offline compile replays cannot establish live eligibility, moderation approval or compatibility with a published island.

Press **Ctrl+Shift+S** to save a local draft. The **Save applied edits automatically** option includes edits made by a connected agent. Apply any pending fields in the inspector first. On reopening, UTM shows the saved project first. Choose **Compare draft** to review a different local copy, restore it as an edit and undo it if needed. Sync is a separate action.

**Agent access** is opt-in. A client that joins the local project uses the same working draft. Inspect its edits, review the saved-file difference and approve a sync separately. See [AGENTS-HTTP.md](AGENTS-HTTP.md) for protocol details, [CONTRACT.md](CONTRACT.md) for the CLI and [OFFLINE-UPDATES.md](OFFLINE-UPDATES.md) for a reversible choice of native copies.

Use the [4.x migration guide](MIGRATION.md) to compare an existing island and plan recovery. Do not install this archive over a portable 4.x folder or send it to an existing updater. Keep the original catalog and settings until you have verified the data, generated identifiers, restore path and backups. The release gate still requires a real registered Windows upgrade and rollback in an isolated profile.

The [ADEPT license](LICENSE), [dependency notes](DEPENDENCIES.md), complete dependency reports in `audit/` and credits in `licenses/` travel with this build.
