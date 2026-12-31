**Status, 29 December 2026.** These design and early rehearsal notes preserve the original 4.x assumptions and tests. See [private migration tests](MIGRATION-TESTS.md) for later DPAPI persistence, approved handoff, revocation and rollback. For a native side-by-side evaluation use [the recovery guide](MIGRATION.md). The installed path still needs a real, isolated registration test. No public update has been activated.

## Private rehearsal update

See HANDOFF.md for the editable continuation. The first portable trial used the 4.6.1 helper. The later [six starting layouts](MIGRATION-TESTS.md#six-archived-starting-layouts-on-the-remapped-build) covered 4.3.2, 4.6.0 and 4.6.1 on both channels. An extracted Windows installed payload exercised the same workflow without running registration. No public channel was activated.

# Permanent 4.x migration channels

Design and private evidence only. No feeds, signing settings, installer identities or shortcuts have been changed.

## Keep the old URLs compatible indefinitely

A portable client goes straight to the newest advertised payload. It cannot be assumed to visit any intermediate version. Keep the legacy generic provider root at https://updates.adeptinteractive.net/uem/stable/ and reserve its two existing pointers permanently for complete 4.x-compatible distribution packages. Never redirect either pointer to a Rust archive. Ship fixes to the bridge as monotonically higher compatible versions, including all migration logic in every such version. A client skipping any number of releases must be able to enter at the current bridge. New Rust clients use a distinct native channel with separate installed, portable and Linux artifacts. The deployment and retention jobs must keep bridge payloads, blockmaps, version manifests and rollback archives outside native pruning. Do not enable native auto-update until the chain is independently reviewed.

### Portable

Keep portable-latest.json with version, sourceRevision, filename, path, sha256 and size. Each payload must be a genuine working distribution of the maintained legacy app, with its original UEFN Transaction Manager.exe, bundled application, functioning resources/app/dist-electron/main.cjs and schema-1 portable.json enumerating the managed set. The real main process owns the recovery UI, offline editor and profile export. Retain the existing updater verification. No inert entry point or filename shim. The archive is necessarily much larger than a clean native download. Existing customers can stay on the working legacy app indefinitely.

The legacy PowerShell swap removes its temporary backup after about 1.5 seconds of process survival. No code inside the incoming ZIP runs early enough to change that decision. Consequently the first bridge update must itself be a conventional compatible 4.x maintenance update, without a data migration, 5.x cutover or irreversible settings changes during startup. The original exact executable cannot be guaranteed to survive that old swap. Keep authenticated historical downloads available externally and offer a manual pre-upgrade copy for users needing that exact binary. The working updated bridge is the local 4.x fallback. The later migration is a separate operation.

### Installed Windows

Keep latest.yml, SHA-512 and NSIS blockmap semantics, supported updater switches, x64 per-user one-click behavior and the existing Electron publisher checks. Reuse AD3PTInteractive.UEFNEntitlementManager, the installed registry identity, discovered installation path, UEFN Transaction Manager.exe, AUMI, shortcut repair and existing uninstall data-retention behavior. Preserve the legacy shortcut targets, including upgrades from the old visible name. Do not infer the path from the product name or install a competing registration. Keep the original 4.x launcher responsible for choosing the active client and return to legacy on failure. Native sidecars live outside the directory that NSIS or the portable helper replaces. Preserve the original update namespace and updater cache. Never override a configured signer or disable verification on the strength of one unsigned archive.

## Native handoff protocol

1. The working bridge takes a single-writer lock, checks space for two complete clients and recovery data, stops project mutation, and asks the user to opt into migration. Keep the bridge directly launchable even offline. Obtain the native package using reviewed signed metadata, pinned trust policy, version floor, digest, size and target checks. Refuse untrusted redirects and unsafe archive entries. No credentials, session tokens or browser database copies cross the boundary.
2. Create a new private recovery directory outside both managed roots. For portable installs use an explicitly writable sibling, not a directory inside the helper's cleanup tree. Record catalog bytes, decoded namespaced preferences and drafts, binding choices, original file hashes, generated module names, issued and retired Verse keys, public overrides and old launch target. Preserve source paths without writing project files. If a draft conflicts with managed Verse, retain both and require resolution. Flush a versioned journal before each transition.
3. Stage the native version in an immutable per-version directory. Write only new snapshots. Reopen in a fresh process, validate all fields and settings, compare original bytes and full generated API and binding identities, and compare regenerated Verse. Differences block automatic acceptance and show a reviewable diff. Never treat a process staying alive or the old update-result JSON as migration approval.
4. Require a successful real UI reopen and explicit acceptance. Use an authenticated, one-use local handoff tied to the exact version, project and journal generation. Only then atomically switch the bridge's launch preference. Preserve a visible Open legacy action and original settings. An interrupted or inconsistent journal, missing candidate, revoked package, crash or verification failure selects the old application. Keep newer native drafts separate for recovery. Do not silently back-convert a changed catalog.
5. Recovery deletion is a separate user action after successful verification and a tested restore. No automatic timeout, installer cleanup or native update may remove it. The bridge's increasing version and the selected native version are separate. Rollback switches the local launch preference without weakening Electron downgrade protection.

## Evidence and acceptance boundaries

The public GitHub v4.6.1 release assets were downloaded into an isolated temporary directory and matched against GitHub asset digests. Neither was launched. The 155,889,071-byte ZIP contains 147 files, 349,855,200 bytes unpacked, and 147 managed entries. Its app-update.yml specifies the generic provider and uefn-entitlement-manager-updater cache. The installer is 111,248,329 bytes. Windows reported NotSigned on this specific file.

- Portable SHA-256 18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc
- Installer SHA-256 4cf993b12f060151782b61673b44be3d52c5363cf64af91a7ad8eb73913a66aa

Run python tests/archive461.py ARCHIVE in next on Windows with Node 26, PowerShell and local tagged Git objects. Add --from-460 to verify the older client path. The harness redirects only the TypeScript import extension. Both verifiers accepted the genuine archive. The tagged 4.6.1 verifier rejected incorrect hash, size, entry, executable, marker, schema and version. Modified copies contain real archived files and are never executed. The 4.6.0 test uses isolated Windows PowerShell modules.

tests/portable.py now expects rejection of a Rust-only payload. It discards that download before separately unit-testing the legacy helper with synthetic files. tests/recovery.py exercises snapshot and preference integrity, full catalog and Verse comparisons and failure injection using generated examples. tests/nsis_private.py installs only the offline candidate in a temporary directory. None is proof of the real installed-client upgrade or protected launch journal.

Before release, test real installed and portable clients in disposable Windows accounts, including a version-skipping client, existing renamed install, interrupted update, wrong publisher, profile lock, no disk space, missing drive, failed UI reopen and restore. Verify actual shortcuts, uninstall and rollback after reboot. Require a separate security review of native package verification and the journal, plus owner approval. A public feed is never the test harness.
