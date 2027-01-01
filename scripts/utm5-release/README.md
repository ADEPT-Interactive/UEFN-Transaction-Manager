# Private UTM 5 release checks

Use the [candidate record](candidate.json) and both files supplied through the authorized private channel. It identifies the original 5.0.0 source commit. Later commits can add checkout rules, verification tools and documentation outside the product snapshot. No command here can authorize a tag, make a release public or write to the stable service.

## Verify the source

Place the ZIP and its detached `.SHA256SUMS` side by side in `next/target` without replacing other runs. The package contains the file count recorded in `candidate.json` plus the same manifest. Check its independent SHA-256 before extracting it. Run these commands from the repository root using Python 3.11 or later.

```sh
python -B scripts/utm5-release/candidate.py --checkout
python -B -m unittest discover -s scripts/utm5-release -p 'test_*.py'
node --test --test-concurrency=1 tests/legacy-release-guard.test.mjs tests/distribution.test.ts
node scripts/verify-version.mjs
```

The first command compares the detached and embedded manifests, every member, four locks, 132 binary build inputs, the checkout, its ancestry and Git checkout filters with CRLF conversion on and off. The tests use synthetic observations, temporary files and a private HTTP server with inert bytes. They do not run a client, modify the registry or demonstrate installation.

Run the [Windows](../../next/WINDOWS-BUILD.md) or [Linux](../../next/LINUX-RUN.md) acceptance steps against the verified source on its own host. Keep the [independent build comparison](../../next/REPRODUCIBILITY.md) JSON with the native receipt and the platform delivery receipt. On Windows the latter covers the file-only setup. On Linux it covers the desktop archive.

### Match the existing offline CI job to a candidate

After review, the **UTM 5 offline verification** dispatch takes the approved **candidate.json SHA-256**. Supply the descriptor digest recorded independently at the private handoff, distinct from both the source ZIP digest and the SHA-256 of its detached manifest. Use only the authorized commit. A changed source, guide, harness, lockfile or packaging tool requires a new review. Never upload the private source ZIP to the runner.

The job compares Git checkout bytes and recomputes the exact detached manifest before resolving Rust. After building it repeats the comparison and verifies the package members, licenses, target, executable hashes and loader, then tests a relocated copy and damaged selection rollback. Its logs identify both the source and workflow commits. CI does not retrieve or re-create the original ZIP. This check cannot authorize a customer download. Windows CI uses the MSVC target with the static loader. An archived-client trial with the GNU target and dynamic loader needs the separate matched Windows build and migration evidence.

### Verify a manual release branch

The release branch calls the same read-only verification jobs with the
reviewed descriptor digest. Its Linux job builds the public checkout again
in a clean directory, compares both deliveries, tests the manual archive
and exports the checked download and three fixed-schema reports. It leaves
raw observations, screenshots and test profiles on the disposable runner.
Check the artifact digests printed in the job before using the package.
The local Windows release uses the reviewed GNU pair and requires its own
seven-phase readback. The CI build exercises the MSVC variant separately.

The manual downloads use separate directories and never register an app.
The guest procedure below is for the legacy installed update channel. It
does not run as part of a manual download. Keep Latest and both stable
feeds on 4.x. A manual release grants no permission to promote the bridges.

### Prepare download details for GitHub and the website

Use the two manual desktop archives and the original `manual_check.py --compare` JSON outputs from the [customer package checks](MANUAL-CHECKS.md). Obtain the comparison digests independently before copying those files into the review workspace. Keep the original native packages for the separate migration check. The Linux archive for customers contains the launcher and menu installer. The smaller inner archive is for verification only.

Use `utm.manual.rebuild.2` results. The download check reads both archives in memory and recomputes the sizes and manifest digests for the release notes. It matches the original runtime, licenses and audit records against the baseline receipt, the customer guides against the pinned text, and the Linux installer and launcher against the source. Earlier comparisons omit the baseline. If you have both original output directories, repeat just the comparison on those directories. Keep every original file unchanged.

From a matching checkout, the following PowerShell 7 invocation reads local files and prints the proposed site data. The variables identify the two download files, the two comparison records and their independently retained digests.

```powershell
$review = @(
  '--windows', $WindowsZip, '--windows-comparison', $WindowsRecord,
  '--windows-comparison-sha256', $WindowsRecordHash,
  '--linux', $LinuxDesktop, '--linux-comparison', $LinuxRecord,
  '--linux-comparison-sha256', $LinuxRecordHash
)
python -B scripts/utm5-release/downloads.py @review
python -B scripts/utm5-release/downloads.py @review --notes
```

Keep the output private. The notes distinguish compressed size, the sum of extracted file bytes, the archive checksum and the inner manifest checksum. Disk allocation, local state and system runtimes are separate. The links are proposed versioned destinations and may not exist. Neither output establishes runtime, editor, updater, installer or signing acceptance.

