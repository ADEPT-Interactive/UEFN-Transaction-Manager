# Windows performance and distribution

The test asks how long it takes a creator to find their first offer when opening a project. It also includes startup CPU, memory and a short idle sample across each application's process tree. Results apply to these builds and this computer. All artifacts remain private.

## Desktop comparison • December 29, 2026

The fresh-profile catalog medians were almost identical. A repeat launch with the same profile reached the offer sooner in UTM 5. The first UTM 5 profile also used more cumulative CPU by the two-second follow-up. Keep these results together.

| Median of three launches | UTM 5 fresh | 4.6.1 fresh | UTM 5 repeat | 4.6.1 repeat |
| --- | ---: | ---: | ---: | ---: |
| Catalog available through UI Automation | 3.123 s | 3.096 s | 0.728 s | 2.528 s |
| CPU time at catalog | 2.031 s | 3.297 s | 2.188 s | 3.266 s |
| CPU time through catalog + 2 seconds | 6.656 s | 3.422 s | 3.438 s | 3.391 s |
| Working sets summed at +2 seconds | 400.5 MiB | 523.1 MiB | 386.9 MiB | 528.6 MiB |
| Private bytes at +2 seconds | 242.4 MiB | 374.6 MiB | 231.6 MiB | 377.2 MiB |
| Sampled peak sum of working sets | 400.5 MiB | 524.9 MiB | 389.7 MiB | 533.9 MiB |
| Processes at +2 seconds | 7 | 5 | 7 | 5 |
| Idle CPU milliseconds per wall second | 8.98 | 17.94 | below sampling resolution | 23.80 |

All 12 launches and hashes (private receipt) · Native package (private receipt) · Packaged app checks (private receipt)

The Windows 11 machine reported build 26300, 16 logical CPUs and 34,269,593,600 bytes of physical memory. Background work varied. The three fresh UTM 5 timings ranged from 1.30 to 5.13 seconds. The 4.6.1 range was 1.91 to 6.93 seconds. Individual differences are descriptive. There is insufficient evidence of a fresh-start advantage.

- `fresh` is the first launch into a new profile. OS caches remain intact. `repeat` opens that profile again after graceful shutdown. Run order alternates per pair. No editor is attached.
- Both real desktop programs open the same disposable `tests/static.fixture` managed project and expose `VIP "Pass" {1}` to a separate, prestarted UI Automation observer. An initial window handle may belong to a splash screen. Only catalog detection counts as ready.
- The program and descendant processes include WebView2 or Electron. Working sets can count shared pages repeatedly. Private bytes include committed address space. No claim of proportional physical memory is implied. Sampling can miss short-lived children and brief peaks. The idle sample lasted about five seconds.
- The only patch to the 4.6.1 temporary copy suppresses its automatic update request. The published archive and the pre/post main script hashes are in the receipt. No production settings or user project participate.
- Reproduce in a Windows desktop session from `next` with PowerShell 7, Python and psutil (measured on 7.2.2). Build and package the release CLI and GUI per [Windows build](WINDOWS-BUILD.md). Use `python studio/benchmark.py PATH_TO_VERIFIED_461_PORTABLE_ZIP --runs 3 --hold 5`. The runner validates both archives and reports the actual inputs. Keep each receipt with its own package.

## Windows portable bytes for this comparison

| Original download | ZIP | Expanded files | Executables plus loader |
|---|---:|---:|---:|
| 4.6.1 portable | 155,889,071 B | 349,855,200 B | Included in expanded total |
| Rust private build `34780e34f9f63e3e` | 2,075,682 B | 7,195,595 B | 3,971,696 B |

The native desktop uses the system WebView2 Runtime. The archive includes a verified loader, application license, system and crate notices, lockfiles, audit reports and documentation. It excludes the system runtime and first-use profile caches. 4.6.1 includes its own runtime. These are expanded file sizes, with no disk allocation or registration overhead included. The legacy upgrade path carries a separate fully functional bridge. Its size and proof belong in [migration testing](MIGRATION-TESTS.md). Its published 4.6.1 NSIS input is 111,248,329 B.

## Other measurements

Keep the headless CLI separate. Run `./bench.ps1 target/release/utm.exe` for a single 100-item synthetic input and an idle stdio service. It does not measure desktop startup. Linux uses different definitions of content detection, proportional memory and display sessions. The [Debian receipt](LINUX-PROOF.md) describes those conditions and the exact source pin.

