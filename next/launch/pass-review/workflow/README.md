# Review an offer before it reaches a project

The example is a local catalog with seven entitlements, one alternate and one bundle. [catalog.json](catalog.json) reconstructs the built-in Summit Isles sample from the frozen Rust definitions. The names of the synthetic textures are placeholders. This kit contains no project, account data or linked assets.

**Match the Studio rows to the agent requests.** Studio displays the Verse key under each listing. Use the offer ID for a tool call and the shared entitlement ID for inventory. Keep both Verse keys intact.

| Listing | Verse key in Studio | `offerId` in `utm_lab` | Item counted in `inventory` |
| --- | --- | --- | --- |
| Expedition Pass | `expedition_pass` | `expedition_pass` | `expedition_pass` |
| Weekend Pass | `weekend_pass` | `weekend` | `expedition_pass` |

To test an owner, send `{"expedition_pass":1}` as the inventory for either listing. An inventory keyed by the alternate offer would test the wrong condition.

## The question for a coding agent

> Work only on the supplied Summit Isles catalog. Keep the input and saved expectations unchanged. Compare the same Expedition Pass with empty inventory and with one pass held. Find the alternate listing that grants the same item. Record the three specified checks once. Compare a 50 V-Buck increase across all listings and a separate Expedition Pass price of 700 against that original set. Report changed fields for each outcome, the unchanged control and any uncertainty. Recheck the baseline after each preview. Stop on a changed source, unexpected result or write. Do not apply or export a catalog, generate files in an island, call an editor or use real player data.

## In Studio

Use a disposable example with no saved checks. In a workspace with existing checks, keep them. The totals below describe only this three-check set.

1. Open **Explore Summit Isles → Test bench → Matrix**. Leave **Selected listing only** off. Open the player button showing the platform, country and age. Set Windows, Canada, age 18 and no items. Choose **Use player → Run matrix**. Look at **Buy** for `expedition_pass` and `weekend_pass`. Each test starts independently. Both pass.
2. Open the Expedition Pass Buy cell. Compare **Buy** with **Capacity**. Buy starts with zero held and grants one. Capacity starts with one held and grants zero. Its green **Passed** means the guard worked. Switch traces, then choose **All results** or press Escape to return to the opening cell.
3. Open the player button, turn **Owned** on for Expedition Pass and choose **Use player**. Run the matrix again. Under **Blocked**, open Weekend Pass. **Buy attempt** shows **Already owned**. Both offers grant the same durable item. Compare Capacity again. The two cases now start with the same inventory. Press Escape to return to the same blocked cell, even though the Capacity result falls outside that filter.
4. Open the player button and choose **Reset player**. In **Scenarios**, use **Direct Verse helpers** and create the three rows below. Choose **Run scenario → Save check** for each. Keep the starting inventory empty for each check.

| Check to save | Listing and input | Expected price | Simulated spend | Granted |
| --- | --- | ---: | ---: | ---: |
| Pass · canceled prompt | Expedition Pass · Cancel prompt | 750 | 0 | 0 |
| Pass · first purchase | Expedition Pass · Successful purchase | 750 | 750 | 1 |
| Concurrent prompts | Prism Shards · Set inputs to 800 · Concurrent prompt | 800 | 800 | 1 |

5. In **Changes → Edit prices**, select all nine listings. Choose **Add or subtract**, enter **50** and choose **Review changes**. Read the proposed results. Two checks would change. Prism Shards still uses the explicit price of 800. **Cancel**. The draft remains at 750.
6. In **Offers**, set only Expedition Pass to **700** and apply it to the draft. Open **Changes** and expand the affected checks. For the first purchase, the listing price and simulated spend are both 700. For cancellation the listing price changes, while spend stays zero. No check should be unavailable.
7. Leave the saved expectations alone. Use **Undo** in the main toolbar to restore the catalog. **Saved checks** returns to three matched. The separate **Undo change** in Saved checks manages the expectations themselves. Nothing in this exercise needs a sync.

The paired controls and **Buy attempt** wording belong to the [private successor](../README.md). The earlier captured run establishes the independent Buy cases, the price edits and Undo. The new comparison has only been tested in an isolated browser with synthetic inputs.

