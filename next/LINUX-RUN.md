# Current Linux build and release checks

This private 5.0.0 build targets the successor to the frozen 0b4eb0c0 package. Keep each receipt with the source digest that produced it. The stable 4.x update feeds remain independent.

The build checks all four version pins, resolves the production packages and features offline, and runs the synthetic Summit Isles review tests. After packaging, `tests/native_pair.py` also drives the relocated CLI and its stdio server on the same disposable catalog. Keep the `utm.ownership.review.1` JSON line. Expect 16 matching results, five matching snapshots, one grant for a new player and zero for an owner. Both price proposals leave the catalog untouched. Capture the available and already-owned Test bench views on X11 and Wayland. These scenarios exercise local simulation only.

This is the Linux handoff for the **current source**, separate from the [earlier Debian runs](LINUX-PROOF.md). Use a clean, short path and one normal, unprivileged x86-64 desktop user. The instructions need no running game, UEFN, Wine, real credentials or installed UTM. The acceptance checks use temporary profiles and virtual displays. Do not change the browser sandbox or run the app as root.

For release review retain both build trees. Run the nine phases on the first, build from a new extraction on the second and compare with `python3 -B next/tests/compare_builds.py FIRST/next/target SECOND/next/target --delivery`. Save its JSON separately. Run the [customer package readback](../scripts/utm5-release/MANUAL-CHECKS.md) with both sets of outputs. It checks byte identity again for the different customer archive layout and launches that layout directly. Record the first failing phase and any fixes separately. A changed test source needs its own pin.

The saved-check X11 driver incorporates the two timing fixes and AT-SPI interface lookup tested with 377770e6. The build phase uses `release_build.py` to keep diagnostic paths independent of the workspace. Both binaries now need matching private input receipts from this extraction. Keep the CLI and Studio builds together and do not reuse a target directory from an older pin. See [native rebuild checks](REPRODUCIBILITY.md) for an optional second build under another path. Keep independent confirmation separate from the functional acceptance run.

## Environment

- Existing GNU/Linux x86-64 with Rust 1.101.0 including the local standard library copyright files, Python 3.11+, pkg-config, a system C/C++ toolchain, binutils, tar, xz and coreutils. Use Cargo's ordinary registry archive cache. A source replacement without the original crate archives cannot satisfy the offline notice check.
- GTK 3, WebKitGTK 4.1, matching JavaScriptCore 4.1, Soup 3 development and runtime files, desktop fonts and distribution-provided WebKit subprocesses. Debian development packages include `libgtk-3-dev libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libsoup-3.0-dev`. See [runtime mapping](studio/distribution/README.md) for Debian and Arch/CachyOS. The proof target is Debian 13.7. Do not infer another distro from this result.
- For the desktop tests use existing `dbus-run-session`, Xvfb, xauth, Weston, desktop-file-utils, gio, xdotool, ImageMagick `import`, AT-SPI 2 and a Python interpreter providing `gi.repository.Atspi`. For the synthetic HTTP tests use the existing system curl. `cargo tree`, `rustc --print sysroot` and Python must use the same toolchain and user as the build.
- The packaging tests check local archives. Do not fetch an older UTM release or run its updater. Start from the checked ZIP, never an old build directory. Avoid setting `CARGO_TARGET_DIR`, `DOCS_RS` or `PYTHONOPTIMIZE`. Keep a single build job and the default WebKit sandbox.

## Build once, then exercise those files

Check the archive SHA-256 supplied by the coordinator before extracting. From the extracted root run the following. The optional dependency fetch is the only build step that may require network access. Omit it when the cache is complete. Cargo may need a locked fetch for the three manifests if the environment has not retained that cache.

```sh
sha256sum --check --quiet SHA256SUMS
cd next
export CARGO_BUILD_JOBS=1
rustc -vV
pkg-config --modversion gtk+-3.0 webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0
# Optional. Leave CACHE_FILL unset for a ready offline runner.
if [ "${CACHE_FILL:-}" = authorized ]; then
  for m in Cargo.toml desktop/Cargo.toml studio/Cargo.toml; do
    cargo fetch --locked --target x86_64-unknown-linux-gnu --manifest-path "$m" || exit 1
  done
fi
export CARGO_NET_OFFLINE=true
sh tests/linux_release.sh build
sh tests/linux_release.sh x11
sh tests/linux_release.sh wayland
sh tests/linux_release.sh release-x11
sh tests/linux_release.sh release-wayland
sh tests/linux_release.sh measure-x11
# Additional restart check on the relocated package in a fresh virtual X11 display
sh tests/linux_release.sh interruption-x11
# New saved-check exercise on the same release, in another isolated display
sh tests/linux_release.sh saved-x11
# Grouped Test bench checks on the relocated desktop and its own CLI
sh tests/linux_release.sh matrix-x11
cd ..
sha256sum --check --quiet SHA256SUMS
```

