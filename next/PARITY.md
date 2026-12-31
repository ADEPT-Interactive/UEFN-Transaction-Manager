# Native replacement acceptance ledger

The [full implementation map](LEGACY-COVERAGE.md) links the exact 4.6.1 tree, client operations and transport surfaces to their native destinations. The [machine-readable inventory](tests/legacy-inventory.json) pins 255 blob IDs, 28 MCP tools, nine permission manifests, 15 desktop calls and 32 HTTP handlers. Recheck with `python tests/parity_inventory.py --tagged` in the full repository or without `--tagged` in an isolated source archive. A mapped file is an audit entry. A checked line below records only the environment and scope described.

**Release remains on hold.** Keep both existing update channels on the stable client. Rerun each version-sensitive scenario with the exact build proposed for promotion, including installation, rollback and acceptance on supported systems.

- [x] Byte equality against static, dynamic and storefront sample generators
- [x] Offline TCP framing, timeouts and identity state fixtures
- [x] Genuine 4.6.1 archived payload accepted by both old verifiers
- [x] Fresh-process snapshot comparisons and twelve injected failures
- [x] Windows 44.10 Workflow listener discovery and GUI compile, restart and manual reconnect on original unpublished island
- [x] Rust-generated file exactly matches the 4.6.1 managed file used in the test
- [x] Offline sync, backup, guarded replay and rollback on three samples and a real UEFN source
- [x] Live changed source reloaded in the existing desktop and compiled cleanly
- [x] Real error count and recovery compile
- [x] Two-lane offline staging, independent reopen, conflict refusal and recovery
- [x] MCP export limited to a preselected new file and fresh proposal
- [x] Descriptor and editor-owned Workflow listener checks, manual reconnection in the older live build and bounded reconnect tests with deterministic events. UTM never handles Epic account credentials.
- [ ] Final Windows packaged app with a real editor session, missed connection, automatic retries and manual recovery
- [ ] Published island compatibility and generated asset validation
- [x] Windows WebView2 keyboard flow, focus restoration, forced colors, reduced motion, 150% renderer scale, compact and standard resizing
- [ ] Screen reader operation, physical mixed-DPI transitions and system high contrast on real Windows displays
- [x] [Debian 13.7](LINUX-PROOF.md) virtual Wayland and X11 GUI, per-user menu, package staging, launch, rollback and runtime cost at the named pins
- [x] Independent Debian 13.7 builds for [e85a5654](LINUX-PROOF.md). Both private packages were reproducible. The initial nine phases included three driver failures. Corrections passed against unchanged binaries.
- [ ] Clean final customer delivery with corrected drivers, real display/input, screen reader interaction and portal access on supported systems including CachyOS/KDE. Automated AT-SPI use on a virtual display is recorded separately.
- [ ] Wine prefix, process ownership and live editor acceptance
- [ ] Installed upgrade skipping releases, shortcuts, uninstall, recovery and publisher rejection
- [ ] Portable bridge skipping releases, crash recovery and independent user acceptance
- [x] [Twelve matched Windows GUI launches](BENCHMARKS.md) with fresh and reused profiles, working sets, private bytes and CPU. Shared machine with warm OS caches. Keep the fresh-profile tie and repeat-launch improvement together.
- [ ] Reproducible native packages, dependency review, security review and owner signoff


## Additional scoped evidence

The Summit Isles review followed the archived 0b4eb0c0 packages. Commits `d1cef611`, `10078b90` and `f251a1a7` introduced the successor workflow. The private 5.0.0 candidate at `eb95ddbb` includes the original 4.6.1 source fixes. The [Debian run](LINUX-PROOF.md) confirmed 16 CLI/stdio ownership matches. The earlier Windows upgrades only cover their corresponding package hashes.

An offline test using the 4.6.1 locked JavaScript updater 6.8.9, a Node request adapter and 663 bytes of inert data passed for the starting versions 4.6.1, 4.6.0 and 4.3.2. It exercised checksum rejection, missing blockmaps, full download, cache reuse, corruption recovery, the pending file identity and the per-user flag. The installed application, NSIS, registry and actual Windows shortcuts are separate tests.

In a separate negative test the same locked updater received a refusal from a test-only verifier on a fictional provider and returned `ERR_UPDATER_INVALID_SIGNATURE`. It emitted zero download-ready events and retained no pending installer. The 742-byte local receipt has SHA-256 `a85f63e3fb83b4b591b3fa7013f87523a96a1f84625dd53bf95495404838d6eb`. Windows signature checking was not exercised. No historical publisher setting was changed.

