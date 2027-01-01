# Linux desktop evidence

## Debian 13.7 · 5.0.0 private candidate e85a5654

The independent Linux worker reported these results on 31 December 2026. The coordinator checked package and receipt metadata. The worker downloaded and compared all 16 retained artifacts. No separate Windows-side package hash check is implied. The private review record retains the artifact references.

The source ZIP at commit `eb95ddbbd5ffebdd3f145607a19954eeb1982601` was 1,320,213 bytes with SHA-256 `e85a5654b10eaefbd40467f9d86b4e1d81be7511e965b9526e7c50e528fb814a`. Its detached manifest was 32,598 bytes with SHA-256 `1560fcfe4c42c62ff7394f5182166837ced16a1ab44ebea2af0b714a2a6539e5`. All 348 entries and four Cargo locks matched. Two independent builds produced byte-identical packages. Each passed 115 Rust and 51 Python tests.

| Private artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Desktop archive | 1,502,860 | `205a4402a52f1bafcff7f30a45d61dee73f4e48ee033392857b4e655db0dae71` |
| Native archive | 1,497,864 | `60456840d1528ee3fd09cb42fa7c963b57f2c013cc991ec75172ba5b42a3353f` |
| Evidence bundle | — | `49f9aeb88cc1fc6a902d2a125fea550a212ce26b90956daba13902f18c4b9eff` |
| Driver-only corrections | — | `3a593ebe316caad337f62ed04e75045f079f558892177c4a22c78a5eb4461930` |

**The original nine-phase run had three driver failures.** The worker corrected the test drivers in isolation and reran the affected cases and grouped restart with the original executables. Across the resulting runs, 64 virtual X11 and Wayland GUI cases passed, with 608 captures and 763 interactions. The worker covered a 238-scenario matrix, the grouped 24-check workflow and 16 matching ownership results through the CLI and stdio. These were local simulations.

The worker measured 1.614 seconds to map a window and 5.550 seconds to first nonblank content. The median for 15 restarts was 1.381 seconds. Proportional memory for the application and its WebKit processes was 463.3 MiB. The compressed archive size excludes system GTK and WebKitGTK. The Windows observer measures a visible offer using a different API and cannot be compared directly.

This evidence covers the private Debian layout only. Recheck the corrected driver from a new pin, the final customer archive and its menu install, upgrade, removal and rollback. Physical CachyOS/KDE, SDK 1.32.1 on this Linux host, and UEFN under Wine remain unverified.

## Matrix predecessor 0b4eb0c0

The preceding private Debian 13.7 source `0b4eb0c0319488d132275f2784019f8d5ca22c47eb3f07f405ef3b1e229cbbe2` produced 48 byte-identical comparison outputs. It passed 115 Rust tests per build and 32 GUI modes on each virtual display after driver corrections. Its 1,500,856-byte desktop archive had digest `b72f1271a17449c92486918f8a75e51272d5f8febcecabd8e2f958671fbe959e`. Its 1,495,996-byte native archive had digest `27704068c397e84012143574ef50f71467298d790c38810a9aeb6ea4aca81c22`. Neither of these packages includes the successor ownership workflow.

## Reproduced delivery and keyboard review · private source 45b0699a

On 29 December 2026 the independent Cloud coordinator closed source `45b0699aaffae800dd2c8841616a335efef4995e21c71e532ca4029c435475b8` on Debian 13.7. 328 inputs and four lockfiles (private receipt) verified in both clean extractions. Both builds passed 109 Rust tests and all 48 compared outputs were byte-identical under the same toolchain. No product source change or retest of this pin is needed.

Each virtual display passed 29 of 29 GUI cases on X11 and Wayland, for 667 receipts and 532 decoded captures in total. An extra Enter kept review dialogs open. The 64-check regression identified 16 new failures and 16 restores and rejected a 65th check. Provenance verified 130 inputs and refused five mixed builds. Xvfb was lost on relaunch five of the initial interruption test. The unchanged retry passed all five launches and restore with undo. Optional diagnostics only are archived as private receipt retained by coordinator. Fresh-profile median time to first nonblank content was 6.781 s and full process-tree PSS was 483.6 MiB including system WebKit.

