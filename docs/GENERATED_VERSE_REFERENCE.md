# Generated Verse reference (UTM 4.5.0)

UEFN Transaction Manager generates `managed_transactions.verse` from the catalog saved for your project. The generated file is managed by the application. Do not edit it manually. Put gameplay rules, rewards, saved state, and player-specific decisions in your own Verse.

## Place the generated device

After a successful **Save** and **Compile**:

1. Find `managed_transactions_device` in the target project's Content Browser.
2. Place one instance in the island.
3. Assign generated Trigger or Button arrays in the device details panel when you use those bindings.
4. Reference the placed device from your own `creative_device`.

```verse
using { /Fortnite.com/Devices }

my_game_device := class(creative_device):
    @editable
    Transactions : managed_transactions_device = managed_transactions_device{}
```

The generated device is the supported integration surface. The generated Marketplace declarations and icon members are implementation details of the generated file, not a second public API.

## Purchase helpers

For a catalog item whose stable key is `access_pass`, the device exposes helpers shaped like:

```verse
Transactions.OpenAccessPassPurchase(Player)
Transactions.GetAccessPassCount(Player)
Transactions.HasAccessPass(Player)
```

The helper stem comes from the saved stable key. Changing only the display name does not rename the generated helper. Entitlement ownership helpers are generated for entitlements, including alternate offers through their parent entitlement. Bundles and storefronts do not have ownership helpers.

Generated Trigger and Button bindings call the same purchase helpers. Use them for deliberate player interactions. A storefront helper is generated for All Offers when enabled, and configured storefronts receive their own open helper.

## Runtime prices and quantities

When an offer is configured to receive a runtime price, the generated device purchase helper accepts a generated `<StableKeyStem>RuntimeOptions` value with `PriceVBucks`:

```verse
Price := CalculatePriceForPlayer(Player)
Options := ManagedOffers.AccessPassRuntimeOptions{PriceVBucks := Price}
Transactions.OpenAccessPassPurchase(Player, Options)
```

`ManagedOffers` is the default Offers module name. If you changed the module name in Project Settings, use that name instead. The exact option type and helper stem are generated from the saved stable key. Only values accepted by the Marketplace constraints are opened. Invalid values return through the generated validation path and do not open the Marketplace interface.

Runtime alternate offers use the alternate stable-key stem in both the options type and guarded helper:

```verse
AlternatePrice := CalculateAlternatePriceForPlayer(Player)
AlternateOptions := ManagedOffers.MobileAccessRuntimeOptions{PriceVBucks := AlternatePrice}
Transactions.OpenMobileAccessPurchase(Player, AlternateOptions)
```

Runtime-quantity bundles expose a generated options type with fields such as `<StableKeyStem>Quantity` for each runtime entry. Your Verse calculates the values, then passes the options value to the generated bundle purchase helper. Quantities must be positive whole numbers when included and cannot exceed the configured entitlement maximum. A runtime-configured bundle is a direct purchase and is not added to a storefront.

For a quantity-only bundle and a bundle with both runtime price and quantities:

```verse
QuantityOptions := ManagedOffers.QuantityPackRuntimeOptions{EmberCoinsQuantity := CalculateEmberCoinsQuantity(Player)}
Transactions.OpenQuantityPackPurchase(Player, QuantityOptions)

RuntimePrice := CalculatePriceForPlayer(Player)
RuntimeOptions := ManagedOffers.EventBundleRuntimeOptions{PriceVBucks := RuntimePrice, EmberCoinsQuantity := CalculateEmberCoinsQuantity(Player), SeasonTokenQuantity := CalculateSeasonTokenQuantity(Player)}
Transactions.OpenEventBundlePurchase(Player, RuntimeOptions)
```

The generated contract can also report `Make<Stem>DynamicOffer` as a fully qualified lower-level construction API. It is for generated-device plumbing and diagnostics, not the normal external purchase surface; use `Open<Stem>Purchase`.

Fill-to-max bundles use the no-options purchase helper. The generated integration checks current ownership and offers only the remaining quantity. If nothing remains, it does not open a purchase.

For the exact fields in a project, inspect the generated file after compiling or use the Verse preview in Transaction Manager. Do not copy generated module names into long-lived project abstractions.

## Ownership and gameplay operations

Use the count and boolean helpers to query current Marketplace state:

```verse
CheckAccess(Player:player)<suspends>:void =
    if (Transactions.HasAccessPass(Player)):
        Print("Player currently owns the access pass")

    OwnedCount := Transactions.GetAccessPassCount(Player)
```

`Grant<StableKeyStem>` and consumable `Consume<StableKeyStem>` are suspending helpers that return the Marketplace operation result as `logic`. A consume helper records intent before calling Marketplace; `Await<StableKeyStem>ConsumedEvent()` is emitted only when a matching authoritative negative entitlement delta arrives. A successful operation result is not a replacement for handling the generated state notifications.

## Grant, removal, and reconciliation events

Generated notifications are recurring suspending functions. Start a watcher and await the next notification in a loop:

```verse
WatchAccess()<suspends>:void =
    loop:
        Grant := Transactions.AwaitAccessPassGrantedEvent()
        HandleAccessGranted(Grant)
```

