# UEFN Transaction Manager 5

This private build shares a Rust catalog, validation, Verse generator and transaction simulator across the command line, local agent tools and desktop. Existing customers should continue to use [UTM 4.6.1](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1). Keep its portable folder, settings and backup copies intact.

## Try it locally

The [portable guide](PORTABLE.md) walks through **Explore Summit Isles**. Create an offer from a template, compare prices in the [economy audit](QA.md), cancel a simulated purchase and keep the expected result in **Saved checks** before changing the price or reviewing generated Verse. Everything in the example runs locally with fictional players. Use a disposable project copy for save and recovery tests.

### Why does a blocked grant pass a check?

In **Test bench → Matrix**, open **Buy** for Expedition Pass. Compare the player’s starting inventory with **Capacity**. A player with no pass can receive one. At the limit, the capacity check passes when the simulator grants zero. Select either result to inspect its events. Press Escape to return to the original cell.

Give the player the pass, then run the matrix again. Both Expedition Pass and Weekend Pass are blocked because they grant the same item. The full repository includes the example, read-only agent requests and a price-edit exercise under `next/launch/pass-review/workflow`.

### Read-only CLI

From `next` with a built CLI, try these read-only commands. Substitute `target/release/utm.exe` for `./target/release/utm` on Windows.

```sh
./target/release/utm help --json
./target/release/utm doctor tests/catalog.json
./target/release/utm validate tests/catalog.json
./target/release/utm templates
./target/release/utm lab audit tests/catalog.json
./target/release/utm integration tests/static.fixture
```

For headless access, see [CLI and stdio](CONTRACT.md). For a client editing the same project as Studio, use [project HTTP](AGENTS-HTTP.md). Check the active project and revision before each edit. The local server starts disabled.

## Build the right application

| Area | Path | Role |
| --- | --- | --- |
| Catalog and CLI | `src` | Rust core, validation, QA, file handling, migrations, Workflow and MCP stdio |
| Shared session | `desktop/src` | Draft, approval and HTTP MCP behavior. The earlier Windows UI is retained for comparison. |
| Studio | `studio/src` | Current Rust desktop host and embedded interface. Windows uses system WebView2. Linux uses GTK 3 and WebKitGTK 4.1. |
| Distribution | `package_native.py`, `studio/windows`, `studio/distribution` | Native archive, private NSIS rehearsal, Linux portable and per-user installation |
| 4.x transition | `bridge` | Separate, retained legacy host and recovery. Keep this out of the standalone Rust archive. |
| Reference builds | `linux` | Historical GTK experiment, outside the production build graph |

- [Windows prerequisites and exact checks](WINDOWS-BUILD.md)
- [Linux build, two display protocols, packaging and interruption](LINUX-RUN.md)
- [Dependencies, locked trees and license review](DEPENDENCIES.md)
- [Source map for all 255 tagged 4.6.1 paths](LEGACY-COVERAGE.md)

No editor, credentials or real customer files are required by the offline test suites. The primary checks use synthetic projects and captured, hashed reference data. Tests marked `--tagged` need a separate complete development checkout with the pinned tag. All four lockfiles are retained.

## What has been verified

Read the [evidence index](ACCEPTANCE.md), [workflow matrix](PRODUCT.md) and [release gates](PARITY.md). Earlier [Windows editor results](LIVE.md) and [Debian builds](LINUX-PROOF.md) belong to their exact test revisions. UEFN through Wine is unofficial and still needs an authorized real setup. The [legacy bridge](LEGACY-BRIDGE.md) and [private update checks](OFFLINE-UPDATES.md) require independent release review.

Source remains under the [ADEPT license](../LICENSE).