| Archived result | SHA-256 | Coordinator reference |
| --- | --- | --- |
| Desktop | `607ec6d4029d27f815861199a5fc98354da77bdfb4666db3dcea75d6c6f89c34` | private receipt retained by coordinator |
| Native | `f3244704f302b0912d57fc0fe690ccea4c5963ddc21327928117e5d1726c032a` | private receipt retained by coordinator |
| Evidence | `af05138b7d8d9096f88ae800ccb5798346cef9f8d7229309a781bc1075536b78` | private receipt retained by coordinator |
| Comparator | Reported pass | private receipt retained by coordinator |

This proof applies to that source and environment only. Later Test bench changes need a distinct build. Physical input on CachyOS/KDE, real Wine UEFN, active forced colors, SDK 1.32.1 and the Windows registered installer remain separate acceptance gates.

## Reproducible release build · private source 7f765e42

The coordinator reported a clean independent Debian 13.7 result on December 29, 2026. The source ZIP measured 1,231,002 bytes with SHA-256 `7f765e425f4881585da4378d06b2478f2e5df872397aab66625cd0ceeedef3c4`. Its 327-entry manifest (private receipt) covers four Cargo lockfiles and measures 30,434 bytes with SHA-256 `ff060c036257fcb2e8797a51b2fe68230c6a9a23879ddb3593bd453e2cf82542`. The verifier needed no patch.

Both separate extractions passed all 106 Rust tests under the same fixed toolchain. The eight phases covered 29 GUI modes on each virtual X11 and Wayland display, 646 receipts, 512 decoded captures, three packaged saved-check launches, five immediate relaunches, offline update and menu installation. The delivery comparator passed. Independent comparison found all 46 output files byte-identical. The reported first nonblank content time was 6.997 seconds and proportional memory was 463.3 MiB across the process tree, including the system WebKit processes. These results apply only to that test environment.

| Archived result | SHA-256 | Coordinator reference |
| --- | --- | --- |
| Desktop archive | `fb3335486beb2201857912795911dc143d5d8009ed1b7a90994066f6bf9f0f9a` | private receipt retained by coordinator |
| Native archive | `28515e22d55524f1b373de74f5a1eb35db04b78c60656bd912643e3ad10e49b3` | private receipt retained by coordinator |
| Acceptance evidence | `0b324fa6dbdaacd677469caf8520eb19e734d6f1718e9efc97660f6216808ec8` | private receipt retained by coordinator |
| Delivery comparison | No separate digest supplied | private receipt retained by coordinator |

This evidence precedes the proposal-specific confirmations, new keyboard behavior and local component receipts. It does not cover physical input, active forced colors, the optional SDK, real Wine UEFN or a physical CachyOS/KDE desktop. Registered Windows installation is a separate open gate.

## Saved checks • private source 377770e6

The coordinator reported an independent Debian 13.7 pass on December 29, 2026. The source ZIP was 1,202,431 bytes, SHA-256 `377770e6fd8a15bccf7b85397fce52e713c21b760ba5c62f62a061f0b88ca49c`. All 318 source entries and four Cargo lockfiles matched before and after. The manifest (private receipt) is 29,596 bytes, SHA-256 `d660806703000db1c93f24328eec9226bb5a7e879bbc15648849344415c7eaf9`.

| Check | Reported evidence |
| --- | --- |
| Offline | 106 Rust tests, CLI, stdio, two independent HTTP clients, update, rollback and menu installation |
| Real GTK windows | 29 cases each on virtual X11 and Wayland, 648 receipts, 512 nonblank captures |
| Packaged app | Three saved-check launches covering approval, undo and replay, projected impact of batch edits, Validation navigation and five immediate relaunches |
| Three fresh virtual profiles | First nonblank content in 7.327 s, 468.3 MiB proportional memory for the whole WebKit tree. Separate from the archive size and Windows benchmark. |

The original saved-x11 test timed out twice. The 2,122-byte test patch, SHA-256 `8e8947b3782283939cb416bb694ad6dddaddbed05735b197f7547a71e465b5ec`, changed only `tests/linux_saved.py`. The successful Linux run used the existing application binaries. Local review checked the patch bytes and Git preimage before applying it. The test now waits for the accessibility tree before focusing the correct process, queries the AT-SPI text interface, positions the window and allows time for software composition. The resulting file has Git blob `d9ae8557d45697e16e179760863a54e2c1531438`.

