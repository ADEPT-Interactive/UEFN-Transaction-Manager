# UTM 5 verification index

The [Debian e85a5654 result](LINUX-PROOF.md) covers a private build of 5.0.0 and records the three original driver failures and corrected reruns. A Windows ZIP from a previous source, including `d37fbd11cae333d7` or `aac39774b2bee2ec`, cannot qualify a successor. See [the reproducibility procedure](REPRODUCIBILITY.md) and [scoped ledger](PARITY.md). Keep the registered Windows installer, editor, Wine and public updater gates separate.

**Private development, 31 December 2026.** The supported public release is [4.6.1](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1) at `6f5d504dcd8bba5c438b82d014b314b11f49ae01`. A result belongs to the binary, fixture and environment named by its receipt. Run the checks again for any candidate that will be promoted.

## Match each claim to its evidence

| Question | How to check | Boundary |
| --- | --- | --- |
| Are the renderer entry points distinct? | [Build guard](studio/renderer_names.rs), [negative test](studio/tests/renderer.rs), [window interactions](studio/src/acceptance.js) and [image checks](tests/check_studio_windows.py). | Prevent same-name page functions hiding another page. Exercise Validation and Saved checks in the same process on both layouts. |
| Is every 4.6.1 area accounted for? | [Source inventory](LEGACY-COVERAGE.md) and `python tests/parity_inventory.py`. A full checkout also supports `--tagged`. | Maps 255 paths, 28 MCP tools, nine manifests, 15 IPC commands and 32 internal HTTP handlers. Mapping alone proves no runtime behavior. |
| Are existing identifiers and generated Verse preserved? | [Generator comparisons](tests/tagged_matrix.py), [preset](tests/tagged_preset.py), [adoption](tests/tagged_adoption.py) and [validation](tests/tagged_validation.py). | Ten exact generator cases plus the exported preset, legacy dynamic options and round trips. No customer project or publication. |
| Does a real agent see the same edit? | [Project HTTP](AGENTS-HTTP.md), [two-client check](tests/shared_session.py), [stdio SDK](tests/stdio-client.mjs) and [extracted package](tests/native_pair.py). | HTTP shares the displayed draft. Stdio reads a specific file and may export one reviewed proposal. |
| Do saved scenarios still match? | [Portable checks](QA.md), [CLI](tests/agent.py), [saved result tests](src/lab/tests.rs) and [package restart](tests/packaged_checks.py). | Compare synthetic results across a local draft and agent sessions. No real payments, accounts or editor calls. |
| Can interrupted work be recovered? | [Windows](tests/packaged_recovery.py), [Linux](tests/linux_interruption.py), [sync](tests/sync.py), [recovery](tests/recovery.py) and [snapshot checks](tests/offline.py). | Only disposable data. Verify the saved source opens first, compare, restore and undo, then compare source hashes. |
| Can Windows customers upgrade? | [Channel design](LEGACY-BRIDGE.md), [legacy exercises](MIGRATION-TESTS.md), [native setup](tests/windows_install.py). | Private loopback and file-only paths leave the registry untouched. Full registered upgrade, shortcuts, reboot and rollback need an isolated Windows profile. |
| Can Linux users install and update? | [Pinned Debian results](LINUX-PROOF.md), [distribution checks](studio/distribution/README.md), [manual choice](OFFLINE-UPDATES.md). | e85a5654 reproduced both private archives on Debian 13.7. Virtual display checks passed after test-driver corrections. The separate customer menu layout still requires its own installation and removal proof. |
| Does the editor compile? | [Prior native Windows live runs](LIVE.md), [offline replay](tests/replay.py) and [Wine adapter](src/wine/session.rs). | Prior Windows sessions covered reconnect, compile, errors, initial save and textures. Later GUI and adapter changes need final live verification. Wine has no live proof. |
| How big and fast is it? | [Matched Windows measurements](BENCHMARKS.md), [Linux receipts](LINUX-PROOF.md), [dependencies](DEPENDENCIES.md). | Include browser subprocesses and startup work. Compare like environments only. Fresh-profile and repeat measurements are separate. |

## Private delivery integrity

See [the rebuild procedure](REPRODUCIBILITY.md) and [the binary guard](tests/build_paths.py). Original 5037cb65 binaries contain private build paths and timestamps. Keep those results as private regression evidence only. A native package is eligible for review only after comparing paths, dependency features, lockfiles, program and container bytes for the named toolchain. Passing the byte comparison alone does not approve an upgrade.

Windows source `7f765e42` reproduced the 2,214,165-byte native ZIP and 1,639,687-byte file-only setup across drives. Its desktop passed 38 test modes, 382 renderer receipts and 290 decoded captures, plus separate release tests. Six old-client paths and all 15 download checks passed with the [documented scope](MIGRATION-TESTS.md#six-archived-starting-layouts-on-the-remapped-build). This proof predates the follow-up fix for superseded desktop proposals and the expanded review workflow.

## Reproduction

Use [Windows](WINDOWS-BUILD.md) or [Linux](LINUX-RUN.md) commands from a verified source extraction. Record the source SHA-256, exact compiler, operating system and runtime versions, binary hashes and package manifest. Keep acceptance-instrumented captures separate from uninstrumented release checks. Save logs, failure evidence, the measured process tree and restoration hashes without personal data.

The source pin excludes compiled applications, temporary profiles, captures, the film and private review receipts. Have the coordinator compare the separately retained receipts with the relevant source digest. Follow the [workflow checklist](PRODUCT.md) and [release gates](PARITY.md) before any public action. No current test grants publication or creates a real transaction.