### Additional SDK check with a pre-existing test cache

The portable test suites above require no Node modules. When the isolated host already has Node and `node_modules/@modelcontextprotocol/sdk` 1.32.1 under a reviewed SDK root, use that SDK to start the exact archived CLI. Supply the directory containing `node_modules`. Avoid a network install. Record a skip if the SDK is unavailable. The two standard-library HTTP clients in the `shared` GUI case run independently.

```sh
python3 tests/native_pair.py --stdio-sdk "$SDK_ROOT"
```

Both SDK sessions check the read-only boundary, one-time export, stale proposal and source hash. The normal offline build also checks request framing, exact limits and recovery after a malformed request, BOM and embedded snapshot rejection, original guide manifests and reconstructed compiler notices. `python3 tests/guide_history.py` validates the two fixture inventories separately. Preserve the per-phase logs and report the source pin together with both package digests.

### Reading the evidence

Each phase can run independently after `build`. The display tests refuse an old output directory. Use a clean extraction for a complete repeat. If one display dependency is unavailable, keep the exact error and run the remaining independent checks. Avoid inferring any passed gate from the source or the historical package.

The build phase runs the three Rust suites and portable Python regressions, then assembles and exercises two archives. `target/native-package.json` identifies the application archive. Its root holds `utm`, `utm-desktop`, exact licenses, usage notes, audit reports, lockfiles, `UTM-RELEASE.json` and `SHA256SUMS`. Check the recorded archive and manifest pins independently. The regular native pair omits capture instrumentation. `tests/native_pair.py` exercises the actual CLI, rejection of extra and linked files, content and pin failures, staging twice, selection and stale heads. It launches the verified staged CLI for a version check, deliberately corrupts a staged document and rolls the initial selection back while keeping the original and damaged bytes separate.

`target/linux-desktop-package.json` identifies a second, user-facing tar.xz with one top-level directory. At its root are `utm-studio`, `user-install.py`, the current ticket icon, README and an outer integrity list. `native/` contains the first archive’s **unchanged extracted payload**. The shell launches `native/utm-desktop`. A CLI user can call `native/utm`. Offer `native/UTM-RELEASE.json` and its independent pin to UTM’s offline updater. The portable menu installer remains a distinct, optional action. Its entry binds the original outer checksum digest. The tests check relocation with spaces, refusal on tampering, collisions, symlinks and hard links, entry replacement, install, uninstall and unrelated state preservation. There is no registration outside the temporary HOME.

`x11` and `wayland` run the feature-gated test application on the actual platform. Each runs 32 interaction modes (64 total). The themefailure fixture forces the local settings write to fail in a throwaway profile. Require immediate preview and restoration of the previous theme. The original 18 now also exercise warning review, the per-catalog compile switch and a tagged 4.6.1 JSON preset. Eight additional cases use regular and compact windows for local drafts, region search, agent guides and five opt-in offer templates. The artwork cases now load a byte-matched 4.6.1 PNG cache with a sibling fallback. They exercise refresh, local override, removal and storefront restoration, then hash all four original files. Preserve the same target, the native package flag and the controlled profile when diagnosing a failure. They use the real packaged payload in Settings through `--native`, including wrong-pin rejection, cancelled review, explicit staging, selection and rollback. First-selection rollback clears the choice. The Rust suite separately covers a skipped-version switch, a damaged current copy and return to the previous verified slot using controlled executable headers. Do not claim an upgrade between two published Linux builds. The release phases run the relocated, uninstrumented application via the menu or compositor. Timing uses a separate three-profile run. Preserve the method and its limitations.

Run `sh tests/linux_release.sh saved-x11` separately after the build to check the uninstrumented relocated GUI with AT-SPI. This new check uses the existing Xvfb and DBus dependencies, starts a fresh temporary home, exercises a saved result through two restarts, changes the price in the GUI, reviews a repair from 700 to 750 V-Bucks, returns to the price editor, reviews again, cancels, checks both undo actions and replays the same set with the packaged CLI. Each owned process receives SIGTERM after the observed result. Keep `target/saved-x11-*/results.json` and the six images. The earlier driver passed on 377770e6 and 7f765e42. The additional batch review steps need separate native confirmation. Do not count a missing AT-SPI provider as success.

Run `sh tests/linux_release.sh matrix-x11` in a separate temporary profile after the build. The AT-SPI driver opens the three-page Alpine Provisions fixture in the relocated release. Cancel a review without saving, add both successful purchases and cancellations for the first twelve listings, reopen, search for `provision_12`, replay the successful result, undo the group and verify an empty set after another restart. The CLI in the same package must reproduce the 24 saved expectations and identify exactly two differences after a test price increases by 50 V-Bucks. Cancellation changes the displayed price only. The source fixture and package must stay unchanged. Keep `target/matrix-x11-*/results.json` and all seven images. This additional driver has not run on native Linux yet.

