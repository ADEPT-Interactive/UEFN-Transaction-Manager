# Validate the UTM 5 manual downloads

Start from the two verified builds of the same reviewed source. Use the tools inside that source archive. Keep each original ZIP, detached manifest, package receipt and test result. The native binaries, licenses and locked reports must remain byte-identical. The customer documents and the outer Linux menu name differ, so retain the new manifest SHA-256 and verify the new packages independently.

## Inputs

- Use the existing authorized, unprivileged build environment. Do not change the OS or start an editor. Use existing original native delivery receipts and the exact comparison JSON from `compare_builds.py --delivery`. Keep its original bytes, including a BOM if present.
- Before extraction independently verify the source ZIP and the detached manifest. Set `SRC` to the absolute path of the original ZIP beside its detached `.SHA256SUMS`. Supply the approved ZIP SHA-256 in `SRC_SHA`, detached manifest SHA-256 in `SUMS_SHA`, full source commit in `REVISION` and source descriptor SHA-256 in `PIN_SHA`. Never use the package's own output as the authority for admitting its code.
- Set `NATIVE` to the verified original native archive digest, `DELIVERY` to the private desktop archive digest on Linux or the private file-only setup digest on Windows. Set `CMP` and `CMP_SHA` to the absolute path and SHA-256 of the original independent comparison receipt. The steps below use no downloads or Cargo commands.

## Linux

From each clean source extraction run the following. The descriptor contains the digest of the entire ZIP and therefore lives outside that ZIP. Initialization writes only the independently pinned `scripts/utm5-release/candidate.json`. It cannot overwrite an existing different descriptor.

```sh
set -eu
export PYTHONDONTWRITEBYTECODE=1 PYTHONUTF8=1
qa=scripts/utm5-release
sha256sum --check --quiet SHA256SUMS
python3 -B "$qa/candidate.py" "$SRC" --initialize "$PIN_SHA" \
  --commit "$REVISION" --archive-sha256 "$SRC_SHA" --manifest-sha256 "$SUMS_SHA"
python3 -B "$qa/candidate.py" "$SRC" --extracted
python3 -B "$qa/manual.py" next/target --source "$SRC" --extracted \
  --native-sha256 "$NATIVE" --delivery-sha256 "$DELIVERY" \
  --comparison "$CMP" --comparison-sha256 "$CMP_SHA"
```

The last command emits a JSON object with `folder`, `reviewSha256`, `archive`, `archiveSha256` and `manifestSha256`. Compare the two outputs. Set `FOLDER` to the first emitted folder name, `REVIEW` to its review digest and `OTHER` to the absolute manual output directory from the second build. Return to the first extraction. Use a normal, non-root account. Allow each phase to finish before starting the next one.

Save the full `utm.manual.rebuild.2` JSON from `--compare` and record its file digest separately. The included `baseline` is the private native receipt. Keep it with the QA records. The release text uses only the checked desktop download and inner manifest measurements.

```sh
python3 -B "$qa/manual_check.py" "next/target/$FOLDER" --compare "$OTHER" \
  --source "$SRC" --extracted --original-sha256 "$NATIVE" --review-sha256 "$REVIEW"
for phase in cli x11 agent-x11 wayland measure; do
  python3 -B "$qa/manual_check.py" "next/target/$FOLDER" \
    --source "$SRC" --extracted --original-sha256 "$NATIVE" \
    --review-sha256 "$REVIEW" --phase "$phase" || exit 1
done
sha256sum --check --quiet SHA256SUMS
python3 -B "$qa/candidate.py" "$SRC" --extracted
```

Keep the private `phase.json` and its independently logged SHA-256 from each successful execution. Both scripts use a fresh directory under `next/target` with the name printed on stderr. A failed display run can leave diagnostics there. Retain the original attempt and use the new directory for a corrected run. Only a successful phase with its final archive readback writes `phase.json`. Verification alone prints `execution: false` and creates no receipt.

The receipt identifies the source, customer archive, review, original binary package and driver. In the CLI receipt an absent SDK appears as `null`. The Linux CLI phase includes the relocated customer archive, install and repair with a locked application directory, custom shortcuts, changed files, links, and uninstall in a temporary home.

On Linux retain the output of `test-package.py` for both private and manual packages. In each case the interrupted link check requires uninstall to stop while the two names exist. Repair from the original extraction must remove only the matching temporary link, keep the same menu inode and preserve the draft sentinel. An unrelated hard link must still block repair and uninstall. The separate X11 phase launches the restored menu item.

The X11 phase uses the same menu script with only the two occurrences of the private directory name changed. Expect an optional `utm-studio-5` desktop entry and per-user folder in a disposable home. Repair must refuse a customized entry, restore a missing one byte for byte and leave a matching one alone. The restored menu must launch the intended native executable and uninstall without removing state. The Wayland phase opens the relocated package in a private Weston compositor. These checks cannot establish real physical display or Wine editor behavior.

