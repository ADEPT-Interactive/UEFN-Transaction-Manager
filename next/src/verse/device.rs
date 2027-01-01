use super::*;
pub(super) fn device(v: &Value, store: bool) -> Result<String> {
    let cfg = &v["generatedModuleConfiguration"];
    let device = text(&cfg["deviceClassName"]);
    let offers = text(&cfg["offersModuleName"]);
    let ent = text(&cfg["entitlementsModuleName"]);
    let price = text(&cfg["pricesModuleName"]);
    let membership = &v["storefrontMembership"];
    let subscription = format!("{device}_event_subscription");
    let (mut s, fields) = bindings(v, store)?;

    s += &format!(
        r#"# A UTM callback handle, independent of native event.Subscribe (UEFN 43.00).
{subscription}<public> := class:
    var IsCancelled:logic = false
    CancelSignal:event() = event(){{}}
    Cancel<public>():void =
        if (not IsCancelled?):
            set IsCancelled = true
            CancelSignal.Signal()

{device} := class(creative_device):

"#
    );
    s += &fields;
    s += &format!(
        r#"    var EntitlementChangeSubscriptions:[player]?cancelable = map{{}}
    var PlayerJoinSubscription:?cancelable = false
    var PlayerLeftSubscription:?cancelable = false
    var DeviceSubscriptions:[]cancelable = array{{}}
    var MarketplaceUIInFlight:[player]logic = map{{}}
    var TransactionCallbacksEnded:logic = false
    TransactionCallbacksEndSignal:event() = event(){{}}
    UEMLogger:log = log{{Channel := UEMLogChannel}}

    # Registration starts eagerly; callbacks must not suspend. Late subscribers receive future notifications only.
    SubscribeTransactionEvent(Source:event(tuple(player, int)), Callback(:tuple(player, int)):void):{subscription} =
        Subscription := {subscription}{{}}
        if (TransactionCallbacksEnded?):
            Subscription.Cancel()
        else:
            spawn{{AwaitTransactionCallback(Source, Callback, Subscription)}}
        Subscription

    AwaitTransactionCallback(Source:event(tuple(player, int)), Callback(:tuple(player, int)):void, Subscription:{subscription})<suspends>:void =
        if (Subscription.IsCancelled? or TransactionCallbacksEnded?):
            return
        race:
            loop:
                Payload := Source.Await()
                if (not Subscription.IsCancelled? and not TransactionCallbacksEnded?):
                    Callback(Payload)
            Subscription.CancelSignal.Await()
            TransactionCallbacksEndSignal.Await()

    LogDebug(Message:string):void =
        if (EnableDebugLogging?):
            UEMLogger.Print("[UEM][Debug] " + Message, ?Level := log_level.Debug)

    LogWarning(Message:string):void =
        UEMLogger.Print("[UEM][Warning] " + Message, ?Level := log_level.Warning)

    LogError(Message:string):void =
        UEMLogger.Print("[UEM][Error] " + Message, ?Level := log_level.Error)

"#
    );
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        s += &format!(
            r#"    {api}_GrantedSignal:event(tuple(player, int)) = event(tuple(player, int)){{}}
    {api}_RemovedSignal:event(tuple(player, int)) = event(tuple(player, int)){{}}
    {api}_ReconciledSignal:event(tuple(player, int)) = event(tuple(player, int)){{}}
    Await{api}GrantedEvent<public>()<suspends>:tuple(player, int) = {api}_GrantedSignal.Await()
    Await{api}RemovedEvent<public>()<suspends>:tuple(player, int) = {api}_RemovedSignal.Await()
    Await{api}ReconciledEvent<public>()<suspends>:tuple(player, int) = {api}_ReconciledSignal.Await()
"#
        );
        for kind in ["Granted", "Removed", "Reconciled"] {
            s += &format!(
                r#"    Subscribe{api}{kind}Event<public>(Callback(:tuple(player, int)):void):{subscription} = SubscribeTransactionEvent({api}_{kind}Signal, Callback)
"#
            );
        }
        if r["itemType"] == "consumable" {
            s += &format!(
                r#"    {api}_ConsumedSignal:event(tuple(player, int)) = event(tuple(player, int)){{}}
    Await{api}ConsumedEvent<public>()<suspends>:tuple(player, int) = {api}_ConsumedSignal.Await()
    Subscribe{api}ConsumedEvent<public>(Callback(:tuple(player, int)):void):{subscription} = SubscribeTransactionEvent({api}_ConsumedSignal, Callback)
    # Each request stores (id, authoritative quantity still expected, native success, matched quantity awaiting success).
    var {api}_PendingConsumeIntents:[player][]tuple(int, int, logic, int) = map{{}}
    var {api}_NextConsumeRequestIds:[player]int = map{{}}
"#
            );
        }
    }
    s += r#"
    OnBegin<override>()<suspends>:void =
        LogDebug("Device lifecycle started.")
        JoinSubscription := GetPlayspace().PlayerAddedEvent().Subscribe(OnPlayerAdded)
        set PlayerJoinSubscription = option{JoinSubscription}
        LeftSubscription := GetPlayspace().PlayerRemovedEvent().Subscribe(OnPlayerRemoved)
        set PlayerLeftSubscription = option{LeftSubscription}
        for (Player : GetPlayspace().GetPlayers()):
            OnPlayerAdded(Player)