## Second Windows run • package 3d5d128f9e744f85

The second 12-launch receipt (private receipt) measures this exact archive (private receipt). Both applications used the same separate local NTFS test drive after the system disk had experienced long I/O waits. There was no simultaneous local compile or GUI rehearsal. This run retains the same fixture, observer, alternating order, fresh profiles, repeated profiles and intact OS caches. It uses a different storage location and a later Rust build. The change in results between the two runs cannot be attributed to the code.

| Median of three launches | UTM 5 fresh | 4.6.1 fresh | UTM 5 repeat | 4.6.1 repeat |
| --- | ---: | ---: | ---: | ---: |
| Visible window | 0.488 s | 0.410 s | 0.413 s | 0.408 s |
| First visible offer | 0.645 s | 1.384 s | 0.553 s | 1.317 s |
| CPU time at first offer | 1.656 s | 3.156 s | 1.344 s | 2.828 s |
| CPU time two seconds later | 5.969 s | 3.266 s | 3.203 s | 2.984 s |
| Private bytes two seconds later | 243.8 MiB | 381.8 MiB | 239.5 MiB | 376.7 MiB |
| Sum of working sets two seconds later | 403.0 MiB | 528.4 MiB | 394.8 MiB | 525.9 MiB |
| Observed processes two seconds later | 7 | 5 | 7 | 5 |
| Idle CPU per second | 3.02 ms | 9.08 ms | below resolution | 18.13 ms |

Studio exposed the offer earlier in this run. It opened a visible window slightly later and used more aggregate CPU through two seconds after the offer appeared. The first run showed a fresh-profile tie. Neither test flushed caches or rebooted the machine.

| Package | Download | Expanded or installed |
| --- | ---: | ---: |
| 4.6.1 portable (private receipt) | 155,889,071 B | 349,855,200 B |
| 4.6.1 NSIS | 111,248,329 B | 349,843,585 B extracted payload |
| Rust portable | 2,160,406 B | 5,461,697 B |
| Rust private NSIS (private receipt) | 1,603,011 B | 5,464,871 B unregistered install |
| 4.x recovery host ZIP (private receipt) | 159,275,568 B | 355,303,253 B |
| 4.x recovery host NSIS (private receipt) | 111,950,981 B | 355,292,980 B extracted payload |

The actual Rust private installation includes its marker and shortcut. The legacy NSIS figures exclude registration and uninstaller overhead. The 4.x recovery distributions retain a functioning legacy application. Native distributions need a system web view and exclude its installation and runtime data. Compare the same rows only.

The separate command-line test (private receipt) used the 1,209,856-byte CLI. The first inspection took 52.0463 ms. The next 20 had a median of 20.5012 ms and a 95th percentile of 21.8043 ms. The idle stdio sample showed a 5,431,296-byte working set, 835,584 private bytes and no measurable CPU increase over two seconds.

## Windows package a4bdf8fbf4ba8711

These twelve runs (private receipt) used disposable profiles on D, three observations per app and condition. The first screen measurement requires a visible window. The catalog measurement requires an accessible, visible offer. CPU is process-tree time through two seconds after the catalog marker. All samples include the system browser or bundled runtime. OS caches remained warm.

| Condition | UTM 5 catalog | 4.6.1 catalog | UTM 5 private memory | 4.6.1 private memory | UTM 5 CPU | 4.6.1 CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| New profile | 0.727 s | 1.901 s | 249.2 MiB | 376.6 MiB | 6.172 s | 3.547 s |
| Reused | 0.586 s | 1.501 s | 241.2 MiB | 380.5 MiB | 3.422 s | 3.406 s |

The earlier C-drive fresh catalog measurements of 3.123 and 3.096 s were close. Do not generalize either result to cold machines. The new build spent more CPU at startup on this system. A separate `python -B tests/startup_roles.py` diagnostic on two fresh and two reused profiles measured the process roles (private receipt). The WebView2 GPU process accounted for 4.44 to 4.95 seconds of CPU on fresh profiles, with 0.078 to 0.125 seconds in the Rust host. These are CPU observations, not elapsed GPU time. The diagnostic is excluded from the twelve-launch comparison.