The generated device provides matching `Await<StableKeyStem>RemovedEvent()` and `Await<StableKeyStem>ReconciledEvent()` functions. Consumable entitlements additionally provide `Await<StableKeyStem>ConsumedEvent()`. Each returns the generated `(player, int)` notification value. A grant represents a positive entitlement delta, a removal represents a negative delta, reconciliation reports the current count, including zero, and `Consumed` represents only the portion of an authoritative negative delta correlated to a still-pending generated consume intent. A negative change does not identify its cause. Even a refund or correction can look like an expected decrease during a pending use. Outside a pending use, a decrease produces only `Removed`.

With debug logging off, the device warns about unsettled requests after 30 seconds, on leave and at device end. The local request number links the native result, remaining units and buffered decrease within one device lifetime. A confirmed result still needs a matching decrease. Neither a log entry nor a `Consumed` signal proves an island saved the reward.

For durable entitlements, the editor can also expose `<StableKeyStem>_OwnershipConfirmedTriggers`. This separate optional trigger is fired once for that player after reconciliation only when the owned count is greater than zero. It never fires for zero ownership and is not a replacement for `Success Triggers`; creators should keep advanced ownership reconciliation and gameplay in Verse with the existing awaitable APIs.

For an immediate-use legacy purchase, configure the entitlement as a consumable with `autoConsume` enabled and apply the gameplay consequence from `Consumed`, not from `Granted` or a generic `Removed` delta:

```verse
WatchImmediateUse()<suspends>:void =
    loop:
        Used := Transactions.AwaitTossLevelsConsumedEvent()
        (Player, Quantity) := Used
        ApplyTossLevels(Player, Quantity)
```

**Recovering an interrupted use.** Register the gameplay listener first. A positive reconciled count for an immediate-use item means units remain in inventory. Check the intended recipient and original target, then read the current count again before deliberately using a known unit through the generated helper. Never spend an entire join snapshot automatically. A pending same-item debit blocks another use. The 30-second warning keeps the request open. Unresolved requests from an earlier visit stay on hold for the lifetime of that device when the same player key returns.

A zero balance cannot prove delivery. If the target, debit or saved outcome is uncertain, hold it for review. The device has no cross-server receipt. A live grant waits briefly behind an earlier debit. A busy or failed auto-use leaves recovery to the integration.

Inventory-bearing consumables must leave `autoConsume` disabled and should apply their gameplay behavior from the project’s deliberate inventory/use flow. A direct native `ConsumeEntitlement` call outside the generated helper cannot emit the generated `Consumed` signal, so migrated callers should use the helper.

Use the generated await functions or named `Subscribe<StableKeyStem>GrantedEvent`, `RemovedEvent`, `ReconciledEvent`, and consumable-only `ConsumedEvent` callback methods. Callbacks accept `tuple(player, int)`, must not suspend, and return a device-prefixed UTM subscription handle with idempotent `Cancel()`. Register early, query current ownership when attaching late, and cancel when the owning listener ends. These callbacks do not replay earlier notifications. UTM adds no `event.Subscribe` extension; native device/listenable events remain separate APIs. Open **Verse API** or an offer’s **Functions** shortcut for exact copyable calls and examples.

### Durable initialization and live propagation

Reconciliation is not a subscription. The generated device performs its join-time reconciliation; the project integration must initialize its own mirror from authoritative state and then keep that mirror current with persistent delta watchers:

```verse
var OwnsAccessPass : [player]logic = map{}

OnPlayerInitialized(Player:player)<suspends>:void =
    # This query is authoritative; use it after the generated player-start reconciliation path.
    if (Transactions.HasAccessPass(Player)):
        set OwnsAccessPass[Player] = true
    else:
        set OwnsAccessPass[Player] = false

WatchAccessPassGranted()<suspends>:void =
    loop:
        (Player, Quantity) := Transactions.AwaitAccessPassGrantedEvent()
        if (Quantity > 0):
            set OwnsAccessPass[Player] = true

WatchAccessPassRemoved()<suspends>:void =
    loop:
        (Player, Quantity) := Transactions.AwaitAccessPassRemovedEvent()
        if (Quantity > 0):
            set OwnsAccessPass[Player] = false
```

Start the `Granted` watcher for the integration/device lifetime, and start the `Removed` watcher only when the current contract and project semantics require loss handling. A successful `HasAccessPass` check at join does not keep `OwnsAccessPass` synchronized after a same-session purchase; the persistent `AwaitAccessPassGrantedEvent()` path does. Repeat the same pattern independently for another durable such as `PowerPass`, using its own generated stem and mirror. For an initial event-driven implementation, use `AwaitAccessPassReconciledEvent()` to route the generated current count instead of inventing a reconciliation API.

## Dynamic offer guidance

Keep calculations in your project Verse. Transaction Manager supplies the generated option type, validates the final values, creates the Marketplace offer, and exposes the purchase helper. Your project should own rules such as discounts, progression, player eligibility, and game-state-dependent quantities.

Do not construct raw Marketplace offers in project Verse when the catalog already owns that offer. This keeps purchase locking, validation, logging, and reconciliation in the generated device.

## Debugging and boundaries

Enable **Enable Debug Logging** on the placed generated device when you need additional runtime diagnostics in the Verse log. A successful compile confirms generated Verse compatibility, not gameplay correctness or Marketplace approval. Test the actual purchase, grant, removal, consumption, saved state, and rejoin flows in a real UEFN session.
