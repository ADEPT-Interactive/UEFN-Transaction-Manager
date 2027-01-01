# Review an offer with two starting inventories

This private Studio successor adds an inventory comparison to **Test bench → Matrix**. The [agent walkthrough](workflow/README.md) includes a fictional catalog, two test players, two alternative price changes and a rollback exercise. The [launch copy](COPY.md) is a draft for the separately recorded 32-second cut.

## What the reviewer should see

| Starting state | Buy | Capacity |
| --- | --- | --- |
| Expedition Pass, none held | One granted. The purchase scenario passed. | Starts with one held. Zero granted. The guard passed. |
| Expedition Pass, one held | Already owned. The Buy attempt is blocked. | Zero granted. The guard passed. |
| Weekend Pass, one Expedition Pass held | Also blocked. Both listings grant the same item. | Zero granted. The guard passed. |

The comparison uses two results from the same matrix run. It shows the held quantity, limit, reason and granted units. Each bundle item has its own count. A passed guard means that the expected refusal occurred. A blocked attempt did not exercise a successful purchase. Check the event trace to see whether a prompt ran.

Select a side to replay its events. Use **All results** or Escape to return to the opening cell. The active filter and keyboard position survive a switch to an otherwise hidden sibling. To change the editable player, use **Load in scenarios** and review the confirmation.

## Offline verification

Use Python 3.11+, Git and a recent Node interpreter in the repository root. The interpreter runs development checks only. This exercise starts no native application and has no package installation step.

```text
python -B next/launch/pass-review/check_successor.py --dom
```

1. The command syntax-checks the edited scripts, runs the original 44 renderer assertions and 25 synthetic adapter tests, and compares the five request fixtures and the two listing references with the walkthrough.
2. Open `next/target/ownership-offline/inventory.html` locally at 320 and 520 CSS pixels. Verify 292 DOM checks at each width. The original driver exercises both themes, the alternate offer, the multi-item bundle and an injected failure.
3. Open `next/target/ownership-offline/review-flow.html` at the same widths. Verify 81 flow assertions at each width. This driver includes the two new Studio acceptance sequences and the actual keyboard, trace and saved-result rendering paths. It also tests prompt refusal, partial inventory, missing player details, explicit restrictions and stale replay responses.

The pages isolate renderer code with synthetic inputs. Redraw, application dialogs and native communication use a test host. The adapter uses synthetic tool replies. These checks cannot establish native behavior, editor connectivity, platform compatibility or real transactions.

## Source boundaries

The frozen archive is `0b4eb0c0319488d132275f2784019f8d5ca22c47eb3f07f405ef3b1e229cbbe2`. Its 338 manifest entries and modes are anchored at `dd51f39e4e9f1800eb9eb393c202335ec480cb22`. The verbatim three-file patch is commit `d1cef611fbc1d85bcd2414572f4d2e81cbf6c738`. Subsequent changes correct the acceptance selectors, align blocked-attempt labels in related views and include this offline exercise. The original film, archives and capture kit stay separate.

The next authorized product check is a new successor build running `lab`, `labmedium` and `labcompact`. Check focus and reading order with an actual keyboard and screen reader. Independently run the new read-only recipe with an approved CLI and stdio client. The recorded review and this branch have different evidence.
