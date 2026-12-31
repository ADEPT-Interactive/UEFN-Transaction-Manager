# UTM 5 dependency and runtime policy

The maintained desktop is the `studio` crate. It calls `desktop` for the draft, history and local agent endpoint. Both use the same `utm` core as the CLI. The frontend is authored as local HTML, CSS and JavaScript embedded in the executable. It uses a system webview, without bundling a browser, Node, Electron or a JavaScript framework. The UI does use the host's JavaScript engine. A small archive cannot predict the cost of those processes.

## Direct dependencies

| Crate | Production role and selected features |
| --- | --- |
| `serde_json` | Parse, serialize and inspect catalog, protocol, migration and editor payloads. `std` and `arbitrary_precision` retain integer identities when reading existing JSON. Defaults disabled. |
| `base64` | Strict catalog and transport payloads, embedded native image previews. `alloc` only for core and Studio. |
| `sha2` | Compare source and archive identities, hash local receipts, stage and independently verify package contents. Optional in core via `handoff` and `packages`. The model and preview hash revisions and art. Defaults disabled. |
| `windows-sys` | Windows only. Core uses Foundation and Storage to check link counts on open file handles. Studio uses Foundation, dialog and error-window APIs. Old Win32 comparison-window features are gated off when building Studio. Defaults disabled. |
| `tiny_http` | Local HTTP transport for existing MCP clients. Core stdio does not need a network server. No TLS client or async executor, loopback binding only. Defaults disabled. |
| `getrandom` | OS randomness for request and preflight capabilities. Defaults disabled. |
| `tao` | Cross-platform window, monitor, DPI and native event dispatch. Only `rwh_06`. |
| `wry` | Embedded system browser view, IPC and navigation policy. Only `os-webview`. No development tools, download service or browser installer. |
| `png` | Decode and inspect bounded input, normalize PNG artwork and load the Linux window icon. Defaults disabled. |
| `gtk` | Linux only, GTK 3 bindings shared with the window and webview stack for owned file dialogs and display identity. Defaults disabled. |
| `webkit2gtk` | Optional direct dependency only for the Linux `acceptance` snapshot driver. The regular Linux webview already links the same WebKit stack through Wry. |

The old `desktop` executable and `linux` GTK 4 experiment are retained separately for regression and size comparisons. Neither is a second shipped frontend. The native Windows alternative was smaller but its hand-built layouts, focus model and platform-specific rendering would each have needed separate parity work on Linux. Studio uses system accessibility, text layout and the same view logic on both platforms. Tao and Wry give direct event and document access without a Tauri application layer. The WebKit and WebView2 process trees and installed prerequisites must be measured independently of the app executables.

## What the evidence covers

`audit.py` saves the target graph, feature tree, licenses and exact Cargo checksums. An audit includes proc macros, build dependencies and the selected OS. It is not a count of runtime DLLs. The reviewed x86-64 Windows GNU graphs contain 17 registry packages for the CLI, 22 for the separate comparison host and 103 for Studio. The Linux GNU graphs contain 15, 21 and 151 respectively. Each CLI set is a subset of that OS's Studio set. Different macro packages still use two major versions of `syn`. Linux system-binding builds also use different `system-deps` versions. These are compiler-side dependencies. There is no second GUI backend in the package.

Cargo release profiles use a single codegen unit, thin LTO, symbol stripping, abort-on-panic, `z` size optimization in core and `s` for Studio. Keep the release command separate from builds with `acceptance`. `package_native.py` refuses instrumented test binaries. No automatic install script, account, secret, signing key, subscription or paid service is required.

- Dependency reports are pinned to the archived RustSec database at commit `3231c6234257742c4c9db43aa07cf9eaad7f9279`, ZIP SHA-256 `3cab603cb9b184d0b48b44bed1bd4cbf346a699182adffa58bd12a039975a16d`. The check accepts only unconditional inclusive lower bounds on stable releases. Unresolved rules require manual review. The snapshot excludes future advisories, system libraries and operational security. Repeat review at release time.
- The archive builder verifies each Cargo tarball against its lock and groups identical notice text with the original package names. See `licenses/crates.txt`, Rust's standard library copyright and `audit`. The unmodified MPL-2.0 `option-ext` 0.2.0 source accompanies Linux builds under `licenses/option-ext-0.2.0`. Remove only the added `.txt` suffix to recover the original filenames. The [Mozilla license FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) covers distribution terms.
- The independent download check verifies the five source files and the license text in the combined index against their original bytes from the locked `option-ext` archive. A change to this dependency requires a new source and notice review.
- The offline notice indexer (`notice_index.py` in the source tree) keeps each attribution beside its file name and links byte-identical Rust standard library notices to one complete local copy. Open `licenses/COPYRIGHT-library.html` and follow the numbered links. No script or network is required. `tests/notices.py` reconstructs the original toolchain file and checks corrupt references. The private package receipt records the original SHA-256, original size and indexed size. Unrecognized layouts stay intact.
- The absent crate-level MIT notices are pinned from `wravery/webview2-rs` revisions `edc2caf886175ccaebe86078c9cfe1ae2a187328` and `dffa41a8a46d3f5565eefbff2de57d38d399f158`, and `OpenByteDev/dlopen2` revision `cc80e4a0a90d499b677fdf7743699b4b3a43a989`. The latter covers both dlopen2 and its derive macro.
- GNU Windows builds carry the x64 Microsoft loader SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`. Its Microsoft WebView2 SDK 1.0.3800.47 license and notice are included. MSVC uses the static loader. The separate [WebView2 runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) is an OS prerequisite in both cases. The Linux prerequisite is the system GTK 3 and WebKitGTK 4.1 stack.
- The only 4.x JavaScript runtime in migration tests comes from the separately authenticated legacy package. That recovery host cannot be replaced by a native ZIP. It never enters the native archive.

Python, the SDK interoperability fixtures, the archived comparison app, the optional Linux installer, campaign tools, media assets and design fonts are outside the native runtime dependency counts. The source tree includes exact lockfiles for independent builds.