"#;
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        if r["triggers"]["generateTriggerBinding"] == true {
            s += &format!(
                r#"        for (Trigger : {api}_PurchaseTriggers):
            Subscription := Trigger.TriggeredEvent.Subscribe(On{api}TriggerActivated)
            set DeviceSubscriptions += array{{Subscription}}
"#
            );
        }
        if r["triggers"]["generateButtonBinding"] == true {
            s += &format!(
                r#"        for (Button : {api}_PurchaseButtons):
            Subscription := Button.InteractedWithEvent.Subscribe(On{api}ButtonInteracted)
            set DeviceSubscriptions += array{{Subscription}}
"#
            );
        }
    }
    if store {
        s += r#"        for (Button : AllOffersStore_OpenButtons):
            Subscription := Button.InteractedWithEvent.Subscribe(OnStorefrontButtonInteracted)
            set DeviceSubscriptions += array{Subscription}
"#;
    }
    for r in list(&membership["focused"]) {
        let api = stem(r, "apiStem");
        if r["generateTriggerBinding"] == true {
            s += &format!(
                r#"        for (Trigger : {api}_OpenTriggers):
            Subscription := Trigger.TriggeredEvent.Subscribe(On{api}TriggerActivated)
            set DeviceSubscriptions += array{{Subscription}}
"#
            );
        }
    }
    s += &format!(
        r#"
    OnEnd<override>():void =
        set TransactionCallbacksEnded = true
        TransactionCallbacksEndSignal.Signal()
        LogDebug("Device lifecycle ended.")
        if (Subscription := PlayerJoinSubscription?):
            Subscription.Cancel()
        if (Subscription := PlayerLeftSubscription?):
            Subscription.Cancel()
        for (PlayerKey -> MaybeSubscription : EntitlementChangeSubscriptions):
            if (Subscription := MaybeSubscription?):
                Subscription.Cancel()
        for (Subscription : DeviceSubscriptions):
            Subscription.Cancel()

    OnPlayerAdded(Player:player):void =
        LogDebug("Player added; reconciling entitlements.")
        RemovePlayerSubscription(Player)
        Subscription := GetEntitlementsChangedEvent(Player, {ent}.basic_entitlement).Subscribe(OnEntitlementsChanged)
        if (set EntitlementChangeSubscriptions[Player] = option{{Subscription}}):
            LogDebug("Entitlement listener registered.")
        spawn{{ReconcilePlayerEntitlements(Player)}}

    OnPlayerRemoved(Player:player):void =
        LogDebug("Player removed; releasing runtime state.")
        RemovePlayerSubscription(Player)
        ReleaseMarketplaceUI(Player)
"#
    );
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        if r["itemType"] == "consumable" {
            s += &format!(
                r#"        Clear{api}ConsumeIntents(Player)
"#
            );
        }
    }
    s += r#"
    RemovePlayerSubscription(Player:player):void =
        if (Subscription := EntitlementChangeSubscriptions[Player]?):
            Subscription.Cancel()
        var RemainingSubscriptions:[player]?cancelable = map{}
        for (Key -> Value : EntitlementChangeSubscriptions, Key <> Player):
            set RemainingSubscriptions = ConcatenateMaps(RemainingSubscriptions, map{Key => Value})
        set EntitlementChangeSubscriptions = RemainingSubscriptions

    TryAcquireMarketplaceUI(Player:player):logic =
        if (Active := MarketplaceUIInFlight[Player], Active?):
            LogDebug("Marketplace UI request already active for this player.")
            return false
        if (set MarketplaceUIInFlight[Player] = true):
            return true
        LogError("Unable to start Marketplace UI; in-flight state could not be recorded.")
        false

    ReleaseMarketplaceUI(Player:player):void =
        var RemainingMarketplaceUI:[player]logic = map{}
        for (Key -> Value : MarketplaceUIInFlight, Key <> Player):
            set RemainingMarketplaceUI = ConcatenateMaps(RemainingMarketplaceUI, map{Key => Value})
        set MarketplaceUIInFlight = RemainingMarketplaceUI

    OnEntitlementsChanged(Player:player, Changes:[]entitlement_change(entitlement)):void =
        for (EntitlementChange : Changes, ChangedEntitlement := EntitlementChange.Entitlement):
            if (EntitlementChange.Change > 0):
