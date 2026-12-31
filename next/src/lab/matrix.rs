use super::*;

pub(super) const OUTCOMES: [&str; 9] = [
    "success",
    "cancel",
    "error",
    "duplicate",
    "restore",
    "missing_delta",
    "consume_failed",
    "delta_first",
    "removed",
];

impl<'a> Index<'a> {
    fn run_trace(&self, r: &'a Value, a: &Value, mode: &str) -> Result<Value> {
        if !OUTCOMES.contains(&mode) {
            return Err("Unknown simulated outcome.".into());
        }
        // A restore/removal describes already held units, regardless of the ability to buy more.
        let mut baseline;
        let input = if matches!(mode, "removed" | "restore") {
            baseline = a.clone();
            baseline["inventory"] = json!({});
            &baseline
        } else {
            a
        };
        let plan = self.plan(r, input)?;
        if mode == "consume_failed"
            && !plan
                .units
                .keys()
                .any(|k| self.by_id[k].0["autoConsume"] == true)
        {
            return Err("Choose a listing with auto-consumption to test a failed consume.".into());
        }
        if matches!(mode, "restore" | "removed")
            && plan.reasons.iter().any(|r| {
                matches!(
                    *r,
                    "missing_reference"
                        | "nested_runtime_bundle"
                        | "runtime_quantity_required"
                        | "empty_offer"
                )
            })
        {
            return Err(
                "Resolve the contents and supply any runtime quantities before inventory tests."
                    .into(),
            );
        }
        let mut events: Vec<Value> = vec![];
        let mut event = |stage: &str, kind: &str, key: &str, qty: u64| {
            events.push(json!({"stage":stage,"event":kind,"id":key,"quantity":qty}))
        };
        let mut after = if a["inventory"].is_object() {
            a["inventory"].clone()
        } else {
            json!({})
        };
        let before = after.clone();
        let mut returns = None;
        let mut charged = 0;
        let mut granted = 0u64;
        let mut consumed = 0u64;
        let mut removed = 0u64;
        let state;
        let mut reasons = plan.reasons;
        if mode == "restore" {
            // Reconcile current ownership. A reconciliation never fabricates a new positive delta.
            reasons.clear();
            event("inventory", "GetPurchasedEntitlements", id(r), 0);
            for &k in plan.units.keys() {
                let qty = count(&after[k]);
                event("signal", "Reconciled", k, qty);
                let item = self.by_id[k].0;
                if qty > 0
                    && item["itemType"] == "durable"
                    && item["triggers"]["generateOwnershipConfirmedTriggerBinding"] == true
                {
                    event("binding", "OwnershipConfirmed", k, qty);
                }
            }
            state = "reconciled";
        } else if mode == "removed" {
            reasons.clear();
            state = "removed";
            for (&k, &amount) in &plan.units {
                let qty = count(&after[k]).min(amount);
                if qty == 0 {
                    continue;
                }
                after[k] = json!(count(&after[k]) - qty);
                removed += qty;
                event("delta", "Decrease", k, qty);
                event("signal", "Removed", k, qty);
            }
        } else if !reasons.is_empty() {
            state = "blocked";
            event("check", "Unavailable", id(r), 0);
        } else {
            event("request", "AcquirePrompt", id(r), 1);
            if mode == "duplicate" {
                event("request", "ConcurrentPromptSuppressed", id(r), 1);
            }
            if matches!(mode, "cancel" | "error") {
                state = "not_completed";
                returns = Some(false);
                event("response", "BuyOfferFalse", id(r), 0);
            } else {
                returns = Some(true);
                charged = plan.price.ok_or("Missing test price")?;
                if mode != "delta_first" {
                    event("response", "BuyOfferTrue", id(r), 1);
                }
                let mut failed = false;
                if mode == "missing_delta" {
                    event("check", "AwaitAuthoritativeChange", id(r), 0);
                    state = "awaiting_delta";
                } else {
                    for (&k, &qty) in &plan.units {
                        let item = self.by_id[k].0;
                        let auto = item["itemType"] == "consumable" && item["autoConsume"] == true;
                        after[k] = json!(count(&after[k]) + qty);
                        event("delta", "Increase", k, qty);
                        granted += qty;
                        event("signal", "Granted", k, qty);
                        if auto {
                            event("intent", "RequestConsume", k, qty);
                            if mode == "consume_failed" {
                                event("response", "ConsumeFalse", k, qty);
                                failed = true;
                                continue;
                            }
                            if mode != "delta_first" {
                                event("response", "ConsumeTrue", k, qty);
                            }
                            after[k] = json!(count(&after[k]) - qty);
                            removed += qty;
                            event("delta", "Decrease", k, qty);
                            event("signal", "Removed", k, qty);
                            if mode == "delta_first" {
                                event("response", "ConsumeTrue", k, qty);
                            }
                            event("signal", "Consumed", k, qty);
                            consumed += qty;
                        }
                        if item["triggers"]["generateSuccessTriggerBinding"] == true {
                            event("binding", "Success", k, qty);
                        }
                    }
                    if mode == "delta_first" {
                        event("response", "BuyOfferTrue", id(r), 1);
                    }
                    state = if failed {
                        "consume_failed"
                    } else {
                        "completed"
                    };
                }
            }
            event("request", "ReleasePrompt", id(r), 0);
        }
        Ok(
            json!({"id":id(r),"outcome":mode,"state":state,"reasons":reasons,"before":before,"after":after,
            "buyOfferResult":returns,"simulatedVBucks":charged,"granted":granted,"removed":removed,"consumed":consumed,"events":events}),
        )
    }
    pub(super) fn simulate(&self, a: &Value) -> Result<Value> {
        let row = self
            .by_id
            .get(text(&a["offerId"]))
            .ok_or("Choose a current offer ID.")?
            .0;
        if a["delivery"] != "direct" {
            let entries = self
                .stores
                .iter()
                .find(|s| s.0 == text(&a["storefront"]))
                .ok_or("Unknown storefront")?
                .2;
            if !list(entries).any(|e| self.resolve(e).is_some_and(|r| id(r) == id(row))) {
                return Err("This listing is outside the selected storefront. Use a direct helper scenario.".into());
            }
        }
        let mut out = self.run_trace(
            row,
            a,
            a.get("outcome")
                .and_then(Value::as_str)
                .unwrap_or("success"),
        )?;
        out["offer"] = self.describe(row, a)?;
        Ok(out)
    }

