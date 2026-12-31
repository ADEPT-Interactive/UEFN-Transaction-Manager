# Updating UEFN Transaction Manager on Windows

**Use [UTM 4.6.1](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1) for your island.** UTM 5 is a private preview. You can keep working in 4.x without converting your catalog.

## Choose your download

| How you use UTM | What to keep | How to update |
| --- | --- | --- |
| You ran the Windows installer | Your installation, shortcuts and settings | Start the installed app and choose **Tools → Check for Updates**. For a manual update, use the [Windows installer](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.6.1/UEFN-Transaction-Manager-Installer.exe) under the same Windows user. |
| You extracted a ZIP | The entire folder, including `portable.json` and `resources` | Open that copy and choose **Tools → Check for Updates**. For a manual update, extract the entire [portable ZIP](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.6.1/UEFN-Transaction-Manager-Portable.zip) into a new folder. Keep the previous folder until you have checked your island. |

If you have both copies, check which executable you opened. A portable update replaces files in its own folder. It won't update a shortcut to the installed copy.

### If a portable download cannot be verified

Keep the working folder intact. If you opened UTM 4.3.2 through 4.6.0 from PowerShell 7, the extractor can pick up an incompatible archive module. Save or export your work, close UTM and start it from File Explorer. Try **Tools → Check for Updates** again. If verification still fails, download the separate 4.6.1 ZIP above.

In the folder containing the download, run this PowerShell command before extracting.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\UEFN-Transaction-Manager-Portable.zip'
```

For the [4.6.1 portable ZIP](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1), the hash is `18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc`. Uppercase and lowercase letters are equivalent. Discard the download if any digit or letter differs.

## Before you restart

1. **Keep the work in the window.** Choose **Tools → Export JSON preset**. If you see **Discard changes and install**, cancel and finish saving the changes you want to keep.
2. **Keep the files on disk.** Back up the project, including the descriptor, custom Verse, assets and your generated file. Make a note of the target filename and project settings. A preset alone can't restore those files.
3. **Check the result.** After reopening, select the same project and filename. Compare offers, bundle contents and storefronts. Check the module name, published `verseKey` values and retired keys before writing new Verse. If anything is missing, stop before syncing.

## If you're testing the UTM 5 preview

Use a disposable copy of the project. Extract the native preview into a separate folder. Never unpack it over a 4.x app or give it to a 4.x updater. The Windows migration package is larger because it keeps a working 4.x client available during the transfer.

The following choices appear **only in the private compatibility build**. They won't appear when you install the public 4.6.1 download.

- **Stay in 4.x** keeps the current dashboard open. If UTM asks which catalog to review, choose the generated file your island actually uses, or choose **Continue in 4.x**.
- **Review a copy** opens a read-only comparison. Check the project and filename in **Transfer details**, then compare the saved file in **Verse studio**. If the All Offers button setting differs, **Review saved Verse** is available only when the saved setting reproduces the entire file. Stop if you didn't expect that difference.
- **Approve and open** lets this build open the reviewed project for editing. Approval doesn't sync the catalog. On a later launch, choose **Open UTM 5** to continue or **Revoke approval** to require a fresh review.

Only one editor should be writing to that project. Keep the original client, backup and recovery files even after the first successful launch.

## If something went wrong

| What happened | What to do |
| --- | --- |
| The download stopped | Keep the existing copy. Reopen it and check for updates again. Stop on a publisher or integrity warning. |
| The windows closed during review | Check for another UTM window before reopening the same project. If the previous transfer didn't finish, keep the recovery files, revoke approval and review again. |
| You want to undo a draft | Close the draft or use **Undo**. Check the saved catalog before restoring any local draft. |
| The saved Verse changed | Preserve the current file first. In 4.6.1, **Tools → Restore a backup…** offers up to five recent backups for that project. Check the filename and save time, then compile in UEFN after restoring. Restore any missing textures or custom code from your independent project backup. |

Revoking approval changes what UTM can open next time. It can't undo a project write or reinstall a previous app. See [how to compare and recover a project copy](../next/MIGRATION.md) for the separate recovery steps.