"#;
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let ty = stem(r, "entitlementStem");
        s += &format!(
            r#"                if ({ent}.{ty}_entitlement[ChangedEntitlement]):
                    Process{api}Grant(Player, EntitlementChange.Change)
"#
        );
    }
    s += r#"            else if (EntitlementChange.Change < 0):
"#;
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let ty = stem(r, "entitlementStem");
        s += &format!(
            r#"                if ({ent}.{ty}_entitlement[ChangedEntitlement]):
                    Process{api}Removal(Player, 0 - EntitlementChange.Change)
"#
        );
    }
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let ty = stem(r, "entitlementStem");
        if r["itemType"] == "consumable" {
            s += &format!(
                r#"                if ({ent}.{ty}_entitlement[ChangedEntitlement]):
                    Record{api}ConsumeDelta(Player, 0 - EntitlementChange.Change)
"#
            );
        }
    }
    s += r#"
    # Managed implementation. Await the generated entitlement delta notifications from your own Verse to apply gameplay effects.
    # Do not edit these handlers; regeneration may replace the managed implementation.

    # Grant and Consume return the native Marketplace operation result; true does not mean gameplay state has already been processed.
    # Direct grants bypass offer disclosures and the purchase flow. Use them only for deliberate free grants.
    # Inventory-bearing items may use Granted/Removed or current-state helpers. Immediate-use consumables must use the Consumed event.
    # Consumed is correlated to a pending generated consume intent and emitted only after native success and a matching authoritative negative entitlement delta.
    # A native entitlement removal can have causes other than this helper; unmatched decreases remain Removed only.