The `agent-x11` phase needs PyGObject, GTK 3, AT-SPI 2, xdotool and ImageMagick in the existing test environment. It runs a fresh Xvfb with its own clipboard and session bus. Studio opens a disposable Pine Ridge project. The driver uses accessible actions to choose a free port, confirm local access and copy both configurations. Two Python clients exercise the actual loopback HTTP service, including the fixed 4.6.1 address. The checker requires specific refusal codes. It reads the revision and the new 250 V-Bucks offer in the UI, invokes Undo and requires both clients to see the entire clean catalog at a new revision.

Retain `agent.json`, `agent-edit.png` and `agent-undo.png` privately. The screenshots show the catalog, never the endpoint page. Verify all three project hashes after the process exits. This is a separate package check from the acceptance renderer and the optional SDK. It needs neither an editor nor a live island.

Keep `metrics.json` and the three measurement images private. Each trial starts with a fresh profile, leaving OS caches intact. Window mapping and detection of contrasting pixels do not measure input readiness. The observer samples descendants of the launched process, including the WebKit network and web processes. The final PSS apportions shared pages. Summed RSS may count the same pages more than once. CPU at that sample is split into time for living processes and time attributed to children they have waited on. It cannot include work outside the observed tree. The idle figure covers the interval roughly 10 to 15 seconds after content appears. Its percentage is relative to a single CPU core. If a PID or start time changes, the interval and the three-run idle median stay unavailable. Never replace a missing sample with zero or compare these virtual-display figures directly with the paired Windows runs.

## Windows

Run only during a separately cleared Windows slot. In PowerShell 7 use the same hash and folder parameters as above with `python -B`. In a full checkout use `candidate.py --checkout` and omit `--extracted`. In a clean extraction use the initialization step above. Use `--compare` and `--phase cli`. Pass `--sdk` to the latter only if the existing approved 1.32.1 SDK directory is present. Use `windows_manual.py` with the same source and original and review hashes, one `--phase` per run. Specify `--sdk` for standard, custom, first, absent and migration. Supply the original 4.6.1 portable ZIP using `--baseline` for measure. Pass `--slot-confirmed` only after clearance. The Windows manual ZIP makes no registration changes. A registered 4.x update requires different compatibility artifacts and a separate authorized guest.

## Expected proof

1. Both platforms must retain the original CLI and Studio SHA-256 values and all notices. The updated customer documents require a new native manifest. Archive names do not overlap either 4.x GitHub alias.
2. The CLI reads the shipped example, checks a first grant and an owner denial, replays three recorded cases, detects the two affected results of a proposed 700 price and confirms all three originals again. The checker then runs the same commands via the exact reviewed tutorial block with Windows PowerShell or a shell and Python 3. It checks the six extracted inputs, every JSON response and the three summary lines against direct CLI results. Only the reviewed source supplies commands. It also tests the relocated CLI, stdio, digest refusal, explicit staging, damaged selection, stale state and rollback.
3. Retain `review.json`, the native and outer archive digests, both manifest digests, phase logs, the local review JSON and the new Linux captures separately. The program marks the resulting files ineligible for publication. Changing only a filename, a flag or a checksum cannot replace distribution testing.
4. The customer comparison checks both independently assembled file sets including the review and checksums. Preserve its JSON separately from the original build comparison. Never write a comparison over another receipt.

## Reconcile one platform

Use the desktop archive a user would extract. Supply the original comparison and its independent digest. Repeat `--phase` once per completed execution, pairing the SHA-256 from its log with the corresponding observations directory. Leave screenshots, measurements and the compositor log in their original directories for readback.

```sh
python3 -B "$qa/phase_review.py" "$DESKTOP" --source "$SRC" --extracted \
  --comparison "$COMPARISON" --comparison-sha256 "$COMPARISON_SHA" \
  --phase "$CLI_SHA" "$CLI_DIR" --phase "$MENU_SHA" "$MENU_DIR" \
  --phase "$AGENT_SHA" "$AGENT_DIR" --phase "$WAYLAND_SHA" "$WAYLAND_DIR" \
  --phase "$MEASURE_SHA" "$MEASURE_DIR"
```

For Windows use the ZIP, the same CLI and measurement arguments, and one pair for each of standard, custom, first, absent and migration instead of the Linux display tests. Omit `--extracted` in the matching Git checkout. Review the actual screenshots and original logs separately. The index checks consistency, including driver identities, package contents and recomputed medians. It never starts an application. Missing phases are listed with exit code 1. Verification-only records cannot fill them. Retain the index privately with the original results. The checks cover the manual download and confer no authorization to release or change the 4.x feeds.
