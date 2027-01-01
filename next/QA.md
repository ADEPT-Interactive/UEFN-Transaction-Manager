# Test a transaction design on your machine

Open a project, managed file or local catalog. You can also open the included example. Review any unsaved field edits and choose **Apply** first. The catalog, storefront, tests and coding tools use the same applied draft. The source stays unchanged until you approve a separate write.

## What can a player see?

In **Store preview**, pick All Offers or a focused storefront. Choose a synthetic age, country, platform and inventory. Open a listing to see its description, quantities, price and eligibility. Switch to a different storefront to check placement and ordering. For a direct-only helper, use Test bench. When a runtime price or quantity is required, supply it explicitly. A missing input is never a free item. Follow the ownership and capacity reasons back to the relevant item or restriction.

This preview represents the catalog definition. It does not reproduce a console purchase screen, query player data, call Epic, collect telemetry, assert regulatory compliance or simulate exchange rates. Country and platform matching uses the rules declared in the project. Epic can apply further account, regional or platform constraints. See [In-Island Transactions Restrictions](https://dev.epicgames.com/documentation/fortnite/in-island-transactions-restrictions-in-fortnite).

## Where could the economy fail?

**Economy audit** compares the selected bundle with its constituent offers and shows whether a listing has a path into a store or through a direct helper. A direct helper may be intentional. Unknown runtime values stay unknown. Compare quantities and shared inventory before changing a price. Follow a connection on the graph or an issue link to inspect the source row. Check **Validation** separately for generation errors, asset paths and unresolved restrictions. Package presence alone cannot prove the class of a texture.

Epic documents the real item, offer and nested bundle constraints in [Creating Items and Offers](https://dev.epicgames.com/documentation/en-us/fortnite/creating-items-and-offers-in-fortnite). A generated source file can reference assets or device wiring that only the editor can verify.

## How does a transaction change inventory?

Use **Test bench** to replay one result or run the matrix. A success, cancellation, error, duplicate prompt, inventory-first change, missing inventory change, restoration, removal or failed consumption is a chosen scenario. The event order is a test of the managed device design. It is not an Epic error-code API. [BuyOffer](https://dev.epicgames.com/documentation/fortnite/verse-api/unrealenginedotcom/marketplace/buyoffer?lang=en-US) gives Verse a success result. Observing inventory changes, handling previously held items and preventing duplicate grants are separate concerns. Inspect the generated device logic under Verse studio. Follow [Epic's test guidance](https://dev.epicgames.com/documentation/en-us/fortnite/in-island-transactions-best-practices-and-debugging-in-fortnite) for actual environment acceptance.

## Compare a group of listings

Open **Test bench → Matrix**. Choose **Run matrix** for the catalog or enable **Selected listing only** to inspect one listing. This tests direct Verse helper behavior. Use **Scenarios** to check a particular storefront. Your editable scenario and the matrix keep separate selections.

- Filter by **Passed**, **Blocked** or **Failed**. A blocked case could not exercise its outcome. A capacity check passes when a full inventory correctly prevents another grant. A dash means the case does not apply.
- Press **Ctrl+F** to find a listing or Verse key. Arrow keys move between results. **Page Up** and **Page Down** change pages. **Ctrl+Home** and **Ctrl+End** reach the ends of the filtered set.
- Choose a cell to replay its exact player, starting inventory and event trace. **All results** returns to the same cell. Choose **Load in scenarios** only to replace your editable inputs.
- Choose **Save cases**, then select outcomes and listings. On long lists the current page starts selected. **All matching** includes other pages of the filtered results. Only passing cases can be added together. Inspect a blocked case individually to save its expected refusal.
- Choose **Review checks**. Open a row to see the inputs, public Verse key, expected inventory and events before committing. Existing scenarios keep their original expectations even if the price changed. **Back to cases** keeps your selections for revision. Canceling or revising discards the old approval. After confirming, **Undo change** reverses the whole addition.

**Saved checks** can find a name, listing ID, Verse key, simulated outcome, country, platform or changed field. Arrow keys follow matches. **Enter** moves into the result. **Escape** clears the search while the list or search box has focus. A search or filter never changes the contents of an export.

## Catch a change before saving Verse

In **Test bench → Scenarios** choose the source, listing, outcome and test player. Use a storefront to exercise its actual membership or **Direct Verse helpers** for runtime inputs. Choose **Run scenario**, then **Save check** in the event trace. Give the check a name you will recognize, such as “A returning player cancels the pass”.

1. Apply a price change in Offers, then return to **Saved checks**. The comparison runs against the applied draft. **Changes** also shows a summary and links to the affected checks. **Changed** lists each previous and current value. **Cannot run** means an input no longer resolves, such as a retired offer. It never counts as a match.
2. Choose **Inspect listing** to review the offer or **Replay** to rerun the original inputs. An unspecified age, platform or region stays unspecified. The comparison ignores display copy but checks identifiers, pricing, items, eligibility, simulated spend, final inventory and event order.
3. If the change was intentional, choose **Use current result** and review the differences. Only this check changes. **Undo change** restores the last check edit. The main toolbar undoes a catalog edit separately.
4. **Export JSON** writes a new local file. **Import JSON** first previews the additional checks. Repeated inputs, a changed file or a stale window stop the edit. Review files before sharing. They contain test names, stable identifiers, synthetic player settings and expected observations.

Checks are scoped to this computer, the opened catalog and the managed filename. Untitled drafts keep them in memory. Export before closing an untitled draft or moving a project. One set holds up to 64 checks and 512 KiB. No check spends currency, reads a real player or writes to the island.

## Reproduce a case

Use synthetic values only. IDs are stable catalog IDs, distinct from localized names and Verse identifiers. Get them from the audit or a saved catalog JSON. For example, replace `offer-id` and `item-id` below with the chosen listing and entitlement.

```json
{"country":"CA","age":20,"platform":"Windows","inventory":{"item-id":1},"offerId":"offer-id","outcome":"cancel","delivery":"direct"}
```

```text
utm lab audit catalog.json
utm lab preview catalog.json player.json
utm lab simulate catalog.json player.json
utm lab matrix catalog.json player.json
utm lab record catalog.json player.json > pass-check.json
utm lab check revised.json pass-check.json --fail-on-change
utm batch catalog.json prices.json > proposed.json
utm lab check catalog.json pass-check.json --patch proposed.json --fail-on-change
utm diff original.json revised.json
```

The record command writes UTF-8 JSON to standard output. Redirect it to a **new** file using a UTF-8 shell, such as PowerShell 7 or Bash. Check accepts that result or a set exported by Studio. With `--fail-on-change`, a match exits 0, a changed or unavailable result exits 1, and invalid input exits 2. Omit the flag to receive a report without failing a job for differences.

All seven lab actions are available through `utm_lab` over stdio and the desktop's authorized project endpoint. Call `utm_lab` with `action: "record"` and a `scenario`, then send its `suite` object with `action: "check"` against the current draft. Agent calls do not save checks on your computer. The HTTP tool `utm_changes` reads the current field changes and action history. Verify the revision and project before requesting any mutation. Keep credentials and endpoint secrets out of bug reports.

### Save the same cases from a script

Use the same synthetic player in both calls. For a matrix, omit `delivery`, `storefront` and `outcome`. Select distinct `offerId` and `case` pairs from passed rows. For example, the following selection works with `tests/catalog.json`.

```json
{
  "scenario": {"country":"CA","age":18,"platform":"Windows"},
  "cases": [
    {"offerId":"pass","case":"cancel"},
    {"offerId":"box","case":"success"},
    {"offerId":"pass","case":"capacity"}
  ]
}
```

Save this document as `selection.json` and use a new output path.

```text
utm lab record_matrix tests/catalog.json selection.json > checks.json
utm lab check tests/catalog.json checks.json --fail-on-change
```

For `utm_lab` add `"action":"record_matrix"` alongside `scenario` and `cases`. The tool reconstructs all selected cases in order from the current draft, with no changes to the catalog or desktop check set. Preserve its `suite` and compare using `action` set to `check`. When working over project HTTP, compare the revision returned by the matrix and recording requests. Discard the recording if the draft changed. Invalid, duplicated, inapplicable, blocked or failed selections reject the entire call. For a single expected block use `record` with the exact scenario.

## Review an economy change

Open **Changes** and choose the comparison point. A batch or catalog import preview runs saved checks against the proposed values before applying the edit. **Newly affected** counts previously matching tests that change or can no longer run. **Restored** counts previously failing checks that match again. The totals can stay the same even when different tests fail.

Open an affected check before applying to compare its saved expectation with the applied draft and the proposed edit. **Changed again** marks a result that already differed and would change further. **Already different** marks a result unaffected by this edit. The filters let you review the entire list. An explicit runtime price is independent of the catalog fallback. Check labels stay out of copied change reports.

Expand a record to see previous and proposed fields. Check the generated Verse diff, including any public identifiers or module names. Import a JSON proposal or choose listings and preview a price adjustment. Filter by name, ID or Verse key. **Select shown** and **Clear shown** only affect visible rows. Hidden selections still count toward the adjustment. The range hint covers every selected listing.

Use **Back to prices** to revise a plan without losing the filter, selected rows, amount or price mode. Returning to the review recalculates its effects. A replacement proposal invalidates the old confirmation, even on an unchanged draft. **Cancel** leaves the draft untouched.

For the CLI, a price plan has exactly three fields, for example `{"ids":["offer-id"],"action":"adjust","amount":-50}`. The CLI prints a dry run. In the app, apply the reviewed proposal to the same revision, undo or redo as one edit, then review again before sync. A concurrent edit invalidates a preview. Recalculate it against the latest draft. Recovery of a disk write is separate from undoing a draft edit.