"#;
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let name = escape(text(&r["name"]));
        let key = text(&r["verseKey"]);
        let ty = stem(r, "entitlementStem");
        let consumable = r["itemType"] == "consumable";
        let auto = consumable && r["autoConsume"] == true;
        let success = r["triggers"]["generateSuccessTriggerBinding"] == true;
        let removal = if consumable {
            "Inventory decreased for"
        } else {
            "Ownership removed for"
        };
        s += &format!(
            r#"    Emit{api}Granted(Player:player, Quantity:int):void =
        {api}_GrantedSignal.Signal((Player, Quantity))
"#
        );
        if success && !auto {
            s += &format!(
                r#"        for (Trigger : {api}_SuccessTriggers):
            Trigger.Trigger(Player)
"#
            );
        }
        s += &format!(
            r#"
    Process{api}Grant(Player:player, Quantity:int):void =
        LogDebug("Granted {name} x{{Quantity}}.")
"#
        );
        if auto {
            s += &format!(
                r#"        LogDebug("[AUTO-CONSUME] grant observed key={key} quantity={{Quantity}}.")
"#
            );
        }
        s += &format!(
            r#"        Emit{api}Granted(Player, Quantity)
"#
        );
        if auto {
            s += &format!(
                r#"        spawn{{AutoConsume{api}(Player, Quantity)}}
"#
            );
        }
        s += &format!(
            r#"
    Process{api}Removal(Player:player, Quantity:int):void =
        LogDebug("{removal} {name} x{{Quantity}}; reconcile saved state.")
        {api}_RemovedSignal.Signal((Player, Quantity))

"#
        );
        if consumable {
            s += &format!(
                r#"    Queue{api}ConsumeIntent(Player:player, Quantity:int):int =
        var NextId:int = 1
        if (CurrentId := {api}_NextConsumeRequestIds[Player]):
            set NextId = CurrentId + 1
        if (set {api}_NextConsumeRequestIds[Player] = NextId) {{}}
        var Pending:[]tuple(int, int, logic, int) = array{{}}
        if (Current := {api}_PendingConsumeIntents[Player]):
            set Pending = Current
        set Pending += array{{(NextId, Quantity, false, 0)}}
        if (set {api}_PendingConsumeIntents[Player] = Pending) {{}}
        NextId

    Remove{api}ConsumeIntent(Player:player, RequestId:int):void =
        var Updated:[]tuple(int, int, logic, int) = array{{}}
        if (Pending := {api}_PendingConsumeIntents[Player]):
            for (Request : Pending, Request(0) <> RequestId):
                set Updated += array{{Request}}
            if (set {api}_PendingConsumeIntents[Player] = Updated) {{}}

    Record{api}ConsumeDelta(Player:player, Quantity:int):void =
        var Remaining:int = Quantity
"#
            );
            if auto {
                s += &format!(
                    r#"        LogDebug("[AUTO-CONSUME] negative delta observed key={key} quantity={{Quantity}}.")
"#
                );
            }
            s += &format!(
                r#"        var Updated:[]tuple(int, int, logic, int) = array{{}}
        if (Pending := {api}_PendingConsumeIntents[Player]):
            for (Request : Pending):
                RequestId := Request(0)
                var RequestedRemaining:int = Request(1)
                OperationSucceeded := Request(2)
                var BufferedMatched:int = Request(3)
                if (Remaining > 0):
                    MatchedNow := if (RequestedRemaining < Remaining) then RequestedRemaining else Remaining
                    set Remaining -= MatchedNow
                    set RequestedRemaining -= MatchedNow
                    set BufferedMatched += MatchedNow
                if (OperationSucceeded?, BufferedMatched > 0):
                    Emit{api}Consumed(Player, BufferedMatched, RequestId)
                    set BufferedMatched = 0
                if (RequestedRemaining > 0 or BufferedMatched > 0 or not OperationSucceeded?):
                    set Updated += array{{(RequestId, RequestedRemaining, OperationSucceeded, BufferedMatched)}}
            if (set {api}_PendingConsumeIntents[Player] = Updated) {{}}

    Confirm{api}ConsumeIntent(Player:player, RequestId:int):void =
        var Updated:[]tuple(int, int, logic, int) = array{{}}
        if (Pending := {api}_PendingConsumeIntents[Player]):
            for (Request : Pending):
                if (Request(0) = RequestId):
                    RequestedRemaining := Request(1)
                    var BufferedMatched:int = Request(3)
                    if (BufferedMatched > 0):
                        Emit{api}Consumed(Player, BufferedMatched, RequestId)
                    if (RequestedRemaining > 0):
                        set Updated += array{{(RequestId, RequestedRemaining, true, 0)}}
                else:
                    set Updated += array{{Request}}
            if (set {api}_PendingConsumeIntents[Player] = Updated) {{}}

    Clear{api}ConsumeIntents(Player:player):void =
        if (set {api}_PendingConsumeIntents[Player] = array{{}}) {{}}
        if (set {api}_NextConsumeRequestIds[Player] = 0) {{}}

    Expire{api}ConsumeIntent(Player:player, RequestId:int)<suspends>:void =
        Sleep(30.0)
        Remove{api}ConsumeIntent(Player, RequestId)

    Consume{api}<public>(Player:player, Quantity:int)<suspends>:logic =
        if (Quantity > 0):
            RequestId := Queue{api}ConsumeIntent(Player, Quantity)
            spawn{{Expire{api}ConsumeIntent(Player, RequestId)}}
"#
            );
            if auto {
                s += &format!(
                    r#"            LogDebug("[AUTO-CONSUME] consume requested key={key} quantity={{Quantity}} request={{RequestId}}.")
"#
                );
            }
            s += &format!(
                r#"            Result := ConsumeEntitlement(Player, {ent}.{ty}_entitlement, ?Count := Quantity)
            if (not Result?):
"#
            );
            if auto {
                s += &format!(
                    r#"                LogDebug("[AUTO-CONSUME] native consume result=false key={key} request={{RequestId}}.")
"#
                );
            }
            s += &format!(
                r#"                Remove{api}ConsumeIntent(Player, RequestId)
                LogError("Consume{api} returned false for {name}; no Consumed event will be emitted.")
            else:
"#
            );
            if auto {
                s += &format!(
                    r#"                LogDebug("[AUTO-CONSUME] native consume result=true key={key} request={{RequestId}}.")
"#
                );
            }
            s += &format!(
                r#"                Confirm{api}ConsumeIntent(Player, RequestId)
            return Result
        LogWarning("Consume{api} called with a non-positive quantity.")
        return false

"#
            );
            if auto {
                s += &format!(
                    r#"    # Yield one scheduler turn so the authoritative grant callback can finish before native consumption observes inventory state.
    AutoConsume{api}(Player:player, Quantity:int)<suspends>:void =
        Sleep(0.0)
        Consume{api}(Player, Quantity)

"#
                );
            }
            s += &format!(
                r#"    Emit{api}Consumed(Player:player, Quantity:int, RequestId:int):void =
"#
            );
            if auto {
                s += &format!(
                    r#"        LogDebug("[AUTO-CONSUME] consumed outcome emitted key={key} quantity={{Quantity}} request={{RequestId}}.")
"#
                );
            }
            s += &format!(
                r#"        {api}_ConsumedSignal.Signal((Player, Quantity))
"#
            );
            if success && auto {
                s += &format!(
                    r#"        for (Trigger : {api}_SuccessTriggers):
            Trigger.Trigger(Player)
"#
                );
            }
            s += r#"
"#;
        }
        s += &format!(
            r#"    Grant{api}<public>(Player:player, Quantity:int)<suspends>:logic =
        if (Quantity > 0):
            Result := GrantEntitlement(Player, {ent}.{ty}_entitlement, ?Count := Quantity)
            if (not Result?):
                LogError("Grant{api} returned false for {name}.")
            return Result
        LogWarning("Grant{api} called with a non-positive quantity.")
        return false

"#
        );
    }
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let ty = stem(r, "entitlementStem");
        s += &format!(
            r#"    Get{api}Count<public>(Player:player)<suspends>:int =
        Purchases := GetPurchasedEntitlements(Player, {ent}.{ty}_entitlement)
        if (Purchase := Purchases[0]):
            return Purchase(1)
        0

    Has{api}<public>(Player:player)<suspends>:logic =
        OwnedCount := Get{api}Count(Player)
        if (OwnedCount > 0):
            return true
        false

"#
        );
    }
    s += r#"    ExecutePurchase(Player:player, OfferToBuy:offer, OfferLabel:string)<suspends>:void =
        LogDebug("Opening purchase for {OfferLabel}.")
        LogDebug("[UTM-PROMPT-TRACE] P6 generated purchase entered product={OfferLabel}.")
        LogDebug("[UTM-PROMPT-TRACE] P7 Marketplace invoked product={OfferLabel}.")
        WasPurchased := BuyOffer(Player, OfferToBuy)
        if (WasPurchased?):
            LogDebug("[UTM-PROMPT-TRACE] P8 returned/accepted product={OfferLabel}.")
        else:
            LogDebug("[UTM-PROMPT-TRACE] P8 returned/rejected product={OfferLabel}.")
            LogDebug("Purchase was not completed for {OfferLabel}.")
        ReleaseMarketplaceUI(Player)

    ExecuteStorefront(Player:player, OffersToShow:[]offer, Title:message)<suspends>:void =
        LogDebug("Opening storefront.")
        ShowOffersDialog(Player, OffersToShow, ?Title := Title)
        LogDebug("Storefront closed.")
        ReleaseMarketplaceUI(Player)

