# UTM 5 command line and agent contracts

Use `utm.exe` on Windows or `./utm` from an extracted Linux package. Run each command from a trusted directory. Quote paths that contain spaces. Keep an independent backup before changing a project.

## Start with inspection

```text
utm help
utm help --json
utm help sync
utm generate --help --json
utm version
utm doctor catalog.json
utm validate catalog.json
utm integration catalog.json
```

`help --json` returns `utm.commands.1`, the program version, platform and a list of commands. Each entry has `name`, `arguments`, `description` and `effect`. The effect covers the most privileged operation in that family. Features and platform determine the list. Use `version` for JSON and `--version` for text.

Most commands print one JSON result on stdout. Invalid input or an operation error produces an `error` on stderr and exit code 2. A successful validation request can report an invalid catalog. Check `valid`, `issues` and warnings before using the result. Help, stdio MCP and `verse-compile` have their own framing.

| Goal | Local CLI | Offline MCP tool |
| --- | --- | --- |
| Check identity records | `inspect FILE` | `utm_inspect` |
| Read the catalog | `export FILE` | `utm_snapshot` |
| Check the runtime | `doctor [FILE]` | `utm_diagnostics` |
| Validate fields and references | `validate FILE` | `utm_validate` |
| Choose a starting offer | `templates`, `template-preview FILE REQUEST.json` | `utm_templates` |
| Model an economy or transaction | `lab ACTION FILE [SCENARIO.json]` | `utm_lab` |
| Keep a simulated result | `lab record FILE SCENARIO.json` | `utm_lab` with `action` set to `record` |
| Keep selected passing matrix results | `lab record_matrix FILE SELECTION.json` | `utm_lab` with `action` set to `record_matrix`, `cases` and optional `scenario`. See [group selection](QA.md#save-the-same-cases-from-a-script). |
| Replay against the current catalog or a proposal | `lab check FILE CHECKS.json [--patch PATCH.json] [--fail-on-change]` | `utm_lab` with `action` set to `check`, `suite` and optional `operations` |
| Preview a group of edits | `patch FILE OPS.json` | `utm_patch_preview` |
| Inspect generated interfaces | `integration FILE` | `describe_integration_contract` |
| Inspect selected Verse excerpts | `verse-preview FILE` | `utm_verse_preview` |
| Generate the managed source | `generate FILE` | `utm_generate` |

The input may be a managed source with an embedded catalog, a recognized JSON export, or a verified `utm5.snapshot.1`. `export` returns catalog JSON, never the original Verse bytes. A 4.x preset stores generator options in `config`. Authoring tools translate those to the managed model. Preserve the raw file for exact recovery. Standalone legacy JSON may use defaults for missing generator options. UTM does not guess published module names for an archived project or managed source.

## Replay a saved result

[Saved checks](QA.md) use `utm.lab.checks.1`. The CLI accepts a saved set or the complete record result. Agents supply its `suite` object. The optional `--patch` reads a native operations array, an object containing only `operations` or a `utm.review.1` batch result. UTM ignores any attached change summary and validates the proposed catalog in memory. A projected comparison never stages an export. With `--fail-on-change`, a match exits 0, changed or unavailable results exit 1 and invalid input exits 2.

When a patch is supplied, read `projection.transitions` in suite order. An entry points to the zero-based `index` in `checks`. `from` is the current status and `to` is the proposed status. Each can be `matched`, `changed` or `unavailable`. Checks that match on both sides are omitted.

| `kind` | What the edit would do |
| --- | --- |
| `introduced` | Break a previously matching result. Counts toward `newlyAffected`. |
| `resolved` | Restore a previously different or unavailable result. Counts toward `resolved`. |
| `revised` | Change a nonmatching result without restoring it. |
| `existing` | Leave an already nonmatching result unchanged. |

`fields` names relevant differences. `values` contains compact comparisons for price, spend, grant, removal, consumption, eligibility and BuyOffer results when present. Each gives `field`, `expected`, `current` and `proposed`. A missing observation can be `null`. Consult the status as a zero price and an unavailable check are distinct. The transition list omits event and inventory contents, labels and player inputs. Use the corresponding result’s `differences` for the full proposed comparison. Discard a preview when the draft or saved expectations change. This additive report conveys no write permission.

## Preview an edit

Run `utm templates` to see durable, consumable, timed, random and paid access templates. For a timed pass, put the actual duration and name into `request.json`.

```json
{"template":"timed","name":"Summit pass","durationDescription":"Access lasts 24 hours from purchase.","priceVBucks":250}
```

`utm template-preview catalog.json request.json` returns a proposed edit and review. A name, price and text alone cannot implement a game mechanic. Verify the duration, odds and icon asset against the game. The desktop can include All Offers membership in the same undo step. See [Local QA](QA.md) for preview, audit, simulation, batch price changes and comparison requests.

`patch` accepts an array of 1–256 operations. Replace `pass` with an existing ID.

```json
[{"op":"update","group":"entitlements","id":"pass","value":{"name":"Island pass","priceVBucks":550}}]
```

Use `create` with a complete record, `update` with the ID and changed fields, or `delete` with the ID. Groups include `entitlements`, `alternateOffers` with `parentId`, `bundles` and `focused`. Use `set` with `allOffers` and a reference array. Remove dependent references in the same batch. Old keys, retired keys, public identities and module names matter to existing Verse callers. Check the returned validation and require a catalog before using a result. `diff BEFORE AFTER` compares fields and generated source. `repair-preview` evaluates supported corrections without touching the original file.

`generate` and `integration` inherit the selected source's filename and storefront binding. Override explicitly with `--target NAME.verse` and `--storefront-binding` or `--no-storefront-binding`. Generation returns the full `verse` and `compiled: false`. A successful offline comparison establishes text equality only.

## Choose the agent connection

For a shared Studio session follow [Project HTTP](AGENTS-HTTP.md). The server starts disabled. A client must confirm the project, start activity, inspect the revision and obtain its own short-lived preflight before a mutation. A draft edit and a project save are separate decisions.

Use `utm mcp FILE` for a single offline source. The server reads newline-delimited UTF-8 JSON-RPC 2.0. Initialize, send `notifications/initialized`, then use `tools/list` and `tools/call`. Messages are limited to 8 MiB of JSON each. The server accepts the 2025-03-26, 2025-06-18 and 2025-11-25 protocol versions. Unsupported offers negotiate 2025-06-18. Inspect `isError` and `structuredContent` or its equivalent JSON text. `utm_context` reports the source, validation and capabilities. No project listener or editor is opened.

To permit one new file, start `utm mcp FILE --export NEW.json`. Send the proposed native array as `operations` to `utm_patch_preview`. Review the latest successful result. Pass its integer `proposal` to `utm_export_proposal`. The source must still match, the proposal must be current and the operator-selected output must be absent. The tool cannot select its own path. Other sessions and the GUI do not share this offline draft.

## Recover and sync

```text
utm migrate plan catalog.json original.snapshot settings.json
utm migrate apply catalog.json original.snapshot settings.json
utm migrate rollback catalog.json original.snapshot settings.json

utm sync plan Content/managed_transactions.verse edits.json original.utmbak
utm sync apply Content/managed_transactions.verse edits.json original.utmbak
utm sync rollback Content/managed_transactions.verse edits.json original.utmbak
```

These are two independent examples. Stop after each plan to review it. `migrate` preserves the original bytes, decoded catalog and optional settings export. Use the same inputs throughout. A repeated apply leaves an exact copy alone. Rollback removes only a matching snapshot. A snapshot cannot become another snapshot. For the separate 4.x host transition, see [Migration and recovery](MIGRATION.md).

Use `sync` only for a recognized, reproducible managed file, one writer at a time. Keep the operation file unchanged. Choose a new recovery path outside Content for each change. Custom source, changed input and mismatched backup bytes prevent replacement. Inspect any `.utm-pending` before retrying. Rollback restores the original and retains the recovery copy. Use `undo-initial` only with the recovery directory for that exact first save. Use the desktop to review and authorize a first project save.

## Editor boundary

`discover ROOT` reads project descriptors. `editor-log LOG`, `compile-report STREAM`, `wine-path PREFIX WINDOWS_PATH` and `preflight LOCAL REPORTED [PREFIX]` operate on provided inputs. They convey no write or compile authority.

The 4.x `verse-compile` family now requires an explicit project. Use `utm verse-compile status --project PROJECT.uefnproject --json`. Supply `--process-id PID` to require a specific Windows process. Linux additionally requires `--wine-prefix PREFIX --process-id PID --log FILE`. A missing verified editor or unsuccessful compile returns 1. Malformed arguments return 2. Only `compile` requests a build, using the saved source. Legacy endpoint overrides are refused. Linux catalog use is independent of Wine. Actual UEFN through Wine remains unverified.

Use [Offline updates](OFFLINE-UPDATES.md) for an explicit package change. CLI guide installation and restoration require a reviewed local file set and never enable a client or edit its connection settings.