    pub(super) fn matrix(&self, a: &Value) -> Result<Value> {
        let mut cases = vec![];
        let mut failed = 0usize;
        let mut size = 0usize;
        let mut blocked = 0usize;
        let mut selected = vec![];
        if let Some(key) = a.get("offerId") {
            selected.push(self.by_id.get(text(key)).ok_or("Unknown test offer.")?.0);
        } else {
            if self.ordered.len() > 256 {
                return Err(
                    "For catalogs above 256 listings, select one offer ID per matrix.".into(),
                );
            }
            selected = self.ordered.clone();
        }
        for row in &selected {
            let mut base = json!({});
            for field in ["country", "platform", "age"] {
                if let Some(v) = a.get(field) {
                    base[field] = v.clone();
                }
            }
            for key in ["prices", "quantities"] {
                if let Some(value) = a[key].get(id(row)) {
                    base[key][id(row)] = value.clone();
                }
            }
            base["delivery"] = json!("direct");
            base["offerId"] = json!(id(row));
            // Matrix uses explicitly reported fixture values for runtime inputs missing from the scenario.
            if runtime(row) && base["prices"][id(row)].is_null() {
                base["prices"][id(row)] = row["priceVBucks"].clone();
            }
            for i in list(&row["items"]).filter(|e| e["quantityBehavior"] == "runtime") {
                let k = text(&i["entitlementId"]);
                if base["quantities"][id(row)][k].is_null() {
                    base["quantities"][id(row)][k] = json!(1);
                }
            }
            let p0 = self.plan(row, &base)?;
            for key in p0.units.keys() {
                if let Some(n) = a["inventory"].get(*key) {
                    base["inventory"][*key] = n.clone();
                }
            }
            let p = self.plan(row, &base)?;
            let auto = p0
                .units
                .keys()
                .any(|key| self.by_id[key].0["autoConsume"] == true);
            let mut full = base.clone();
            for key in p0.units.keys() {
                full["inventory"][*key] = self.by_id[key].0["maxCount"].clone();
            }
            for mode in OUTCOMES.into_iter().chain(["capacity"]) {
                if mode == "consume_failed" && (!auto || !p.reasons.is_empty()) {
                    continue;
                }
                let mut actor = match mode {
                    "capacity" | "restore" | "removed" => full.clone(),
                    _ => base.clone(),
                };
                let outcome = if mode == "capacity" { "success" } else { mode };
                actor["outcome"] = json!(outcome);
                size += serde_json::to_vec(&actor)?.len();
                if size > 2_000_000 {
                    return Err("Select a single offer for a matrix with this many items.".into());
                }
                let trace = self.run_trace(row, &actor, outcome)?;
                let state = text(&trace["state"]);
                let unchanged = trace["before"] == trace["after"];
                let idle = unchanged && trace["granted"] == 0 && trace["consumed"] == 0;
                let possible = if matches!(mode, "removed" | "restore" | "capacity") {
                    true
                } else {
                    p.reasons.is_empty()
                };
                let ok = if !possible {
                    state == "blocked" && idle
                } else {
                    match mode {
                        "cancel" | "error" => {
                            state == "not_completed" && trace["buyOfferResult"] == false && idle
                        }
                        "restore" => state == "reconciled" && idle,
                        "removed" => {
                            state == "removed" && trace["consumed"] == 0 && trace["granted"] == 0
                        }
                        "missing_delta" => {
                            state == "awaiting_delta" && trace["buyOfferResult"] == true && idle
                        }
                        "capacity" => {
                            state == "blocked"
                                && idle
                                && list(&trace["reasons"]).any(|r| {
                                    matches!(
                                        text(r),
                                        "at_capacity"
                                            | "already_owned"
                                            | "insufficient_capacity"
                                            | "exceeds_item_maximum"
                                    )
                                })
                        }
                        "duplicate" => {
                            state == "completed"
                                && list(&trace["events"])
                                    .filter(|e| e["event"] == "ConcurrentPromptSuppressed")
                                    .count()
                                    == 1
                                && count(&trace["granted"]) == p.units.values().sum::<u64>()
                        }
                        "consume_failed" => state == "consume_failed" && trace["consumed"] == 0,
                        _ => {
                            state == "completed"
                                && count(&trace["granted"]) == p.units.values().sum::<u64>()
                                && count(&trace["consumed"])
                                    == p.units
                                        .iter()
                                        .filter(|(k, _)| self.by_id[**k].0["autoConsume"] == true)
                                        .map(|(_, n)| n)
                                        .sum::<u64>()
                        }
                    }
                };
                if !ok {
                    failed += 1;
                } else if !possible {
                    blocked += 1;
                }
                cases.push(json!({"offerId":id(row),"case":mode,"state":state,"passed":ok&&possible,"checkMatched":ok,"exercised":possible,"reasons":trace["reasons"],
                  "granted":trace["granted"],"consumed":trace["consumed"],"removed":trace["removed"],"scenario":actor}));
            }
        }
        Ok(
            json!({"offers":selected.len(),"total":cases.len(),"failed":failed,"blocked":blocked,"passed":cases.len()-blocked-failed,"cases":cases}),
        )
    }
}
