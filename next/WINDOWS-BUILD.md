# Windows x64 private build and verification

Run from `next` on an existing Windows desktop. Use an ordinary interactive account, a short clean checkout or verified source extraction and an isolated test directory. No editor, real project, existing UTM profile, account change, admin rights or public feed should be involved. Keep other engine work independent.

For a clean comparison use [two independent builds](REPRODUCIBILITY.md). The Build phase calls `release_build.py` before packaging. Ordinary development builds do not include the distribution path policy.

## Inputs

- In the Windows build environment, prepare the [pefile](https://pypi.org/project/pefile/2024.8.26/) wheel with `python -m pip install --only-binary=:all: --no-deps --require-hashes -r windows-checks.txt`. For an offline build add `--no-index --find-links <wheel-directory>`. The packaging and migration checks read the regular and delay-load import tables. Customers need neither Python nor this build tool.
- PowerShell 7.4 or later, Python 3.11+ with assertions enabled, Rust 1.101.0 and a complete locked Cargo cache with the original crates and local Rust library copyright files. Use the same compiler for Rust, Cargo, audit and packaging. Leave `DOCS_RS`, `CARGO_BUILD_TARGET`, `CARGO_TARGET_DIR` and `PYTHONOPTIMIZE` unset.
- Windows SDK `rc.exe` or `UTM_RC` and the matching linker tools. The tested GNU target uses x86-64 MinGW-w64 UCRT and the Framework64 COFF converter `cvtres.exe`, overridable by `UTM_CVTRES`. The MSVC target consumes `.res` directly. Keep build trees for different targets separate.
- Windows WebView2 runtime and an interactive desktop for Studio checks. The GNU script checks Microsoft's Authenticode status and the x64 loader in `webview2-com-sys 0.39.1` against SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`. MSVC links its loader. No browser, Electron or Node runtime travels in the native package.
- Optional SDK checks need Node and a previously prepared directory containing `node_modules/@modelcontextprotocol/sdk` version 1.32.1, from the 4.6.1 lock. The private setup test needs the reviewed NSIS v3.04 compiler with SHA-256 `f2b2b7726ac0d4e720dff52bfca11a5518d550fc75ed34a48dc47921527293f0`. Neither is a product dependency.

## Verify and build

For a source archive, verify its separately supplied digest and `SHA256SUMS` in the extraction root first. The fourth Cargo lock belongs to the earlier GTK experiment. It is preserved for review and excluded from the product build. When a cache fill is authorized and required, run `cargo fetch --locked --target x86_64-pc-windows-gnu --manifest-path PATH` for `Cargo.toml`, `desktop/Cargo.toml` and `studio/Cargo.toml`. Substitute the correct host target if using MSVC.

```powershell
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Build
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Studio
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Sdk -SdkRoot $SdkRoot
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Matrix
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Interruption
pwsh -NoProfile -File tests/windows_release.ps1 -Phase PrivateSetup -MakeNsis $MakeNsis
```

Supply absolute paths for the last two external tools. Check each exit code before relying on its receipts. The runner limits Cargo to one job and pauses for low memory or storage. Build performs the Rust and Python regressions, packages a private ZIP with the checked dependency reports and reconstructs the exact Rust copyright source from the deduplicated HTML. Review the generated `target/native-package.json`, archive and manifest hashes.

After an interruption following successful Rust tests, use `-Phase Package` with the same untouched Rust and Studio inputs. It still runs the build guards, produces both fresh executables, runs the CLI regressions and exercises the resulting ZIP. If the source changed, begin with `-Phase Build`. Neither path permits pairing the remaining half of an interrupted build with a stale component.

If the `webview2-com-sys` build reports a missing loader during the copy to Cargo's output directory, check the **source** path in its build log. Version 0.39.1 copies three files for each of arm64, x64 and x86 before choosing the link target. An x64 DLL alone cannot complete this step. In an isolated build cache, verify the original `.crate` SHA-256 against `studio/Cargo.lock`, retain the incomplete unpacked crate separately, then let Cargo expand the verified archive with `cargo metadata --locked --offline --filter-platform x86_64-pc-windows-gnu --format-version 1 --manifest-path studio/Cargo.toml` for the GNU build. Keep the loader hash and Microsoft publisher checks enabled. Use a fresh build cache if the archive is missing or differs.

The custom-file SDK test uses the exact 6,263 bytes from `shared/projectBackups.ts` at `6f5d504dcd8bba5c438b82d014b314b11f49ae01`. `python tests/tagged_backup.py --verify` checks the fixture without Git or Node. In the original checkout, `--compare-tag` also verifies it against the commit. Only the SDK check runs that code and only in a marked throwaway profile. The fixture stays out of the application package.

| Check | Executable and evidence |
| --- | --- |
| Studio | Dedicated acceptance build. Shared modes including the two-client draft plus Windows focus, scale, contrast, missing startup messages, one retry and diagnosis. Captures and logs use a unique label under `studio/target`. |
| Sdk | First run `node tests/bridge_receipts.cjs` and `node tests/legacy_config.cjs` to check the retained Windows host. The extracted release CLI over stdio, then the uninstrumented extracted Studio over both MCP routes with UI Automation. Five disposable project scenarios cover the old configuration, missing and empty targets, approval, migration, refusal and custom filenames. |
| Matrix | Exercise an unmodified extracted GUI across three launches on a disposable 25-listing catalog. Cancel a group, approve 24 checks, compare the exact suite with the packaged CLI, test two changed expectations, search, replay, undo and verify persistence. Keep seven captures with the digest receipt. |
| Interruption | The extracted CLI and GUI first share a saved check across three launches. Confirm comparison, the projected repair, Back to prices, cancellation, approved expectation, independent undos, identical source and CLI exit 0/1. Then interrupt only the spawned app after an automatic draft lands. Restart, compare saved and local state, restore, undo and verify the source hash. One normal and three rapid runs with distinct capture sets. A preview is accepted only after a visible transition, two stable samples and accessible control verification. Keep any failed attempt and give a repeated run another iteration number. Preserve logs per run. |
| PrivateSetup | Native NSIS install and removal under a temporary profile. Inspect the shortcut and directly launch its verified target. Registration, production shortcuts and real 4.x replacement remain excluded. |

To rerun a subset from PowerShell, use `./tests/windows_release.ps1 -Phase Studio -Modes templates,templatescompact,shared -Label fresh-label`. For just the portable SDK checks use `python tests/native_pair.py --stdio-sdk $SdkRoot`. The source-only package carries captured guide files and the 4.6.1 config shape. A separate authorized full checkout with the actual tag can run `python tests/parity_inventory.py --tagged` and the optional historical reference comparisons.

## Test bench only

The focused checks include the 64-check limit, keyboard selection, the shared agent revision, contrast, zoom and local preference rollback. The `themefailure` case blocks a settings replacement only inside its disposable root. For a targeted Windows run from this source, use a new label and the same locked SDK and Cargo environment. The offline PNG decoder requires Pillow in the reviewer environment. These focused results stay separate from the full Studio release receipt.

```powershell
$modes = @(python tests/studio_modes.py windows-bench)
if ($LASTEXITCODE -or !$modes.Count) { throw 'No Test bench inventory' }
./tests/windows_release.ps1 -Phase Studio -Modes $modes -Label bench-review
python tests/check_studio_windows.py bench-review --bench
if ($LASTEXITCODE) { throw 'Inspect the Test bench evidence' }
```

Use [Linux checks](LINUX-RUN.md) for native Debian testing. [Migration tests](MIGRATION-TESTS.md) distinguish the two real legacy updater mechanisms and [release gates](PARITY.md) separate rehearsals from a registered upgrade. Never run a retained-host installer against an existing user profile.
