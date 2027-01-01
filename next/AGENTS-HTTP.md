# Project agents in the native studio

Agent access starts disabled. Trust every local user and process with access to loopback before enabling it. A client can inspect the catalog, edit the in-memory draft and create a new project texture through Epic MCP on Windows. Texture import changes Content immediately. Undo reverses the reference only. Session IDs isolate clients and cannot authenticate the person operating a local application. Never proxy this endpoint. Close the project window to revoke access.

Open a project descriptor with `utm-desktop.exe ABSOLUTE_PROJECT.uefnproject --agent-port 0`. Use the URL displayed in the studio. For clients needing fixed ports, supply a free port such as 8001. Keep each project on its own port. Studio on Linux accepts the same argument after the project. An earlier snapshot ran on Debian 13.7 with virtual X11 and Wayland. A shared, real Wine editor session still needs acceptance.

```json
{"mcpServers":{"utm-mcp":{"type":"http","url":"http://127.0.0.1:8001/mcp"}}}
```

Studio copies a project-specific address by default. The path is `/mcp/project/<24 hex digits>`, derived from a SHA-256 fingerprint of the five canonical identity fields. A saved fixed-port configuration fails closed if another project acquires that port. This address is public routing information. It grants no mutation rights. The **4.x fixed path** option retains the JSON entry above. That path follows the port, so compare the project on every connection. Both routes serve the same draft. A new server generates a fresh session and revision namespace.

The service accepts Streamable HTTP JSON POSTs to the scoped URL or /mcp, up to 8 MiB with Content-Length. Initialize a session and return its Mcp-Session-Id on subsequent requests. DELETE closes the session. No SSE stream, browser cross-origin access or external listener is needed. Clients should treat a network timeout during a write as uncertain and refresh before retrying.

## Editing the same draft

1. Call describe_operation_contract and get_project_context. Check projectFile, projectRoot, assetMount, contentRoot and projectName against the intended project. Pass those five fields together in requestedProject. Record get_catalog_snapshot.revision. Do not normalize paths, copy a revision from another window or read user storage.
2. For discovery, begin_activity with mode read-only and operation catalog-edit. Call preflight_operation with the exact project and operation. Check ready and retain preflightToken only in this client. Close discovery with end_activity and status success. Do not retry a rejected scope as a less restrictive one.
3. Call begin_activity with operation catalog-edit, mode mutating and the returned token. Supply activityId, preflightToken and the most recent expectedRevision on mutations. Send heartbeat_activity within 30 seconds and use update_activity_phase to communicate progress. Only one active writer can hold the draft. The 120-second preflight lease follows successful writes by this caller. Unapplied human edits and changed source block mutation. On conflict, end the activity and inspect again.
4. Use create, update and delete tools for entitlement, alternate_offer, bundle or storefront. Creation needs the actual data fields including descriptions, price and texture where applicable. The server allocates stable identities. Reference the returned IDs and edit memberships explicitly. Use set_storefront_membership with storefrontId all for All Offers. Remove references before deletion. Native deletion refuses dangling references instead of cascading them. Use apply_catalog_patch with dryRun true to preview a new-catalog batch. Preview IDs are provisional. Only the committed snapshot is authoritative.
5. Call validate_catalog and describe_integration_contract. Check warnings separately. Integration examples are short call expressions. Runtime calculations belong in project Verse. Focused store Show helpers are internal. Call Open helpers from external code. Generation does not verify assets, compile or grant purchases.
6. Ask the operator to review changes and choose **Approve agent save** in that project. The approval covers one activity and one revision for 25 seconds. Call save_catalog with the same revision and lease. Confirm the returned snapshot is clean and matches the new savedRevision. Keep the recovery directory. End the activity on success, failure or cancellation. No agent tool compiles, publishes or starts an editor.

## Texture adoption in Windows UEFN

Use a mutating native-icon-adoption activity or a full migration with the icon domain and current expectedRevision. Ordinary catalog-edit cannot create an asset. Confirm the connection in the Editor page first and supply the current Epic schemas, project identity and capability evidence. Copy an object path from the active project's Epic MCP asset results. The mount can be a GUID. The package leaf and object names must match. A primary or bundle needs its ID. An alternate also needs parentId.

~~~json
{"target":{"kind":"primary","id":"ITEM_ID"},"sourceAssetPath":"/MOUNT/Icons/Pass.Pass","activityId":"ACTIVITY","preflightToken":"LEASE","expectedRevision":"REVISION"}
~~~

The native client verifies Workflow and Epic MCP ownership, project descriptor, world mount and Texture2D class. It exports a temporary RGBA PNG using Epic's exporter and imports a new asset named from the immutable Verse key in the configured folder. It refuses replacement. The result includes verseAssetPath, revision and snapshot. The Studio artwork dialog supports a separate local PNG preview and resampling path. If an editor operation times out, inspect the destination in UEFN and refresh the snapshot before retrying. A package may exist even when assignment failed. Never automatically delete a project asset.