| Private record | SHA-256 |
| --- | --- |
| Desktop `private receipt retained by coordinator` | `40c4e9a3d14a719460d3ee39fcd733deba9fae0102c9c02da95eb56b0ebaf422` |
| Native `private receipt retained by coordinator` | `04e08497e446877870478902b7aeff510fb287899d01126308270aa294ddcd1a` |
| Evidence `private receipt retained by coordinator` | `cb411a3e2fbe5afe74d31cb25b4e97268b2aa94a7e91404f2bae243391b0c266` |

This result predates the release build path and reproducibility changes. It does not establish physical CachyOS/KDE, active forced colors, SDK 1.32.1, actual Wine-hosted UEFN, a public upgrade or any newer binary. Retain these artifacts for private comparison only.

## Transfer, guides and recovery • private source 03abd2e4

The independent Debian 13.7 run reported by the coordinator on December 29, 2026 passed all seven phases with no product patch. The input was `utm-source-03abd2e402fcf7ba.zip`, 1,157,484 bytes, SHA-256 `03abd2e402fcf7ba96ad9829d61c6fccd6950f5b297c8a8713c8f69ce0cefa8f`. The team verified the 305 entries and four lockfiles before and after. Manifest (private receipt) SHA-256 `94772d975898f240c8eb3fea9ebb3da572d23902c06ef46cc55eb51ea5513b7a`. The preceding b8e15625 also passed. This result predates the saved-check suite.

| Check | Reported evidence |
| --- | --- |
| Offline | 98 Rust tests, the actual 4.6.1 binding conflict with both choices and exact recovery, stale discovery and deterministic bridge ZIP |
| Desktop | 54 native GUI cases on virtual X11 and Wayland, six accessibility audits, six compact 708 × 609 screenshots |
| Installed user package | 15 real restarts, staged update and rollback tests. The earlier HTTP, stdio and historical guide checks passed. |
| Cold launch medians | 2.026 s to window mapping, 6.186 s to nonblank content, 461.8 MiB whole process tree PSS including WebKit |

| Private file | Bytes | SHA-256 | Coordinator reference |
| --- | ---: | --- | --- |
| Desktop archive | 1,435,060 | `8b0b6b9e93ea37033fca3db11c3d9d32b31f0d75ccdd12621c86c5cef015454b` | private receipt retained by coordinator |
| Native archive | 1,430,180 | `80fbf0e1d362b57321981642b0ea8b18eb8e225aec926bd11014eff2510a8ae2` | private receipt retained by coordinator |
| Evidence | — | — | private receipt retained by coordinator |

Archive size excludes the system GTK and WebKit runtime. PSS and the Windows private-byte benchmark measure different things. The optional SDK was absent and forced colors were inactive. The archived approval host runs only on Windows. Physical input, assistive technology, CachyOS/KDE, Wine with a live editor and a published upgrade remain open.

## Packaged restart and native desktop • private source 27bc70b2

On December 29, 2026 the coordinator reported all six phases passed on Debian 13.7 from `utm-source-27bc70b2722f33ea.zip` (1,005,845 bytes). SHA-256 `27bc70b2722f33ea77e7ac7669b3b26de3e66bea9b28a69dca3139fc0a07b1f7`. The verified manifest covered 269 files, including four lockfiles. This result is limited to those exact bytes. It predates the revised startup, recovery suggestion, post-sync slot rotation and legacy dynamic bundle work.

| Check | Reported evidence |
| --- | --- |
| Offline | 82 Rust tests, exact 4.6.1 preset Verse, country picker with 249 codes, restrictions and preview |
| Virtual native desktop | 48 GUI cases across X11 and Wayland, 414 decoded screenshots, local draft refusal, detached opening and undo |
| Packaged interruption | 15 immediate restarts across three temporary profiles. Saved offers opened first. Reviewed restore and undo left project hashes unchanged. |
| User package | Staged update, launched the staged application, bad digest, cancel, damaged selection, rollback and X11 menu install and uninstall |
| Guides | Install and customization protection for three clients. Upgrade from an original historical 4.6.1 guide was omitted from this Linux run. |
| Measurements | 1.06 s to window mapping, 5.03 s to nonblank content, 483.4 MiB combined PSS including WebKit. Distinct from the Windows methodology. |