The extra `interruption-x11` phase uses AT-SPI, xdotool and ImageMagick inside Xvfb only. It runs the relocated uninstrumented binary, verifies its hash, terminates its own isolated process after writing a synthetic draft, performs five immediate relaunches, reviews the saved copy, restores and undoes the edit and verifies descriptor and managed Verse hashes. Repeat this one phase three times for the earlier fifteen-restart coverage. Keep the process isolated from any real desktop. The test leaves separate evidence under `target/interruption-*`.

## Changes to verify in this source

- Recheck ten tagged generator outputs with `tests/tagged_matrix.py`. This includes raw JSON without preset settings, stable identities, custom files, fill-to-max markers, both storefront bindings and a parse/regenerate pass. The built-in fixture hashes require no Node tools.
- For `matrixpages` and `matrixpagescompact` on both backends, verify the 25-listing fixture. Require 238 cases, 13 optional consumption failures, three filtered results across pages, 63 reviewed additions, 64 after retaining a duplicate, then 63 on undo. Retain all five views including keyboard navigation of saved results and the unchanged source check. The three lab modes include dark and light matrix captures, cancel and confirm for 18 checks and single-step undo. The two authorized HTTP clients must replay three selected cases at the same visible revision.
- For `saved` and `savedcompact` on both backends, retain fifteen views each. Record and export an example check, cancel and then approve the import, compare three checks, navigate through Validation, expand the projected result, distinguish existing and restored failures, filter a mixed set, cancel the projected batch, verify a runtime price of 800 stays independent of the catalog fallback, change 750 to 700, accept one expected result, undo it and undo the price. Replaying an All Offers check with no age, country or platform must preserve those inputs. The shared HTTP client also compares a check at the visible revision, including the proposed price. In both price review modes, verify the invalid selection, corrected warning, hidden selections, fresh confirmation after **Back to prices**, keyboard focus on the heading and a single undo.
- Check the new resume suggestion and dialog actions in both drafts modes, and the tagged legacy quantity control, conversion to fixed and one-step undo in both incoming modes. Windows-specific startup fault tests run separately.

- The shared session test starts an ephemeral listener only after a synthetic project opens. Two standard-library HTTP clients consume the scoped and legacy snippets read from the GUI. The latter must match the tagged 4.6.1 formatter result after substituting the port. Compare one authorized template edit to the visible draft, refuse foreign or stale requests and unapproved saving, then undo. Do not disable the sandbox or point the test at an existing listener.
- Check the new guide fixture against both original manifests. Exercise the guide update and restoration workflow in the empty test HOME only. The portable fixture replays the exact previous bytes, without running either historical installer on Linux.
- Compare all four Cargo.lock digests. The CLI, desktop library and Studio use three builds. The fourth lock is for the historical GTK experiment. Do not ship that prototype.
- The offline Rust suites on the Windows side include new restart, stale source, damaged draft, retirement, legacy preset, warning and compile preference tests. The test count may vary by platform. Run the entire build phase. It now includes a disposable-home agent guide exercise and `tests/tagged_preset.py` against the stored 4.6.1 export and generated Verse. No TS build, Node, SDK, network or real client is needed for these checks.
- In `drafts` and `draftscompact`, verify deliberate local saves, the opt-in rolling copy, compare, reload, restore, undo, cancel removal, confirmed removal and opening a separate unbound copy. Project files stay unchanged. For an interruption test on Linux, stop only the child launched from the extracted release with a dedicated temporary HOME and XDG state, after a changed offer has been applied and the automatic copy reached disk. Relaunch using the same state and descriptor. Expect original saved Verse first. Restore only after reviewing the diff. Undo and verify both original SHA-256 values. Report process interruption separately from the in-window reload.
- `regions` exercises country lookup, keyboard selection, restrictions and a blocked local preview. `guides` uses isolated client folders. Do not attach a live editor or credentials. The acceptance-only WebKit animation, SVG and diagnostic timing checks from the previous run are included.
- Record the exact archive hash for every phase. If a driver-only fix is necessary, retain a separate patch and both release binary hashes. Avoid changing production code to pass a driver assertion.

## Report

Keep the full source hash, four lockfile hashes, compiler/OS/library versions, required and weak GLIBC references, tests, failures, screenshots, package sizes and their two SHA-256 pairs. Inspect the app after install, compare the actual process executable to the installed `native/utm-desktop` and confirm the temporary desktop entry disappears while state survives. Return the two private receipts, matching tarballs and any necessary source-only fixes. Keep project URLs, temporary profiles, caches and capabilities out of distributable evidence. The earlier Cloud result, Windows timing, physical display, real Wine-hosted UEFN and registered Windows upgrade are all separate gates.