"#;
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let name = escape(text(&r["name"]));
        let key = text(&r["verseKey"]);
        let offer = stem(r, "offerStem");
        let options = if priced(r) {
            format!(
                ", {offers}.{api}RuntimeOptions{{PriceVBucks := {price}.{}_price}}",
                stem(r, "priceStem")
            )
        } else {
            String::new()
        };
        let call = format!("Open{api}Purchase(Player{options})");
        if r["triggers"]["generateTriggerBinding"] == true {
            s += &format!(
                r#"    On{api}TriggerActivated(MaybeAgent:?agent):void =
        LogDebug("{api} purchase trigger callback received.")
        if (Agent := MaybeAgent?):
            if (Player := player[Agent]):
                {call}
            else:
                LogDebug("{api} purchase trigger did not resolve to a player.")
        else:
            LogDebug("{api} purchase trigger had no agent.")

"#
            );
        }
        if r["triggers"]["generateButtonBinding"] == true {
            s += &format!(
                r#"    On{api}ButtonInteracted(Agent:agent):void =
        LogDebug("{api} purchase button interaction received.")
        if (Player := player[Agent]):
            {call}
        else:
            LogDebug("{api} purchase button did not resolve to a player.")

"#
            );
        }
        if priced(r) {
            s += &purchase(v, r, true, false)?;
            s.push('\n')
        } else {
            s += &format!(
                r#"    Open{api}Purchase<public>(Player:player):void =
        LogDebug("[UTM-PROMPT-TRACE] P4 managed device received key={key} product={name}.")
        LogDebug("[UTM-PROMPT-TRACE] P5 key/product resolved key={key} product={name}.")
        Acquired := TryAcquireMarketplaceUI(Player)
        if (Acquired?):
            spawn{{ExecutePurchase(Player, {offers}.{offer}_offer{{}}, "{name}")}}

"#
            );
        }
        for a in list(&r["alternateOffers"]) {
            if priced(a) {
                s += &purchase(v, a, false, false)?;
                s.push('\n')
            } else {
                let api = stem(a, "apiStem");
                let offer = stem(a, "offerStem");
                let name = escape(text(&a["name"]));
                s += &format!(
                    r#"    Open{api}Purchase<public>(Player:player):void =
        Acquired := TryAcquireMarketplaceUI(Player)
        if (Acquired?):
            spawn{{ExecutePurchase(Player, {offers}.{offer}_offer{{}}, "{name}")}}

"#
                );
            }
        }
    }
    for r in list(&v["bundles"]) {
        let api = stem(r, "apiStem");
        let name = escape(text(&r["name"]));
        let offer = stem(r, "offerStem");
        if dynamic(r) {
            let fill = r["dynamicRemaining"] == true
                || list(&r["items"]).any(|i| i["quantityBehavior"] == "fill-to-max");
            s += &purchase(v, r, true, fill)?;
            s.push('\n')
        } else {
            s += &format!(
                r#"    Open{api}Purchase<public>(Player:player):void =
        Acquired := TryAcquireMarketplaceUI(Player)
        if (Acquired?):
            spawn{{ExecutePurchase(Player, {offers}.{offer}_offer{{}}, "{name}")}}

"#
            );
        }
    }
    let refs = references(v, &membership["allOffers"], offers)?;
    s += r#"    AllOffersStoreTitle<localizes>:message = "All Offers"

    ShowAllOffers(Player:player)<suspends>:void =