The private desktop archive measured 1,399,092 bytes with SHA-256 `af3e586fb8c14deab05a278ea7988d6b745c9f86520028916ba9fc977be23188` (private receipt retained by coordinator). The native archive SHA-256 was `1e0a41c544b6386c93eca2709b5b574a59e6a0dbb1324fc9f19e0f3113e2b2b8` (private receipt retained by coordinator). The coordinator holds the evidence in private receipt retained by coordinator.

The supplied 6,741-byte patch had SHA-256 `96fa731d019ee699e7de8735e2ad391950c297c4e4e5b5a4d380ae411a1c085a`. Local checks verified its size and digest, passed `git apply --check`, then applied the single new test [linux_interruption.py](tests/linux_interruption.py) without production changes. The resulting git blob is `c07aa3d3dcbd1b0eeed08e95ae1658af3b69dc28`. Python parsing passed locally. The packaged run itself took place in the independent Debian environment.

Real Wine with UEFN, physical displays, CachyOS/KDE, a published upgrade and complete assistive technology acceptance remain open.

## Verified update rehearsal • private source 49031852

On December 29, 2026 the coordinator reported that the independent Linux lead passed all six phases from [LINUX-RUN.md](LINUX-RUN.md) on Debian 13.7. The source archive `utm-source-49031852f82c27df.zip` is 928,825 bytes, SHA-256 `49031852f82c27dfb020e4285cca8ea14f6f39f0d041258049aa12bd75d67ce4`. The lead verified 238 manifest entries and four lockfiles. The numbers below apply to that archive with a test-only patch.

| Scope | Result |
| --- | --- |
| Offline checks | 78 Rust tests and nine Python suites |
| Native UI | 36 cases across virtual X11 and Wayland, 409 receipts and 324 decoded screenshots |
| Update | Real package digest rejection, cancellation, staging, selection, manual launch of selected copy and rollback |
| User install | Installed the desktop menu entry under a disposable HOME, launched and removed it, preserved state |
| Measured in this environment | 4.84 s median to detected content, 459 MiB combined proportional memory including the web runtime |
| Desktop archive SHA-256 | `af8e20c317c73370c486f35d78010cccf5671b6bd2e033bc2efbe574c338c7bd` |
| Inner native archive SHA-256 | `f88f1f7acd1c3befbac7f7083f4e8eda9bf02a1a8de00adcbac0fbc771cd77b6` |

The independent run used a 3,472-byte acceptance patch, SHA-256 `0b911dde5b7e932122d67aa219f355c9b1e9c370b319b23671f0424603983867`. The local Windows lead verified its exact digest, ran `git apply --check` and applied only the two hunks in `studio/src/acceptance.js`. On Linux the driver checks the embedded SVG source and viewport after decode and waits for a new lint response. Windows keeps its original natural-width and timing expectations. The coordinator reported unchanged production binary hashes.

The native CLI and Studio live in `native/` inside the desktop package. The outer installer, menu launcher and integrity file can change independently. Launches and memory were observed with a different method from Windows. Physical displays and input, other distros including CachyOS/KDE, screen readers, editor use through Wine and a published-version upgrade remain open. Later source changes including the client skill manager need their own Linux run.

## First native GUI verification • private source 3fdbf4a8

The project coordinator relayed these results from the independent Codex Cloud session on December 29, 2026. The source file and its entire manifest were rechecked locally. The external execution, evidence ZIP, screenshot and patch came from that session. They were not reproduced on the Windows host.