- [x] Windows legacy HTTP configuration and two SDK 1.32.1 clients with a single GUI draft, revision checks, undo and separately approved save. See AGENTS-HTTP.md.
- [x] Empty managed catalog CRUD across entitlement, alternate, bundle and storefront, ordered membership, retired keys, patch preview and approved save.
- [x] Static, dynamic and focused storefront integration signatures checked against the generated fixture declarations.
- [x] 23 parity report cases compared with the 4.6.1 validator for validity, confirmation and warning counts. No existing-project mutation authority.
- [x] 4.6.0 and 4.6.1 accepted a complete private transitional ZIP via loopback. Tagged 4.6.1 helper replaced a disposable tree and relaunched the retained host.
- [x] Native window proof, export and recovery against a real 4.6.1 renderer with a disposable project, both portable and extracted installed payloads.
- [x] Interactive flag settings, disclosure guard, platform, age, country and undo on Windows. Compact layout exercised with the native resize API.
- [x] Real UI Automation on the normal private compatibility host. Per-user DPAPI, approval, a second native launch, revocation, stay in 4.x and exact recovery passed in both layouts. The second layout is an extracted NSIS payload under a temporary folder.
- [x] Legacy electron-updater 6.8.9 private download with a loopback HTTP adapter. Missing file, bad checksum, configured publisher rejection and downgrade checks passed.
- [ ] Registered install and uninstall, current-user shortcut migration, update after reboot and crash recovery in an isolated Windows profile.
- [x] Local player previews, audit, simulated lifecycle, test matrix, draft review and batch edit from the December 28 owner review. See PRODUCT.md and QA.md.
- [x] Windows UEFN 44.10 live project check, real Texture2D adoption, first-file approval and compile. Wrong project, mount, class, missing source and collision denied. See LIVE.md.
- [x] All 28 legacy HTTP names plus local QA, change review and diagnostics on the earlier packaged pair. The current server also previews the five starting templates. All nine manifests matched the tag. Four Windows SDK cases include a pending human edit, partial migration approval and recovery. See AGENTS-HTTP.md.
- [x] 4.6.1 synthetic existing-project adoption fixture. 10 identity records matched tagged results, including generated paths and 6 retired keys. 98,146 generated bytes matched.
- [ ] Full external migration and native icon workflow in the final desktop need separate real editor evidence. Prior live desktop results predate the nine-manifest permission changes.
- [x] Private installed-payload review followed by editable project, undo, interrupted-launch refusal and rollback. No registration or production routing. The tagged portable helper also reached the editable project and recovered both documents.
- [ ] Repeat interactive Settings import and asynchronous dispatch against live UEFN after a fresh handoff. Confirm thumbnail, alpha, resizing and reimport behavior.

## Test bench after 45b0699a

- [x] Replay a matrix case without replacing the working player, inventory, input price, listing, route or event history. Make loading a fixture explicit. Keep unapplied runtime inputs until the creator makes a choice.
- [x] Navigate a paged result set, search by identifier, isolate blocked cases and inspect the exact trace. Validate the 25-listing, 238-case fixture including auto-consumption.
- [x] Rebuild selected expectations under the current revision in Rust. Review and add them as one reversible edit, preserving prior failures. Search saved results and inspect expected inputs, inventory and events.
- [x] Share the new `record_matrix` request across the CLI, stdio and project HTTP without adding a new permission or project write.
- [x] The private Windows package `aac39774b2bee2ec` passed three uninstrumented launches. Cancel left no set, approval saved 24 checks, a second launch found both cases by Verse key, replayed one and undid the group, and a third launch verified the empty set. The packaged CLI reproduced all 24 results and identified both differences after a 50 V-Buck price edit. The catalog and 33 application files stayed unchanged. The single-check workflow passed separately on an unchanged retry after one UI Automation invocation focused Test bench without leaving Offers. The cause of that initial missed navigation remains unconfirmed.
- [x] The distinct instrumented Test bench selection passed 20 Windows modes with 232 renderer receipts, 170 complete captures and two expected validation messages. This includes multi-page selection, two project clients, compact layout, keyboard input, emulated forced colors and the failed preference write. Full release and physical display checks remain separate.
- [ ] Verify the new source on native Linux. The earlier Debian proof applies only to its frozen source.

## Subsequent implementation and regression targets

