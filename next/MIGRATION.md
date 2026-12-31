# Keep an existing island recoverable

The [stable Windows release](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1) remains available. This private preview has no public update path. Keep your current installation and make all trial edits in a disposable project copy. Use separate folders for Windows portable, installed and Linux copies.

## Before opening a copy

1. While your catalog is open in 4.x, choose **Tools → Export JSON preset**. Save the preset outside the app folder. Finish any pending edits, close UTM and back up your project, including custom Verse, textures and your existing managed file. Keep the current installer or portable folder, its original settings and the project’s saved preferences. A catalog export alone cannot restore every preference or hand-written change.
2. Check which project descriptor, Content folder and target filename the game actually uses. Record module names, public API names, active and retired Verse keys, local storefront membership and any custom triggers. Preserve the original spelling.
3. Verify the native archive against a trusted SHA-256. Extract to a separate directory. Keep its supplied files together. Do not point a 4.x updater at this archive.

## Compare before writing

Open the copy in Studio. Start with the saved catalog. Check offer counts, bundle quantities, restrictions and stores. Compare generated Verse with the saved file. Pay particular attention to renamed items, retired keys, asset folders, public identifiers and the optional storefront binding. A proposal that changes the public interface needs a migration review. Stop on an unexplained difference.

**Save draft** keeps a local working copy. Applied edits can also be saved automatically when enabled. After reopening, **Compare draft** shows the difference from the saved source. Review it before restoring. Use **Undo** to withdraw a restored edit. The disk source changes only through a separate save or sync.

For offline JSON or a managed source, [the command guide](CONTRACT.md) gives a snapshot plan, creation, verification and rollback workflow. Keep the original file together with the optional settings export. A snapshot includes its original bytes and may contain private settings. Keep it on the device. Never share that file as a generic catalog example.

## When a retained Windows client offers a transfer

The private compatibility host first opens the 4.x dashboard. Choose **Stay in 4.x** to keep working there. Choose **Review a copy** to check the managed filename, public names, offer and bundle counts, retired keys and preferences in **Transfer details**. The first native window is read-only.

A new 4.x dashboard can show a different setting for the All Offers buttons. When the saved setting reproduces the entire Verse file exactly, UTM offers **Review saved Verse**. That choice keeps the original settings in the recovery copy. It does not replace the saved project. If the difference is unexpected, stay in 4.x. A changed catalog, public name or hand-written line cannot be accepted through this choice.

Inspect the generated file in **Verse studio**. When you return to 4.x, **Approve and open** permits this build to open this project with these verified files. Future launches offer a choice. Use **Revoke approval** to cancel it. Reopen 4.x and start a fresh review if you want to compare again.

If UTM reports an unfinished transfer, first close any other UTM window for this project. Keep the backup and compare the current source. A failed check cannot erase the old files. Never delete a transfer record to force another launch.

## Return to the prior state

- If you have only a draft, close it or undo the change. Reopen the saved copy and confirm the original identities.
- If you synced, review the matching recovery record and restore only when the expected file still matches. If another tool wrote to it, stop. Keep the current source and the backup side by side and compare them first. Restoring a catalog reference cannot remove a texture imported into Content.
- If you selected a different native build, use [local rollback](OFFLINE-UPDATES.md). This changes the selected application. Review catalog and settings recovery separately.
- To return to 4.x after a side-by-side evaluation, close the preview and open the untouched original project in the retained client. Do not let two applications edit the same source.

## Why the update channels stay separate

The existing portable updater expects a complete functioning 4.x application and its marker. Its short process-start check cannot prove that a catalog or its settings survived. The installed updater also depends on its original installer identity, location and publisher rules. A compatibility host can retain 4.x and offer a separately reviewed native copy. The native ZIP alone cannot do that. Keep independent recovery data until the project, settings, generated identities and return path have all been verified. A registered Windows upgrade and rollback are still awaiting an isolated profile.