## Read-only command line

The following is a recipe for a future authorized run of the private CLI. It did not run during preparation of this kit. In a **new disposable copy** of this folder, use an approved CLI on your path and a UTF-8 shell. Use a fresh filename for the recorded set. In Windows PowerShell 5, plain redirect may produce UTF-16. Use PowerShell 7 or Bash for these examples.

```text
utm lab simulate catalog.json new-player.json
utm lab simulate catalog.json owner.json
utm lab record_matrix catalog.json selection.json > recorded.json
utm lab check catalog.json recorded.json --fail-on-change
utm lab check catalog.json recorded.json --patch preview-plus-50.json
utm lab check catalog.json recorded.json --fail-on-change
utm lab check catalog.json recorded.json --patch pass-700.json
utm lab check catalog.json recorded.json --fail-on-change
```

The two proposal calls intentionally omit `--fail-on-change` so a review can read the differences. Every baseline check should exit 0. With that flag a difference or unavailable result exits 1 and invalid input exits 2. Stop on any failed baseline. The operations files describe two independent alternatives. Never use the first result as the second input.

## Read-only MCP

Run the approved client in stdio mode on the disposable copy of `catalog.json` using `utm mcp ABSOLUTE_PATH_TO_CATALOG_JSON`. Leave export disabled. Use your existing SDK for initialization and tool calls. In the adapter below, `call(tool_name, arguments)` returns the tool's decoded `structuredContent` and raises on an error. No connection secret belongs in this folder.

```python
from agent_review import review
summary = review(call)
```

[agent_review.py](agent_review.py) asks `utm_snapshot` for the exact sample and uses only `utm_lab` for the rest. It compares both inventories, verifies the alternate, records three expectations, tests each proposal and rereads the unchanged baseline and source. It also performs the separate owner check below. Running the file by itself prints the inputs. It does not start UTM. The [25 adapter tests](test_agent_review.py) use deliberately synthetic replies. Native acceptance of this new recipe remains open.

| Tool action | Input |
| --- | --- |
| `simulate` | Put [new-player.json](new-player.json) and [owner.json](owner.json) in `scenario` on two separate calls. |
| `matrix` | Keep age, country, platform and inventory from each input. Omit delivery, outcome and offer ID to compare all listings. |
| `record_matrix` | Add `"action":"record_matrix"` to [selection.json](selection.json). Save the returned `suite` unchanged. |
| `check` | Send that `suite` by itself, then with `operations` from [preview-plus-50.json](preview-plus-50.json) or [pass-700.json](pass-700.json). Read `projection.transitions`. |
| `check` | Omit `operations` again after each preview. Compare every result to the original report. |

## Extra ownership check for the agent

This is a **new proposed regression test**. It stays separate from the three results in the recorded example. Record [owner.json](owner.json) with `utm_lab` action `record` and reuse that one recording against the same two price proposals. A blocked Buy never qualifies for a bulk selection of passed cases. The explicit recording captures the expected refusal.

Require one pass still held, no prompt result, no grant, zero simulated spend and a reason of `already_owned`. The only permitted difference in either preview is the listing price. Recheck the unchanged baseline after each proposal. The script stops if the owner becomes eligible, loses the original pass or receives an extra item.

## Review criteria

| Saved check | Proposed all-listing increase | Proposed single edit |
| --- | --- | --- |
| Cancellation | Listing price 750 → 800 | Listing price 750 → 700 |
| First purchase | Listing price and simulated spend 750 → 800 | Listing price and simulated spend 750 → 700 |
| Concurrent prompts | Unchanged | Unchanged |

All three start as matches. A successful review shows two **introduced** differences, one match, no unavailable checks and no changes in held quantity. If the offer ID, grant count, spend on cancellation, scenario or source differs, preserve the original expectations and investigate it.

The film’s short PineRidge sequence is an independent project-scoped HTTP test. Do not use that project's ID or revision for this sample. For an authorized desktop session follow [the shared-agent contract](../../../AGENTS-HTTP.md). Read the project and revision, discard stale previews, and require the documented preflight and owner approvals before any write.