- [x] Open a 4.6.1 exported preset and generate byte-identical Verse with the original custom target. The ten [generator comparisons](tests/tagged_matrix.py) cover default and custom targets with and without storefront binding, dynamic quantities and prices, existing public identities, examples and all opt-in preset definitions.
- [x] Preserve a tagged legacy `dynamicRemaining` bundle that also has an empty `dynamicOffer` object. Switching to fixed quantities removes the legacy marker. Undo restores its original form. Conflicting runtime modes fail validation.
- [x] Read legacy project PNGs only within the selected Content directory, with the hidden cache taking precedence over sibling PNGs. Refresh, apply and remove a personal override. Verify the original project hashes in [the historical writer regression](tests/tagged_icons.py) and desktop cases.
- [x] Five optional starter offers, protected terms, real trigger settings and one-step membership undo. Desktop standard and compact checks use the same [Rust planner](src/templates.rs) as CLI and stdio. Neither a placeholder nor a local PNG proves a real project Texture2D.
- [x] Explicit project CLI for discover, status and compile. Require the selected descriptor and recheck the editor identity. [Offline Workflow replay](tests/replay.py) exercises denial paths. No third editor session.
- [x] [Local recovery](studio/src/work_copies.rs) keeps copies bound to the source fingerprint, separates stale work from the live project and checks the active copy after sync. The [interruption test](tests/packaged_recovery.py) terminates only the isolated child after the opt-in copy is on disk.
- [x] The guide installer protects client customizations. [Historical bytes](tests/guide-history.json) cover the tagged installer and an earlier native package. [Tests](tests/skill.py) check previous-version recovery, interrupted activation, retained 4.x backup, stale review and rollback in all three supported client layouts.
- [ ] Final signed or explicitly approved unsigned package review, exact stable metadata and publisher behavior, retained-host recovery on both lanes, side-by-side user acceptance and version-skip coverage in a disposable registered profile.
- [ ] Live Wine path, process, port, asset, save, compile, restart and wrong-project denials with an authorized unofficial environment. Native Linux work and mock prefix checks are separate evidence.
- [ ] Final acceptance with the new package, established public Verse identities, real editor import/reimport, explicit save and restore. Do not publish a test island or initiate any real transaction.

## Record for the new source handoff

- [x] Reconcile the 27bc70b2 Linux test-only restart harness. Its Debian evidence stays with that pin, which did not include a real historical 4.x guide fixture.
- [x] Verify both historical guide manifests, the original 4.6.1 fixed HTTP configuration, two-client shared editing, template price and disclosure mapping, custom managed targets, the tagged dynamic fill offer and the blank-start retry path.
- [x] Test CLI help as text and JSON, protocol negotiation, 8 MiB input boundaries, omitted optional arguments, and two 1.32.1 SDK stdio sessions launched from a genuine extracted Windows ZIP. A one-file proposal must be current and cannot be replayed.
- [x] Refuse nested snapshots including BOM and managed-manifest wrappers. Preserve original input bytes and recognize BOM settings. Reopen a valid snapshot and compare the catalog before rollback.
- [x] Restore the compiler's original 2,599,602-byte HTML copyright notice from the offline index and verify its SHA-256. Recheck the Windows GNU, MSVC and Linux dependency receipts.
- [x] Independent [Debian run](LINUX-PROOF.md) for 03abd2e4 passed all seven phases. Its 305 files predate explicit cancellation receipts and saved checks.
- [x] Local regression suites in Rust, Studio, CLI and both agent transports. Compare the applied draft, accept a single changed result, undo, cancel import, recheck reviewed bytes and preserve missing player attributes on replay.
- [x] First Windows saved-check rehearsal across three normal launches, plus comparison with the extracted CLI. The same build failed the validation-page test. A duplicate renderer name masked the page. Added a build-time check which failed against the broken tree and a regression switching views in one window.
- [x] Saved-check impact on bulk edits and proposals. Distinguish a runtime price from its fallback, restrict projected edits to memory, invalidate stale proposals after another window changes expectations and exclude check labels from copied reviews.
- [x] Corrected Windows 5037cb65 private pair passed 38 modes, two retained 4.x channel exercises and three normal saved-check launches. [Debian 377770e6](LINUX-PROOF.md) passed 58 virtual-display cases and three saved-check launches after the verified driver-only adjustment. Keep the former binaries private because they include builder paths.
- [x] Reproduced the native ZIP and unregistered file-only NSIS across two clean output trees and the ordinary Windows build on a second drive. The isolated source trials used the same GNU toolchain. The package SHA-256 starts `d37fbd11cae333d7` and the private setup starts `d2a101bc9ea8746f`. The desktop and CLI path scans found no builder references. See [rebuild procedure](REPRODUCIBILITY.md).
- [x] Three release saved-check launches, six release resizes, five two-client SDK cases, four forced recoveries and private install, removal and reinstall on this native ZIP. One earlier five-second stdio exit wait failed. The unchanged deadline passed in a fresh extraction on both drives. The earlier delay remains unexplained.
- [x] Verify original downloads of both Windows packages for 4.3.2, 4.6.0 and 4.6.1 against the pinned tags. Check the 12 source versions for changes to the offer rules, app ID and updater inputs. The isolated 4.3.2 profile read its six stored values on three launches and a separate private port saw none.
- [x] All [six private starting layouts](MIGRATION-TESTS.md) reached transfer, consent, interrupted-start detection, incorrect snapshot refusal, revocation and recovery on source 7f765e42. Twelve source decisions and fifteen download cases passed. The installed route used an extracted payload. Windows Studio recorded 382 receipts and 290 decoded screenshots. Clean C and D builds of the native pair and private setup matched.
- [x] [Independent Debian verification](LINUX-PROOF.md) of 7f765e42 passed all eight phases without a patch, including the comparator and 46 identical files across two independent builds. This predates the subsequent changes to proposal confirmation and build provenance.
- [ ] Verify each revised source pin on native Linux. Keep earlier evidence attributed to its own hash. Registration, actual editor work and real account changes remain outside the private rehearsal.