For an initial managed file, both a proposed edit referencing textures and an approved save require live class verification. Existing catalogs check package presence offline. The context field editorConnection is conservative and does not attest to a continuous connection. Use utm verify-texture PROJECT.uefnproject Icons.Pass for a live class check. Use utm undo-initial MANAGED_FILE RECOVERY_DIRECTORY for a confirmed rollback of first creation.

## Operation evidence and explicit migration

All nine manifests are checked against the 4.6.1 `shared/agentWorkflow.ts` data. Ordinary catalog work needs no Epic connection. Device, Verse, session and build manifests that have no UTM mutation domain issue no UTM token. They describe agent-side work and never run editor commands. An external operation requires a successful manual matching Workflow check in this window within 60 seconds, complete project agreement and all required Epic capability and schema claims. The returned external evidence is labelled agent-reported. No token survives project close, activity timeout or a foreign revision. The server declines a nonempty requestedScope it cannot enforce. A full migration cannot be downgraded.

For explicit, owner-approved partial work use `catalog-only-migration`, mode `catalog-only` and `approval` with `approved: true` and a nonblank confirmation. A migration needs a separate preflight, the correct activity, and a confirmed 4.x semantic parity table. It preserves unmatched records. Deleting a parent requires explicit approval of all its alternates too. The public identity operation is `adopt_existing_identity`. Keep every existing stable ID. For new rows include an explicit ID in the patch, then use it in the parity table. Supply the exact legacy module configuration when correcting provisional defaults. All affected identities must be accounted for, including storefronts. An explicitly issued override cannot be repurposed. Ordinary CRUD and preset import cannot adopt identities.

1. Inspect `tests/adoption-req.json` for a self-contained 4.x-format example. Validate with `utm migration-preview tests/adoption-before.fixture tests/adoption-req.json`. This returns the proposed catalog, field review, generated Verse, source and effective identity evidence. No file writes.
2. For HTTP call `apply_catalog_patch` with `migration.mode` set to `existing-project` and `dryRun: true`. Without mutation context this only previews. To request desktop review send the same dry run with the migration activity, preflight token and current expectedRevision. Keep sending heartbeats.
3. In Agent access the owner chooses **Review migration**, checks the descriptor, changed modules, retiring keys, expanded public paths, reported gameplay evidence and field differences, then **Allow draft migration**. Decline and revoke are available. One exact set of operations and terms may be applied within 30 seconds or the remaining lease, whichever is shorter.
4. Repeat with `dryRun: false` on the same activity, project and revision. Check the returned snapshot. Any altered request, other caller or stale revision fails. Request the separate one-use desktop save approval and confirm the saved revision. Review approval itself writes no Verse. The recovery journal retains the exact approved operations and parity data for revalidation. It excludes transport and preflight tokens. Keep this local project evidence private.

For external acceptance separately verify actual live editor identity, unchanged public paths, device wiring, Verse compilation, gameplay callers and persistence. Catalog-only migration leaves those tests open. The previous native live acceptance predates these HTTP and UI changes.

## Interoperability checks

Project HTTP exposes the 28 tagged tool names plus `utm_lab`, `utm_templates`, `utm_diagnostics` and `utm_changes`. The shared-session test uses two independent clients and the recorded 4.6.1 JSON shape. It checks caller ownership, an incorrect project, an outdated revision, an unauthorized save, an approved offer added to the visible draft and human undo. The desktop never asks an agent to modify project storage directly.

For offline automation use the [CLI contracts](CONTRACT.md). In a source checkout `python tests/native_pair.py --stdio-sdk SDK_ROOT` exercises the extracted CLI through the 4.6.1 SDK in both read-only and reviewed export mode. The SDK is a test dependency. The separate Windows Studio check adds both HTTP routes and the packaged GUI.

## Original desktop harness

Run the Windows release build and use a disposable SDK directory containing the 4.6.1 lockfile version of @modelcontextprotocol/sdk (1.32.1). From next run `./desktop/http-smoke.ps1 -Build release -SdkRoot PATH` and repeat with `-First`. The first test compares two actual SDK clients with native controls, a human undo, stale and foreign calls and a separate save approval. The second starts with an existing empty managed file, performs CRUD and membership operations, checks the integration surface, saves and compares the generated source with its recovery copy. Both use synthetic package-presence files to check reference resolution without claiming Texture2D verification. A first managed file with asset references still requires the authenticated editor path. The test uses UI Automation only on the disposable project and its own PID.

## December 29 Windows acceptance