"#;
    if !refs.is_empty() {
        s += &format!(
            r#"        ExecuteStorefront(Player, array{{{refs}}}, AllOffersStoreTitle)
"#
        );
    } else {
        s += r#"        LogWarning("No transaction offers are configured.")
        ReleaseMarketplaceUI(Player)
"#;
    }
    s += r#"
    OpenAllOffersStore<public>(Player:player):void =
        Acquired := TryAcquireMarketplaceUI(Player)
        if (Acquired?):
            spawn{ShowAllOffers(Player)}

"#;
    if store {
        s += r#"    OnStorefrontButtonInteracted(Agent:agent):void =
        LogDebug("All Offers storefront button interaction received.")
        if (Player := player[Agent]):
            OpenAllOffersStore(Player)
        else:
            LogDebug("All Offers storefront button did not resolve to a player.")

"#;
    }
    for r in list(&membership["focused"]) {
        let api = stem(r, "apiStem");
        let name = escape(text(&r["name"]));
        let refs = references(v, &r["entries"], offers)?;
        s += &format!(
            r#"    {api}Title<localizes>:message = "{name}"

    Show{api}Offers(Player:player)<suspends>:void =
"#
        );
        if !refs.is_empty() {
            s += &format!(
                r#"        ExecuteStorefront(Player, array{{{refs}}}, {api}Title)
"#
            );
        } else {
            s += &format!(
                r#"        LogWarning("No eligible offers are configured for the {name} storefront.")
        ReleaseMarketplaceUI(Player)
"#
            );
        }
        s += &format!(
            r#"
    Open{api}<public>(Player:player):void =
        Acquired := TryAcquireMarketplaceUI(Player)
        if (Acquired?):
            spawn{{Show{api}Offers(Player)}}

"#
        );
        if r["generateTriggerBinding"] == true {
            s += &format!(
                r#"    On{api}TriggerActivated(MaybeAgent:?agent):void =
        LogDebug("{api} storefront trigger callback received.")
        if (Agent := MaybeAgent?):
            if (Player := player[Agent]):
                Open{api}(Player)
            else:
                LogDebug("{api} storefront trigger did not resolve to a player.")
        else:
            LogDebug("{api} storefront trigger had no agent.")

"#
            );
        }
    }
    s += r#"    # Batch reconciliation uses the Transaction Manager-owned derived base so one Marketplace query covers every managed type.
    # Each concrete subtype is classified locally; missing types remain at zero and still signal their event.
    ReconcilePlayerEntitlements(Player:player)<suspends>:void =
        LogDebug("Reconciliation started for player.")