## Review before applying a proposed edit

- [x] Reproduced a stale confirmation at the desktop command boundary. Two previews could share a revision, and confirming the older one applied its replacement. Require a unique proposal in addition to the current draft and saved expectations. Windows regressions cover stale, omitted, switched and consumed proposals and undo.
- [x] On the staged Windows build, inspect all projected saved-check transitions, filter changed and restored scenarios, edit an eight-item selection with its filter preserved, replace it, cancel and undo. A second Enter at the review heading leaves the draft untouched. Confirmed on a compact window. Keep uninstrumented package and native Linux verification separate.
- [x] Windows Studio recorded 392 renderer receipts and 300 decoded captures across all 38 modes. The five expected validation messages matched, including the two intentionally invalid price edits. The 64-case CLI and stdio exercise detected 16 new failures, 16 repairs, 16 existing unavailable results and 16 revised differences despite unchanged totals. An independent CLI run on the changed catalog agreed with all 64 projections.
- [x] For the Windows ZIP `a4bdf8fbf4ba8711`, the CLI, Studio and shared input receipts matched. On the uninstrumented build, verify the proposed repair at 700 → 750, return to the selection, re-review and cancel, then accept and undo the prior result and undo the draft price. Three launches, two restarts, six resizes and unchanged source passed. The file-only installer `443baf2497832c86` passed launch, changed-file retention, removal and reinstall. Registration remains untested.
- [x] The SDK driver twice missed Stop access on the standard case after restoring the file. Checking an enabled and stable navigation control after the restored hash allowed all five scenarios to finish on unchanged binaries. The prompt was already absent on those successful observations. No root cause is inferred from the timing. Both stdio scenarios passed.
- [x] A rapid recovery run verified reopen and undo but its image matched the preceding page. Keep the failed evidence. The added capture guard compares a sample across the original and proposed views and rechecks the accessible Restore draft action and proposed name. It rejected the duplicate and accepted the three genuine transitions offline. Rapid iteration four then passed using this guard with four distinct images, two independent recovery copies, identical project bytes, review, restore and undo.

## Private interrupted update coverage for 45b0699a

- [x] Second clean Windows build reproduced both a4bdf8fbf4ba8711 and 443baf2497832c86. The archived 4.3.2, 4.6.0 and 4.6.1 application checks passed all twelve migration steps. Kept separate consent, cancellation, journal recovery and exact data restoration results.
- [x] Cut short a multipart transfer, preserved the 4.x fatal listeners and observed shutdown. Cut short a full transfer and observed a normal update error. Both paths recovered after restarting in the same disposable profile on all three versions.
- [x] Restrict the private handoff to a separate manifest and payload per channel. Verify portable retry, installer reuse and recovery of an incomplete cache on each archived version. See [interrupted delivery](MIGRATION-TESTS.md#interrupted-delivery-and-permanent-4x-routing).
- [ ] A registered isolated Windows upgrade and rollback, final owner review and explicit authorization remain necessary before promotion. No registered install, production update or editor session is part of these checks.