Use `studio/mcp-smoke.ps1 -Case standard`, then `first`, `absent`, `migration` and `custom` with the locked test-only 4.6.1 SDK directory. The maintained app uses the shared desktop library. The Windows tests exercise a legacy URL and project-specific URL at the same time, scoped writes, an actual pending human price edit, redaction, missing evidence, two approvals, decline, tampering, stale and foreign calls and byte-exact recovery on disposable files. All five cases passed with the unpacked Windows pair. The custom case uses a non-default managed Verse filename. The migration produced the original 98,146-byte 4.x output with ten identity records and six retired keys, then restored the exact 96,729-byte input. `tests/tagged_adoption.py SDK_NODE_MODULES --cli target/debug/utm.exe` executes the synthetic fixture from the 4.6.1 commit as an independent reference. Production binaries have no Node or SDK dependency.

## Local agent skill

The Agent access page includes an offline reader and a separate **Set up skill** action. Choose Codex, Claude Code or Cursor to inspect only the UTM guide in that client's home directory. Installation never enables a server, alters client configuration or changes a project. Review the destination, file list and manifest before confirming. Use **Open folder** to reveal an installed verified copy. Copy the path if there is no system file browser.

For automation use `utm skill inspect codex`, `utm skill inspect claude` or `utm skill inspect cursor`. This is read-only. A non-empty `action` and its `review` value describe a single transition. Supply both in `utm skill install codex --review REVIEW` or the corresponding `update`, `restore` or `remove` command. A fresh query is required if the observed state changes. `utm skill read SKILL.md` returns the embedded instructions and `utm skill read references/verification.md` returns the named guide chapter.

The previous verified native guide can be updated even when the original 4.x recovery slot is occupied. UTM keeps that slot and archives the previous native tree separately. Restore returns to 4.x in this case. Unknown bytes or a modified backup block the operation. The printed review value changes with the contents of either position.

The folders are `~/.agents/skills`, `~/.claude/skills` and `~/.cursor/skills`, each with the original `uefn-transaction-manager` directory name. The ten documents are compiled into the app. The 4.6.0 and 4.6.1 installation format and pinned fingerprints are recognized. An update retains the previous guide under `.utm-skill-recovery` outside `skills`. Restoring that version or removing the current one retains the displaced files. Unexpected entries, linked files, a stale review or changed instructions prevent replacement. The same project-scoped authorization is still required for agent operations.

## Starting from an offer template

Studio, the CLI and both MCP transports read the same five definitions. A list request has no side effects. The templates copy the 4.6.1 item fields, flags, limits and bindings. The name, unclaimed keys, project icon folder and real disclosures come from the current context.

```json
{"template":"timed","name":"Ridge Pass","priceVBucks":450,"durationDescription":"Access lasts 48 hours from purchase."}
```

Save the example as `request.json` for a disposable catalog and run `utm template-preview catalog.json request.json`. Use `utm templates` for the list. With MCP, call `utm_templates` with an empty object or the same request. An invalid or missing disclosure stops the request. Check that the game implements its promised behavior.

- Project HTTP clients receive a revision and one typed `agentOperation`. Use it in `apply_catalog_patch.operations`. Begin with the ordinary dry run, recheck the revision and use the full activity and preflight flow for an approved mutation. The server chooses the row ID. Use the resulting ID to edit storefront membership.
- Offline stdio uses the returned native `operations` in `utm_patch_preview`. Export requires a separate proposal and an explicitly selected output. No editor or save occurs during template preview.
- The desktop combines the offer and the **Show in All Offers** choice in a single undo step. A placeholder reference needs a real Texture2D check before sync.

## Compare a proposed change with a known result

For several expectations, request `utm_lab` with `action` set to `matrix`. Use [the selection format](QA.md#save-the-same-cases-from-a-script) with `record_matrix` on the same project and compare the returned revisions. A mismatched revision requires a fresh run. This read-only call can return a set for review without installing it into the creator’s saved checks.

Read `get_project_context` first and note the project and revision. In an approved session, call `utm_lab` with `{"action":"record","scenario":{"offerId":"pass","delivery":"direct","outcome":"cancel"}}`, substituting the correct offer ID. Keep the returned `suite` separately from project data. After a reviewed edit, call `utm_lab` with `action` set to `check` and the original `suite` object. Look at the returned revision and each changed or unavailable case. A changed price and zero simulated spend can both be correct after a canceled prompt. A stale listing can no longer be tested.

To evaluate an edit, include a native `operations` array with `action` set to `check`. The tool runs those operations in memory, validates the result and returns the projected report, `dryRun: true` and a `projection` with current counts, `newlyAffected` and `resolved`. Use [the transition list](CONTRACT.md#replay-a-saved-result) to identify which specific checks change, including repairs and new differences that cancel out in the totals. The revision identifies the unchanged shared draft. A projected comparison cannot authorize a subsequent mutation. Use the normal activity and caller-bound preflight for that step.

Both calls are read-only. A tool can neither change the desktop's local check collection nor approve a new expected result. The desktop user can import the returned set in **Test bench → Saved checks** and review the changes. The [CLI and Studio guide](QA.md) describes the same file format, size limits and exit codes. Keep simulated inputs free of real player details.