| Item | Accepted scope |
| --- | --- |
| Source | `utm-source-3fdbf4a8a1217f29.zip`, SHA-256 `3fdbf4a8a1217f297a99f6359ab8d37bfd57cac9beb93bc56dfc9dce023e3430`, 182/182 manifest entries |
| Runtime | Debian 13.7, x86_64, Rust 1.101.0, GTK 3.24.49 and WebKitGTK 2.52.6. The initial report named GLIBC 2.39. See the later ABI distinction below. |
| Headless | 69 Rust tests across core, desktop model and Studio. All nine Python regression commands passed. |
| Desktop | 28/28 native GUI cases across virtual X11 and Wayland. 328 receipts, 272 final screenshots decoded. The uninstrumented release pair also ran after relocation, including keyboard search, shortcuts and batch price review. |
| Wine adapter | Synthetic prefix mapping and refusal checks. No running Wine-hosted UEFN was involved. |
| CLI | 1,270,696 bytes, SHA-256 `bada49214e3b4bf352432be22b179011309819fb23fb447a6d9356cf584d2cbd` |
| Studio | 2,727,344 bytes, SHA-256 `f4b260b9ebef266643cd74a7888c0a247eab441c2c784a323c350993c858a716` |
| Memory sample | One combined Studio/WebKit observation of about 377 MiB proportional set size. This describes one session. A Windows working set, UI process alone, or repeated fresh-profile statistic measures something different. |

## Reconciliation

The original snapshot’s capture driver sampled an open dialog after a fixed wait and immediately asserted diagnostic selection. The cloud acceptance run changed the test driver only. It left production binaries untouched. The later local driver already awaited short animations and two compositor frames, checked geometry and required capture acknowledgments.

The current source also tracks the specific open Linux prompt, including all its animations outside the running subset, and confirms it is still open with a positive height and full opacity after two frames. A linked diagnostic may wait up to 100 × 20 ms on Linux before the existing line-number assertion. The Windows timing path retains its prior bounds. This is a behavioral reconciliation using the relayed patch description. It is intentionally separate from the evidence for the earlier source.

The coordinator supplied these private Library references. They are recorded here for a future audit without shipping their contents in the application.

| Evidence | Library object | Reported SHA-256 |
| --- | --- | --- |
| Acceptance patch | `private receipt retained by coordinator` | `252f58a41668588ae45383c22d0e696228118d0e03d402fc8fb144c637709a50` |
| Screenshot | `private receipt retained by coordinator` | Not supplied |
| Evidence archive | `private receipt retained by coordinator` | `94ff073de0b44c7dd8186da5d17e130b14444abdd3fa5074104996291d73ad0b` |

## Remaining gates

Run [the current acceptance guide](LINUX-ACCEPTANCE.md) on the exact latest packaged build. Verify physical displays and scaling, keyboard and screen readers, desktop portals and restricted filesystems, CachyOS and any other intended distributions. Check the host’s library and WebKit process costs separately. A genuine UEFN test needs an authorized Wine configuration, project and process identity, negative wrong-project and wrong-prefix refusals, save, compile and reconnect. Keep all of those distinct from native offline catalog testing. No support for anti-cheat workarounds or live purchases is implied.


## Portable and opt-in desktop installation on the pinned build

The Cloud session reused the same two executables, with no rebuild. Its separate 1,262,140-byte portable/user-install tar archive has SHA-256 `67438555819623ee348f68cf1bd67675f91c80a8752aafb4c36c1a7c787a3299` (private Library object `private receipt retained by coordinator`). Packaging evidence `private receipt retained by coordinator` has reported SHA-256 `613dd9d651c1c4c47ecef3988dc6510da55d6bb0714f71e2c234e25fa0e3d795`. These are coordinator-supplied references, distinct from the new local native update format.

The external run verified relocation, file hashes and modes, virtual native X11 and Wayland, missing libraries and WebKit subprocesses, a missing display, and an opt-in user install into temporary HOME. It launched from its desktop menu and uninstalled with state preserved. Three fresh-profile launches had medians of **1.52 s to a visible window, 4.93 s to detected content and 477 MiB process-tree PSS** including WebKit. No cross-platform speed or memory ratio is inferred.

The 27,325-byte distribution patch SHA-256 `4938a82969a331836ce82e2261ac5c951756c4465b2004e605507e658e452d06` was checked on Windows, passed `git apply --check`, and supplied only the nine files in `studio/distribution`. The original Git blob identities were verified after reverting Windows checkout line ending conversion. No Cloud binary or user installation was run on Windows.

The packaging notes describe a mandatory GLIBC 2.34 requirement in `readelf -V` and a weak GLIBC 2.39 reference. That refines the earlier runtime summary. No independent raw ELF inspection was possible in this checkout. Use the exact system versions above as the validation target and inspect required versus weak symbols on each new binary before promising an older minimum.

