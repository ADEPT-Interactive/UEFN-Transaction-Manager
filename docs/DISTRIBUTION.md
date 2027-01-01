# UEFN Transaction Manager distribution and update infrastructure

Transaction Manager 4.7.0 separates human downloads from machine updates and keeps portable upgrades in-place.

The cross-project Cloudflare inventory is maintained in the private [ADEPT-Interactive/infrastructure](https://github.com/ADEPT-Interactive/infrastructure) repository. This public document remains limited to the UTM update contract and intentionally contains no account credentials or secret values.

Current supported public release for the Windows 4.x compatibility channel: `v4.7.0`. Both stable update pointers offer this version. The current native public release is `v5.0.0`.

## Current supported release

`v4.7.0` is the Windows compatibility bridge for UTM 5. `v4.6.1` remains a retained fallback, and `v4.6.0` is retained historically. `v4.4.0` remains publicly retained as the prior stabilization baseline; `v4.3.7` remains publicly retained as the prior regression-recovery baseline; `v4.3.6` remains publicly retained as the prior identity-preservation baseline; `v4.3.5` remains publicly retained as the prior renderer baseline; `v4.3.2` remains publicly retained as the earlier portable-updater acceptance baseline. Their tags, releases, and Git history remain intact.

## Human downloads

For the 4.7.0 compatibility update, use the [versioned installer](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Installer.exe) or [versioned portable ZIP](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Portable.zip) for existing Windows users. The [upgrade guide](UPGRADING-UTM.md) covers backups, project identity and recovery.

The 4.x publisher accepts only stable 4.x tags matching the root application and both lockfile identities. It checks before installing dependencies or reading publication credentials. Promotion also requires a published stable 4.x release. Manual pruning rejects other major versions. The native version under `next/` is independent of those values.

Preserve both human aliases and the existing machine channels when another major version is introduced. A native archive cannot be offered to a 4.x installed or portable client. Before changing the GitHub latest release, resolve every site link to a versioned asset and check the fallback links with both download types. Never publish a private compatibility rehearsal, a test feed or a private source fixture revision.

GitHub Releases is the manual distribution surface. The [4.7.0 release page](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.7.0) and both tagged links above provide the compatible Windows installer and portable package. The earlier [4.6.1 release](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1) remains separately available. Third-party links that still use the floating latest download depend on those filenames continuing to exist. The compatibility bridge has passed and both machine pointers have been promoted. Keep both compatibility filenames available on GitHub Latest even when selecting the native v5 release as Latest; those aliases must be byte-identical copies of the separately tagged compatibility release and explicitly identified as such in the notes. Never point those aliases at a standalone native ZIP.

The compatibility release contains those two unversioned aliases; the native release separately contains small platform-specific archives. Versioned installers, blockmaps, `latest.yml`, portable metadata, checksums, and inventories are internal release artifacts or machine-update objects, not release-page clutter.

## Machine updates

Electron Updater uses the generic HTTPS provider at:

`https://updates.adeptinteractive.net/uem/stable/`

The ADEPT-wide convention is:

`https://updates.adeptinteractive.net/{product}/{channel}/`

A reserved future beta path is `uem/beta/`. The preferred R2 bucket is `adept-software-updates`, with these stable objects:

```text
uem/stable/latest.yml
uem/stable/UEFN-Transaction-Manager-Setup-4.6.1.exe
uem/stable/UEFN-Transaction-Manager-Setup-4.6.1.exe.blockmap
uem/stable/manifests/4.6.1.yml
uem/stable/manifests/portable-4.6.1.json
uem/stable/portable-latest.json
uem/stable/UEFN-Transaction-Manager-4.6.1-Portable.zip
```

After verified promotion, automatic retention removes recognized older release objects from `uem/stable/`, keeping the active payload and feed objects listed above. Newer staged versions and unrecognized keys are preserved. `latest.yml` and `portable-latest.json` are the two mutable pointers; their referenced artifacts remain immutable. Git history and retained GitHub releases provide historical acceptance baselines and manual recovery downloads.

### Build and installer contract

The canonical release version is read from `version.json`, and a tagged release must use the matching `v<version>` tag. The release build targets Windows x64 and the NSIS installer is the primary end-user artifact. Run the complete local candidate flow from the repository root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-release.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\verify-release.ps1
```

The per-user NSIS installer creates Start Menu and desktop shortcuts plus uninstall registrations while preserving Transaction Manager user data on uninstall. Its custom install macro recreates both shortcuts against the current executable and refreshes their AppUserModelID on every installer upgrade. The portable ZIP is a marked `win-unpacked` application directory; portable updates use `portable-latest.json`, staged extraction, rollback, and same-location relaunch without NSIS registrations or shortcuts.

### Portable application updates

The portable ZIP is a `win-unpacked` application directory with a `portable.json` marker at its root. The marker is added only after the installed NSIS package has been built, so the installed build does not identify itself as portable. The application uses that marker to select the portable updater path deterministically.

Portable mode still uses the existing `%LOCALAPPDATA%\UEFN Entitlement Manager` compatibility namespace for settings, logs, discovery cache, and temporary import data. It does not imply a self-contained profile. The portable updater downloads `portable-latest.json`, checks the exact version, byte size, SHA-256, archive readability, required executable/resources, marker, and managed-file list, then extracts to a staging directory. An external PowerShell helper waits for the running process to exit, backs up only marker-declared UTM files, swaps the staged files, preserves neighboring user files, relaunches the same executable, and restores the backup if any swap step fails.

If the directory is read-only, on write-protected media, or blocked by a file lock, the current copy is left in place and the user receives an actionable failure result. The updater never falls back to NSIS. A verified ZIP may be retained for manual installation when automatic replacement is not possible.

The endpoint is intentionally anonymous public-read. It has no Cloudflare Access, application credentials, signed URLs, cookies, or session tokens. Write access is limited to the GitHub Actions R2 credential. The application contains no Cloudflare credentials.

## Publication order

`scripts/publish-updates.mjs` provides the auditable `stage`, `verify`, `promote`, `prune`, and test-prefix cleanup operations. A release stages and verifies the versioned installer, blockmap, immutable manifest, portable ZIP, and portable-latest.json through the public custom domain. It never uploads `latest.yml` during staging.

Staging and promotion pass the checked-out commit through `--source-revision`. Before uploading, the publisher reads the installer metadata with the same YAML parser as the locked 4.x client. It checks the installer paths, SHA-512 values and size, then the portable filename, path, source revision, SHA-256 and size.

The separate `release.published` workflow compares both GitHub aliases under the specific release tag with the staged bytes. It verifies public object availability, a missing object's 404 response and installer range support. Before copying either pointer, it compares both immutable manifests with their origin copies and refuses downgrades or different bytes for a version already live. The two writes are independent. After any failure check each pointer separately, preserve all payloads and resume only with the same verified bytes. Retention requires both mutable feeds to pass the public byte and cache checks and match origin again.

Immutable objects use long-lived immutable cache metadata. `latest.yml` is no-cache. No broad CORS policy is required because Electron Updater is not browser JavaScript.

### Automatic R2 retention

After both promoted feeds pass public byte and cache-policy verification, promotion automatically prunes older versioned installers, blockmaps, portable ZIPs, and immutable manifests. Cleanup is restricted to `adept-software-updates` and the exact `uem/stable/` boundary. Numeric stable-version comparison preserves the current release and newer staged versions. Other products, beta/test prefixes, aliases, and unrecognized keys are untouched.

Before deletion, cleanup reads both mutable feeds directly from R2 and requires them to match the verified release, confirms all current immutable objects exist (five for older releases, four for the 4.7.0 full-download bridge), and completes the paginated inventory. It rechecks origin feeds before each batch of at most 1,000 deletions and fails the workflow on API or per-object errors. Staging and promotion share a GitHub Actions concurrency group with cancellation disabled. Run standalone cleanup only while no release publication is running; external/manual R2 writers are not covered by the workflow lock.

Preview or retry cleanup of an already published release with the same R2 credentials:

```powershell
node scripts/publish-updates.mjs prune --version 4.6.1
# Execute the same verified plan:
node scripts/publish-updates.mjs prune --version 4.6.1 --apply true
```

The command verifies the public current-release payload before planning and defaults to a dry run. Logs include selected keys, object count, and bytes reclaimable. Successful publication retains approximately one release's payload in R2, plus any newer drafts. Failed drafts newer than the public release are intentionally preserved for separate review.

To run the same verified cleanup with the existing GitHub Actions credentials, dispatch `prune-updates.yml` with `version` set to the current published version. This manual workflow shares the publication concurrency group and executes `prune --apply true`; it does not republish or rebuild the release.

An older installer can still update directly to the latest installer; Electron Updater falls back to a full download when its old blockmap is unavailable. A client that already fetched the previous feed may need to check for updates again if its old target was pruned before download. Rollback requires restaging and verifying the historical payload from its retained GitHub release/build before promoting it again. Cleanup never deletes GitHub releases. If cleanup fails, the verified current feeds remain published; fix the permission/API failure and rerun `prune`.

Use `uem/test/<unique-run-id>/` for isolated updater tests. Never put fake versions in stable and never promote a test manifest. Test cleanup is restricted by the helper to `uem/test/` prefixes.

## Credentials

The intended least-privilege R2 S3-compatible credential has Object Read & Write permission scoped to `adept-software-updates`. GitHub Actions receives only these names:

- `ADEPT_UPDATES_R2_ACCESS_KEY_ID`
- `ADEPT_UPDATES_R2_SECRET_ACCESS_KEY`
- repository variable `CLOUDFLARE_ACCOUNT_ID`

The helper uses `region=auto` and the account R2 endpoint. Values are read from the environment, never logged, committed, embedded, or written to update metadata.

## Recovery and cutoff

Before promotion, fix staged objects and rerun verification. If a bad mutable manifest is promoted, restore a previously verified manifest only after confirming that its referenced immutable artifacts remain available. Recovery must leave the public stable origin on the last verified payload until a separately authorized release is ready. The retained 4.4.1, 4.4.0, 4.3.7, 4.3.6, 4.3.5, and 4.3.2 public releases are not the stable pointer after 4.6.1 promotion.

The compatibility namespace and updater path continue to support existing installs, including older 4.0.1 clients; the public 4.3.2 release remains only as the explicitly retained updater baseline. New versions use the ADEPT endpoint and retain the established `uem/stable/` path.

## CI build reuse

The Windows CI job runs the full source test suite and desktop renderer checks before packaging the same checked-out build. Its explicit reuse option refuses non-CI callers, release workflows, version overrides, and mismatched source revisions. Standalone desktop checks still compile before verifying; the publication workflow retains its full source verification. Superseded branch/PR checks may be canceled; main and tag runs are not canceled by newer revisions.

## Release checklist

1. Confirm `version.json`, package metadata, and the tag agree.
2. Run `npm run test:all` and `scripts/verify-release.ps1`.
3. Confirm packaged `resources/app-update.yml` is generic and points exactly at the stable ADEPT URL.
4. Confirm all four 4.7.0 immutable objects are present and public through HTTPS. The new differential blockmap must return 404 to select the verified full-download path.
5. Confirm human aliases are byte-identical to their versioned build artifacts.
6. Create or update a draft GitHub Release with only the two aliases.
7. Review hashes, unsigned SmartScreen wording, and release notes.
8. Publish the release only after review; the separate workflow promotes `latest.yml` last.

The installer is unsigned unless a secure Authenticode certificate is supplied through the release environment. The human release notes disclose Windows SmartScreen behavior. The 4.7.0 bridge retains the established installer and portable update contracts. Both 4.6.1 rollback and bridge-era artifacts must be preserved by retention.

## Rename compatibility boundary

The public product identity is **UEFN Transaction Manager**. The following old-name identifiers are intentionally retained because changing them would fragment existing installs, project state, or editor integrations:

- `AD3PTInteractive.UEFNEntitlementManager` remains the Electron/Windows application ID and AppUserModelID.
- `%LOCALAPPDATA%\UEFN Entitlement Manager` remains the user-data, discovery-cache, log, session, and temporary import namespace.
- `https://updates.adeptinteractive.net/uem/stable/` and its `uem/test/` safety boundary remain the updater paths for existing 4.0.1 installations.
- The `uem-launcher` protocol, `uemDesktop` preload surface, `UEM_*` environment variables and headers, and the `UEFN Entitlement Manager Bridge` health identity remain private technical compatibility surfaces.
- Existing project markers such as `UEFN_ENTITLEMENT_MANAGER_DATA_*`, `# UEM_DATA`, `managed_transactions.verse`, `entitlement_manager.py`, and generated `UEM_*` Verse symbols remain stable so existing projects and editor assignments continue to load.
- The private package name `uefn-entitlement-manager` and bundled `uem-icon.*` asset filenames remain implementation paths; their visible artwork and all customer-facing labels use the new identity.

Installer shortcut behavior is part of that compatibility boundary. The per-user NSIS installer creates `UEFN Transaction Manager.lnk` in Start Menu and on the desktop. Its custom install macro deliberately recreates those links against the current `UEFN Transaction Manager.exe` after each installer upgrade, repairing links carried forward from the old visible/executable name instead of preserving a stale target. The desktop shortcut is therefore expected by default after an installed-build upgrade; portable ZIP updates do not create shell registrations or shortcuts.

## 4.7.0 bridge release gate

The canonical bridge build packages the exact published UTM 5 Windows archive and checks the two independently pinned native payload lanes. It retains the original updater, NSIS identity and portable managed-file marker. CI checks decoded final artifacts; validate real installed and portable upgrades, interrupted delivery, native review, revocation and recovery on exact final packages before advancing the mutable feeds. The private offline fixture is never a public package. For this bridge, the new blockmap must be absent at both the origin and the public endpoint; older releases keep their existing contract. Preserve 4.6.1 and every bridge-era release as rollback assets.
