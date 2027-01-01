# Updating UEFN Transaction Manager on Windows

**Existing Windows clients can update through the [UTM 4.7.0 compatibility release](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.7.0) once published.** After updating, choose a project and review the UTM 5 migration offer. The original 4.x updater and recovery path stay available. Until publication, the [4.6.1 stable release](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1) remains the previous fallback. You can also [download UTM 5.0.0 separately](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v5.0.0).

## Choose your 4.x update

| How you use UTM | What to keep | How to update |
| --- | --- | --- |
| You ran the Windows installer | Your installation, shortcuts and settings | Start the installed app and choose **Tools → Check for Updates**. For a manual update, use the [Windows installer](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Installer.exe) under the same Windows user. |
| You extracted a ZIP | The entire folder, including `portable.json` and `resources` | Open that copy and choose **Tools → Check for Updates**. For a manual update, extract the entire [portable ZIP](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Portable.zip) into a new folder. Keep the previous folder until you have checked your island. |

If you have both copies, check which executable you opened. A portable update replaces files in its own folder. It won't update a shortcut to the installed copy.

### If a portable download cannot be verified

Keep the working folder intact. If you opened UTM 4.3.2 through 4.6.0 from PowerShell 7, the extractor can pick up an incompatible archive module. Save or export your work, close UTM and start it from File Explorer. Try **Tools → Check for Updates** again. If verification still fails, download the separate compatibility ZIP above.

In the folder containing the download, run this PowerShell command before extracting.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\UEFN-Transaction-Manager-Portable.zip'
```

Compare the 4.7.0 archive to the hash listed on its own release page. For the historical [4.6.1 portable ZIP](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1), the hash is `18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc`. Uppercase and lowercase letters are equivalent. Discard the download if any digit or letter differs.

## Before you restart

1. **Keep the work in the window.** Choose **Tools → Export JSON preset**. If you see **Discard changes and install**, cancel and finish saving the changes you want to keep.
2. **Keep the files on disk.** Back up the project, including the descriptor, custom Verse, assets and your generated file. Make a note of the target filename and project settings. A preset alone can't restore those files.
3. **Check the result.** After reopening, select the same project and filename. Compare offers, bundle contents and storefronts. Check the module name, published `verseKey` values and retired keys before writing new Verse. If anything is missing, stop before syncing.

## Review the native migration after a 4.x update

Open the original project normally in the compatibility host. Review the read-only native preview and generated Verse. If anything differs unexpectedly, choose to stay in 4.x. Approve only the reviewed catalog; the host retains recovery files and separate per-project approval. If an update check or download is active, finish or cancel it first and reopen the project.

## Open a project copy in UTM 5

1. Complete the backup above. [Verify and extract the UTM 5 download](UTM5-PREVIEW.md) into its own folder. Never unpack it over a 4.x app or give it to a 4.x updater.
2. Open **Explore Summit Isles** first. When you are ready, choose a copy of your project's `.uefnproject` file. Only one client should write to it. Follow the included `MIGRATION.md` and compare the saved catalog with the new draft.
3. Before syncing, check the target filename in **Verse studio**. If your project uses a custom name, select it again if needed. Check the offer counts, bundle quantities, storefronts and identifiers. Investigate unexplained changes before writing.
4. To go back, close UTM 5 and reopen the original client and project. Recheck the target filename. If you wrote to the original project, restore its backup first. Switching app versions alone cannot restore the files.

## If something went wrong

| What happened | What to do |
| --- | --- |
| The download stopped | Keep the existing copy. Reopen it and check for updates again. Stop on a publisher or integrity warning. |
| The window closed during review | Check for another UTM window before reopening the same project. Keep the recovery files and compare the saved Verse with the draft before making another change. |
| You want to undo a draft | Close the draft or use **Undo**. Check the saved catalog before restoring any local draft. |
| The saved Verse changed | Preserve the current file first. In 4.6.1, **Tools → Restore a backup…** offers up to five recent backups for that project. Check the filename and save time, then compile in UEFN after restoring. Restore any missing textures or custom code from your independent project backup. |

After restoring, check the actual managed file on disk. A draft or a previously displayed proposal can still show edits that were never saved. Keep the independent backup until the restored project compiles.
