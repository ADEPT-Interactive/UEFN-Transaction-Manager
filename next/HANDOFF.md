**Status, 29 December 2026.** These design and early rehearsal notes preserve the original 4.x assumptions and tests. See [private migration tests](MIGRATION-TESTS.md) for later DPAPI persistence, approved handoff, revocation and rollback. For a native side-by-side evaluation use [the recovery guide](MIGRATION.md). The installed path still needs a real, isolated registration test. No public update has been activated.

## Private editable continuation

After the review described below, the isolated host can call bridge/resume.cjs to record consent in a new file and pass the receipt digest through trusted host state. It checks the manifest pin, lane, descriptor, bytes, legacy generation, source, settings and rollback state again before launching a sidecar. The native client independently reopens both files, verifies the snapshot pin and regenerated Verse against the project and retains preference data in memory. A nonce and PID bind the reply to the new process. An exclusive opening marker remains on a crash. Stale inputs, interrupted launches or missing trust select legacy. A changed managed file requires a fresh review. No code installs a persistent default or writes a public manifest. The private test keeps the trusted digest in the parent process. A protected durable trust store and reviewed recovery UI remain release gates. Native editing and undo do not establish full preference UX or safety of concurrent legacy editing.

# Native migration and verification

The private host copies only project-scoped storage via bridge/export.cjs. It pins the package manifest outside renderer control, stages an inert pair with the existing Rust handoff command and exports into a dedicated sibling of the journal. The CLI always recommends legacy. A separate, read-only desktop review returns a fresh nonce, process ID and SHA-256 of its exact snapshot and generated Verse on the inherited output pipe after the Verse view opens. The host checks the process exit, proof, pinned bytes, input files and current renderer again before and after confirmation. A successful response is a one-session review receipt. No persisted switch or production updater activation is enabled.

From next, run the Windows commands below against trusted archive copies. Do not use installed files. The helper test creates a throwaway profile, retains its own copy of the original directory and tests the unmodified tagged replacement helper independently of the production URLs. Its temporary bridge host injects an automated confirmation restricted to the test harness. Never distribute that hook.

    python desktop/compare.py PORTABLE.zip --export
    python desktop/compare.py PORTABLE.zip --bridge
    python desktop/compare.py INSTALLER.exe --bridge --extracted PATH_TO_7ZA

The extracted case never executes the installer. It verifies the pinned SHA-256 and embedded 146-file payload, runs a private copy of the real legacy renderer and requires the installed channel without a portable marker. It cannot establish NSIS registration, actual installed state preservation, publisher checks or shortcut repair.

# Offline handoff rehearsal

The default Rust build includes the `handoff` feature. Use a disposable private directory and synthetic clients for rehearsal. Every successful command reports `"launch":"legacy"`. Treat an error or missing result the same way. This command never launches an executable, changes the launcher preference, writes to an existing project file, removes a backup, or contacts an update service.

## Run from the staged Rust executable

Use the same binary and absolute inputs for both invocations. The legacy executable is read only to record its location, size and SHA-256. The Rust executable identifies itself through `current_exe()`.

```text
utm handoff prepare ROOT SOURCE.verse PREFS.json LEGACY_EXE
utm handoff verify ROOT SOURCE.verse PREFS.json LEGACY_EXE
utm handoff verify ROOT SOURCE.verse PREFS.json LEGACY_EXE --saved-binding REVIEWED_GENERATION
utm handoff status ROOT
utm handoff rollback ROOT
utm handoff recover ROOT NEW_DIRECTORY
```

* Choose a **new** ROOT in an existing private parent outside both install trees, updater cleanup paths and the project. Immediate source and executable directories and their descendants are rejected. On Windows keep the parent restricted to the current user because new files inherit its ACL. Unix directories request 0700 and files 0600. Only use trusted local directories without aliases, junctions or concurrent external writers.
* Supply the managed Verse file and a decoded, sanitized export of one project's storage. The smallest preferences file is `{"config":{"generateStorefrontBinding":false}}`. Include the actual binding choice, project settings, drafts and dismissed warning IDs when present. An absent binding flag means false. Top-level and config keys are screened. Draft content is preserved verbatim, so the exporter must exclude credentials and unrelated data before this step. Never supply an entire browser profile. Each input is limited to 16 MiB and the resulting snapshot to 64 MiB.
* Run prepare once. It creates a lock file, flushes `01-plan.json`, saves byte copies in `original.verse` and `preferences.json`, creates `native.snapshot` and flushes `02-staged.json`. The generation is the SHA-256 of the plan, including the recovery path, input paths, client identities, native version and content hashes. Journal operations take an exclusive OS file lock. Keep the project frozen across invocations.
* Run verify in a fresh process. It reconstructs the expected plan and snapshot from the inputs, checks the copies, decodes the snapshot and embedded backup, compares the full catalog and preferences, checks for draft and module conflicts, runs core validation and compares the entire regenerated Verse byte for byte. Line endings count. A review result identifies conflicting fields or the first differing byte and hashes. Unsupported generation, missing files, tampering and malformed records can return errors. Only a match yields `03-reopened.json`. Repeat verification rechecks inputs even when a receipt already exists.
* Status reports marker presence only. A historical receipt can outlive its inputs. Rollback creates a permanent stop marker for this generation, including when staging was incomplete. A torn stop marker also blocks verification. Keep incomplete directories for inspection and use a new ROOT after resolving any problem.
* Recover checks the original and preference copies against the plan and writes and rereads both in a new directory. This works after rollback or loss of the source files if the plan, lock and copies survive. Choose a fresh destination outside managed trees. No files are merged into the project. An interrupted recovery can leave partial output, so retry in a different directory. Keep subsequent native drafts separate.

## Remaining release gates

This is local integrity evidence from the CLI. A local writer can replace records, and a CLI reopen cannot attest to a successful UI session. The bridge must still verify publisher and package trust, version and revocation, reserve space, stage immutable sidecars, coordinate project-wide locks and obtain opt-in. It must independently authenticate a one-use UI acceptance bound to this project, version and generation before any atomic preference switch. Preserve the legacy launcher and recovery copies throughout. See [the bridge protocol](LEGACY-BRIDGE.md) for installer, channel and real-client acceptance requirements.

## Private two-lane payload staging

Use utm handoff stage-client NEW_DIRECTORY windows-portable|windows-installed LEGACY_EXE MANIFEST APPROVED_SHA256. The operator must obtain the pin independently from a trusted review. This command does not authenticate a network download. The manifest format is utm.native.1 with lane, arch (Rust target architecture), version equal to the running bridge version and files entries for utm.exe and utm-desktop.exe. Each entry has size and sha256. Sources are siblings of the manifest. Only those fixed names are staged. The legacy application remains selected. A missing portable marker is insufficient to prove NSIS registration. No registry, shortcut, updater or executable launch authorization is granted.

tests/handoff.py exercises both layouts using real locally built Rust clients. Its optional ZIP argument checks the known archived 4.6.1 digest and uses its actual portable marker and executable without running the old application. Installed mode uses a sentinel. Six fresh-process cases passed. The real bridge still needs the legacy UI exporter, independently authorized manifest delivery, installer identity checks, user acceptance, switch and fall back on failed startup.