Reconcile the private [per-platform observations](MANUAL-CHECKS.md#reconcile-one-platform) against each archive and comparison. Keep complete results and any earlier failures. Inspect the original runs for the behavior behind the numbers.

After separate approval for the relevant stage, use the exact checkout verified by both CI jobs. Pass its full `checkedCommit` as `--verified-commit`. This can differ from the earlier source commit because the detached descriptor is recorded afterward. Retain the successful CI results separately. The script checks the local commit and saved metadata, with no network access or release authority.

Supply saved [GitHub release responses](https://docs.github.com/en/rest/releases/releases) via `--latest-json` and either `--draft-json` or `--published-json`. Use the actual latest release to verify the 4.x alias links. A draft before tag creation must target the full reviewed commit. For an existing tag, GitHub ignores the draft target. Supply the [ref](https://docs.github.com/en/rest/git/refs) for `tags/v5.0.0` via `--tag-ref-json` and, if annotated, the matching [tag object](https://docs.github.com/en/rest/git/tags) via `--annotated-tag-json`. A published release always requires the ref. The checker compares the resolved commit, repository and asset identifiers, filenames, sizes, digests and public URLs. Keep 4.x as latest while any supported consumer uses its aliases. Stop on a mismatch and leave both update feeds and the website alone.

### Check the old updater without installation

In the full repository, `python -B scripts/utm5-release/legacy_matrix.py` exercises the original update manager, distribution detector, portable verifier and version policy in all 12 locally pinned tags from 4.3.2 through 4.6.1. It checks the Git commits, NSIS settings, helper and package locks. The Node 26 process can use only its temporary folder. It cannot use a network, load native addons or start a subprocess. A test adapter supplies update events and records restart requests. Damaged downloads are inert bytes. The report identifies Electron, builder, updater and YAML versions separately.

The manager exercise covers availability, dismissal, retry, unsaved edits, a failed stop, restart intent, rejection of an unsafe filename and independent checksum and size failures. Real installation, extraction and restart are separate checks. In particular 4.5.0 has its own Electron and builder combination. Exercise its distinct settings reader using `python -B scripts/utm5-release/legacy_preferences.py --versions 4.5.0 4.5.1`.

With the locked 4.6.1 npm tree already present and the pinned Node version, run `python -B scripts/utm5-release/updater_probe.py`. Use `--sdk-root PATH` for a separate prepared checkout with the identical lock. The probe uses the real JavaScript NsisUpdater and its download code. The app adapter and HTTP requests use a disposable directory and a private loopback socket. Node may write only in that directory and cannot load native addons or create children.

Each of 4.6.1, 4.6.0 and 4.3.2 supplies the starting version to the same locked updater. Four short processes test checksum refusal, absent blockmap recovery, verified cache reuse and a changed cache. The pending name, SHA-512, elevation flag and actual SHA-256 must all match the fixture. The bytes are inert text. This test exercises neither an original app shell nor an installer.

The additional `--only-refusal` case runs alone or as part of the default suite. A separate synthetic provider requires a fictional publisher. A test callback can only refuse the inert file. The original updater must report `ERR_UPDATER_INVALID_SIGNATURE`, emit no ready event and leave no pending installer. The historical provider had no configured publisher. This test covers the updater’s response to a refusal. Windows Authenticode verification and publisher acceptance remain separate.

## Verify the delivered bytes

The source pins four lockfiles. The download carries the CLI and Studio graphs only. The independent checker
matches both locks and both feature reports byte for byte, checks crate names and license expressions against
those reports, requires Unicode terms where applicable and compares the repository-supplied license texts with
their reviewed originals. The native builder separately takes each remaining notice and MPL source file from
its checksum-verified Cargo archive. The readback checker does not fetch those archives or give legal clearance.

Supply the independently reviewed SHA-256 of each file. The folder holds the original artifact filenames and `native-package.json` plus `linux-desktop-package.json` or `windows-native-setup.json`. The receipt reader never loads code from an archive. A report from a remote host remains separate from a local verification of downloaded bytes.

```sh
python -B scripts/utm5-release/delivery.py "$FOLDER" \
  --native-sha256 "$NATIVE_SHA" --delivery-sha256 "$DELIVERY_SHA" \
  --comparison "$COMPARISON" --comparison-sha256 "$COMPARISON_SHA"
```

The verifier reads back native membership, manifest and hashes, the loader policy, source documents, locks, feature and license reports, WebView2 notices and reconstructable Rust notices. It checks every member and permission inside the Linux desktop wrapper, or the Windows private setup checksum and its pinned compiler and script receipts. Actual Windows setup extraction, startup and removal need the Windows test phase. The GNU compatibility build requires the exact pinned WebView2 loader. MSVC uses static loading.

## Existing client exercises

The [manual package checks](MANUAL-CHECKS.md) reuse the already compiled Rust pair for a separate customer layout. Preserve the original private package for the legacy bridge. A changed manual manifest is never substituted into the 4.x input.

### Windows customer ZIP

Use the Windows checks in the linked guide first. After the exclusive desktop slot has been granted and the storage preflight has passed, run the following in PowerShell 7. Set `$Folder` to the absolute manual directory, `$Review` to its review digest and `$Native` to the approved original native ZIP digest. Choose one case per invocation. Use the pinned 1.32.1 SDK directory. The cases are `standard`, `custom`, `first`, `absent` and `migration`.

```powershell
$Check = @($Folder, '--original-sha256', $Native, '--review-sha256', $Review, '--slot-confirmed')
python -B scripts/utm5-release/windows_manual.py @Check --phase standard --sdk $SdkRoot
```

The driver verifies the actual download before and after use. The existing UI Automation and SDK client run on the relocated pair against a synthetic project. They compare visible fields, enforce human save consent, preserve retired identities, deny missing assets, restore changes and close the endpoint. A successful result contains only selected fields. Keep raw failures private.

Separately, set `$OldPortable` to the original 4.6.1 portable ZIP. This phase needs psutil and room for one temporary legacy extraction. Use a fresh coordinated slot if needed.

```powershell
python -B scripts/utm5-release/windows_manual.py @Check --phase measure --baseline $OldPortable
```

Keep the full JSON. The pinned collector uses three fresh profiles per program and one repeat per profile in alternating order, with OS caches intact. The reference uses a temporary copy with its automatic update request suppressed. Compare catalog readiness separately from first window visibility. Report whole-tree private bytes, sampled working sets and CPU alongside archive and unpacked size. The installed system WebView is a separate prerequisite. This run cannot qualify registered installation.

### 4.x channels

Follow [the archive rehearsal](../../next/MIGRATION-TESTS.md) first. Keep the original baselines, native archive, both private assembly directories and their receipts immutable. Run `windows_legacy.py` against the exact new archives. File-only results do not count as registered upgrades. The setup host retains the real 4.6.1 executable, original publisher behavior, AppUserModelID and shortcut macros. The hosted application and NSIS registration carry the transition version. Both compatibility builds are private and intentionally use an inert provider.

## Registered upgrade in an offline disposable guest

Before scheduling a guest, run `python -B scripts/utm5-release/legacy_preferences.py` in the full checkout with the original tags and Node 26. It checks each tag against the recorded commit, runs only the project reader, cache and port functions with filesystem permissions restricted to one temporary directory and checks that Aurora and its two Verse files remain byte-identical. The 4.6.0 picker uses the older boolean Python preference helper. The 4.6.1 picker uses its state-valued counterpart. The result covers these file formats without a registered installation.

**Never run on the working PC or in a redirected profile.** Use only an existing disposable Windows x64 guest explicitly authorized for real per-user registration. It must have a blank standard user, PowerShell 7.4+, Python 3.11 or later, WebView2, no external network and only local shell folders. Prepare the guest outside this test. The observer cannot create a guest, change a user, modify networking, elevate, suppress publisher decisions or bypass a refusal. Use one clean guest state per baseline. If a real security prompt, signature mismatch or unexpected existing identity appears, stop and retain the failed run.

The two assemblies must use the **same approved checkout commit** and independent descriptor digest. On the build host record both `sourceRevision` and the distinct `privateSource.fixtureRevision` from the verified assemblies. Never substitute the historical test commit for the actual source commit. Keep both providers offline.

An isolated guest can use a verified extraction instead of a Git checkout. It needs no repository history or credentials. Verify the archive SHA-256 independently **before** extraction, then place that ZIP and its detached manifest in the extraction’s `next/target`. Supply the independent descriptor SHA-256, original source commit, ZIP SHA-256 and detached manifest SHA-256 to initialize the local descriptor.

```powershell
python -B scripts/utm5-release/candidate.py $SourceZip --initialize $DescriptorSha `
  --commit $Revision --archive-sha256 $SourceSha --manifest-sha256 $ManifestSha
python -B scripts/utm5-release/candidate.py $SourceZip --extracted
```

Keep the matching original native ZIP and `native-package.json` in that same private target. Bring over each complete assembly folder with its verified metadata and payload. The observer reads the approved PowerShell, Python and bridge inputs from the extracted source before using them. For a full verified checkout with Git, omit `--extracted`.

Supply absolute paths. `$Installed` and `$Portable` identify the two matching `assembly.json` files inside the guest's `next/target`. Use independent payload digests. Never submit the native ZIP to a 4.x updater. Run the first case with the original published 4.6.1 installer. Repeat separately with 4.6.0 and 4.3.2 only after confirming the original archived identities.

```powershell
python -B scripts/utm5-release/registered.py --disposable-guest $AuthorizedGuest `
  --descriptor-sha256 $DescriptorSha --extracted `
  --from-version 4.6.1 --baseline $OriginalSetup `
  --installed $Installed --portable $Portable `
  --native-sha256 $NativeSha --installed-sha256 $InstalledSha --portable-sha256 $PortableSha
```

1. The observer refuses running apps, existing install state, an administrator, a connected workstation, a changed source or a different package. It verifies each payload against the approved hash. This phase reads both large assemblies. Reserve the disk slot first.
2. Use the normal setup UI on the guest. In the original picker choose **Browse**, select only the generated `Aurora.uefnproject`, allow the cache to save and close the picker without opening the project. The observer checks the natural per-user location, Windows uninstall identity, both shortcuts, the untouched executable and bundle, and the actual manual selection in the discovery cache. It creates a synthetic, nondefault `agent-integration.json` preference only at an unused path. This does not start a server. Only the URL in the previously empty guest's installed updater configuration is temporarily replaced. The exact historical configuration is required. A changed publisher policy stops the test.
3. Use the real installed client's update controls. Stop before restarting so the observer can hash the pending executable. The server retains the verified manifest and complete setup file in memory. It computes SHA-256 and SHA-512 from one read of the setup file and rejects replacement during verification. Later requests use those same bytes. Differential maps are absent. This follows the archived full-download recovery tests. No staging copy is needed. The script restores its temporary URL on an interrupted check if the file still matches the test bytes. It never overwrites the new installation's provider.
4. Let the installed updater restart the app. Never run the downloaded file manually. The observer binds both shell links, the retained launcher, hosted entry point, native files, notices and registration to the original package. The UI prompts then exercise the supplied Aurora test project, two different Verse files, saved binding choice, approval, restart, revocation and recovery. No editor session is required.
5. After the guest app exits, the observer requests rollback twice and checks status. The journal, marker files and recovery reply must refer to the approved generation. It compares both restored files against the original digests before continuing.
6. Use Windows Installed apps to remove the test copy. The recovery files and settings must survive. Reinstall the original baseline on the guest. The observer writes `registered-result.json` only after verifying the original version, links, project files, retired key, settings and recovery bytes again. Keep the guest isolated and discard it through the approved venue after review. Do not upload the profile, raw console, paths or protected approval material.

A successful receipt covers this specific guest, baseline and private package. It does not prove the public origin, a future signed binary, the old portable helper, real editor compatibility or a public release. The private native setup, private Linux desktop entry, inactive provider, private source fixture revision and placeholder documentation are ineligible as final public deliverables. Reverify any actual distribution change on its exact final bytes.

### Interruptions across guest restarts

An existing `UTM-Studio` folder, editor state, rehearsal directory or legacy installation disqualifies a guest from a new trial. Never clear these to make the check pass. A resumed run uses the original authorized guest with the approved checkpoint. Both profile markers, the exact saved port preference and Aurora's remembered selection must survive. Project history is checked semantically because the picker may revise its discovery roots. A second project, loss of the manually selected path or a change to the saved Verse fails the trial.

Use this longer path on a fresh isolated guest only when the owner has also authorized normal restarts of that guest. The script never restarts Windows, installs software, creates an account or changes permissions. Use the same arguments and the same regular user for all three invocations.

1. Add `--reboot-checks` to the first invocation. At **Ready to restart**, exit UTM without installing. The observer checks the pending executable and its cache metadata, restores the guest's provider and writes `pending-reboot.json` with `passed: false`. Record the printed path and digest separately. Restart the disposable guest normally, leaving it offline.
2. Replace `--reboot-checks` with `--resume $PendingRecord --resume-sha256 $PendingDigest`. The observer requires a later Windows boot with the same guest, registry, shortcuts, markers, code and approved package hashes. A fresh private route must see the manifest request and no new payload. Use the original app's **Restart to update** and complete the first project review, then close the native app. Record the new path and digest of `approved-reboot.json` separately. Restart the isolated guest again.
3. Use `--resume $ApprovedRecord --resume-sha256 $ApprovedDigest`. The reviewed project must reopen with its existing approval, then support revocation, rollback, independent copy recovery, uninstall and baseline reinstall. A complete result must contain `pendingReboot: true`, `approvedReboot: true` and a verified cache observation. Neither checkpoint is an acceptance receipt.

Never recompute a missing checkpoint digest from the file you are about to resume. Preserve failures and stop the run if Windows, the user, the package or the registration changed. If only the shorter uninterrupted test has run, both reboot observations remain false.
