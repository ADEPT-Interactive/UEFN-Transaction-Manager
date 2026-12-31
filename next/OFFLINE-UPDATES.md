# Choosing a native copy

This is an opt-in, local workflow for native UTM 5 copies. It leaves 4.x, shortcuts, file associations, project files and the currently running program alone. The preview performs no automatic update check. The Windows 4.x installed and portable channels still require different formats and their own verifiers.

## Verify and stage

Obtain the **archive SHA-256** and **manifest SHA-256** through a trusted channel independent of the file transfer. Verify the archive before running anything from it. A checksum supplied only alongside the same download cannot establish who made it. Keep a known-working executable and a backup of your data outside the package store.

Extract the native ZIP or tar.xz into a fresh, empty folder with permissions preserved. Use **Offline updates** on the welcome page or in **Settings**. Choose **Verify a package**, enter the 64-digit manifest hash and select `UTM-RELEASE.json`. Check the displayed platform, version, size and file count. **Stage private copy** copies a verified payload into the local store. **Use this copy** records your selection.

Review the path under **Selected for manual launch**, close UTM and open that file when ready. **Return to previous** rechecks and selects the prior copy. When the first selection has no predecessor, **Clear selection** removes the choice. Neither command deletes a package or rolls project data backward. If the selected build is damaged, open a known-working UTM 5 copy and review recovery there.

## Scripted equivalent

Use the CLI from an already trusted build. Replace the words in angle brackets, including the brackets, with the specific values returned during review. Quote the absolute path. Use the current status `head` for each choice. A rollback changes the head too.

```text
utm update inspect "<manifest path>" <manifest hash>
utm update stage "<manifest path>" <manifest hash> --confirm
utm update status
utm update select <manifest hash> <reviewed head> --confirm
utm update status
utm update rollback <selected hash> <new reviewed head> --confirm
```

The default private store is `%LOCALAPPDATA%\UTM-Studio\Packages` on Windows, or `$XDG_STATE_HOME/UTM-Studio/Packages` on Linux, falling back to `~/.local/state/UTM-Studio/Packages`. The private choice log protects against stale actions, including a change back to a previously selected build. An unresolved write lock or damaged receipt is a reason to keep the store intact and open a known-good copy. Never erase a lock during an update.

Expect refusal for an incorrect pin, unsupported platform, noncanonical manifest, unlisted file, link or reparse point, incompatible executable, changed payload, stale choice or version downgrade. The verifier checks integrity against the supplied pin. It makes no publisher-signature claim and cannot protect a compromised local account. Choosing or staging a package never launches it.