"#;
    if list(&v["entitlements"]).next().is_some() {
        for r in list(&v["entitlements"]) {
            let api = stem(r, "apiStem");
            s += &format!(
                r#"        var {api}OwnedCount:int = 0
"#
            );
        }
        s += &format!(
            r#"        Purchases := GetPurchasedEntitlements(Player, {ent}.basic_entitlement)
        for (Purchase : Purchases):
"#
        );
        for r in list(&v["entitlements"]) {
            let api = stem(r, "apiStem");
            let ty = stem(r, "entitlementStem");
            s += &format!(
                r#"            if ({ent}.{ty}_entitlement[Purchase(0)]):
                set {api}OwnedCount = {api}OwnedCount + Purchase(1)
"#
            );
        }
        for r in list(&v["entitlements"]) {
            let api = stem(r, "apiStem");
            s += &format!(
                r#"        {api}_ReconciledSignal.Signal((Player, {api}OwnedCount))
"#
            );
            if r["itemType"] == "durable"
                && r["triggers"]["generateOwnershipConfirmedTriggerBinding"] == true
            {
                s += &format!(
                    r#"        if ({api}OwnedCount > 0):
            for (Trigger : {api}_OwnershipConfirmedTriggers):
                Trigger.Trigger(Player)
"#
                );
            }
        }
    }
    s += r#"        LogDebug("Reconciliation completed for player.")

"#;
    s.pop();
    Ok(s)
}
