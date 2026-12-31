# Checking a draft

Open **Validation** to filter blocking errors and suggestions. Inspect moves focus to an offer field or opens the storefront. The inspector checks your changes after a short typing pause. The generated character counter includes duration and paid-random disclosures, including odds inherited through an alternate offer or nested bundle. The working draft and the agent revision change only when you apply an edit.

**Damaged catalogs** can be repaired one record at a time. Only updates to fields with existing problems or the corresponding storefront membership are allowed during repair. Each accepted step removes at least one error and may not add an error, move one to a different record or change a published identity. Undo is available. Invalid drafts cannot be generated, exported or sent to a project. A first project without any entitlements can create an empty device scaffold. It still reports an empty-catalog error for purchase readiness. Duplicate or missing record IDs require a trusted recovery copy.

Restoring a valid draft does not remove the protection on a modified, malformed or irreproducible managed source. If a source cannot be reproduced byte for byte, export the repaired catalog to a **new** file and resolve the source conflict separately. Do not overwrite handwritten Verse.

**Runtime bundles** use direct purchase methods. Switching a listed bundle to runtime pricing, runtime quantity or fill-to-max shows the storefronts the bundle will leave. Accepting removes those placements and updates the offer in a single draft transaction. Cancel keeps every placement. Switching back to fixed quantities does not silently add the bundle to any list.

## CLI and agents

`utm validate CATALOG` returns `issues`, `warnings`, `valid`, `draftValid` and per-record `generatedLengths`. The fields also appear through `validate_catalog` and `utm_validate`. A review suggestion is never proof of approval by Epic. No text is sent to a service.

`utm repair-preview CATALOG FIX.json` takes a single edit and returns the proposed catalog, resolved issues, remaining validation and a structured review. It makes no file changes. A price correction looks like this.

```json
{"op":"update","group":"entitlements","id":"pass","value":{"priceVBucks":450}}
```

General patch, batch and agent preflight still reject invalid input. An interactive repair cannot change public names. A sparse public identity stored by an earlier generator produces `inherited_identity` and retains its inherited stems. Explicit adoption still requires the complete identity. This is a deliberate compatibility distinction from the strict 4.6.1 project validator.

## Verifying the rules

Run from the next directory.

```text
cargo test --locked -j 1
cargo build --locked -j 1
python tests/tagged_validation.py --offline --cli target/debug/utm
```

On Windows use the `.exe` suffix. To compare against the actual tag in a development checkout, replace `--offline` with `--modules PATH_TO_TEST_NODE_MODULES` containing the legacy tsx test runner. The reference path extracts the committed source from 6f5d504d into a disposable directory, never invoking an installed application. The offline path compares the same candidates with the recorded outcomes. `python tests/capture_rules.py` compares the local vocabulary to the 4.6.1 constants and the compact ASCII review projection captured from Python UCD 14.0.0. Use that interpreter for the exact regeneration check. The shipped binaries need neither interpreter.

The 35 cases compare a selected rule and severity per fixture and overall valid/invalid status. They cover numeric, character, configuration, protected identity, language, quantity, depth, placement and disclosure failures. They do not assert identical rule strings for every possible input. `studio/capture.ps1 -Mode checks -Name checks` and `checkscompact` run the actual editor controls against `tests/validation_fixture.py` with the acceptance feature. The same two workflows are included in the Linux runner.

