//! Local test harness. Pure data in, pure data out. No editor, accounts, network or purchases.
use crate::{
    catalog::Result,
    edit::{self, list, text},
    json, preset, Value,
};
use std::collections::{BTreeMap, HashMap, HashSet};
mod audit;
mod matrix;
pub mod saved;
#[cfg(test)]
mod tests;

pub const FORMAT: &str = "utm.lab.1";
const FIELDS: [&str; 10] = [
    "age",
    "country",
    "platform",
    "inventory",
    "prices",
    "quantities",
    "storefront",
    "delivery",
    "outcome",
    "offerId",
];
const LIMIT: u64 = 9_007_199_254_740_991;
struct Index<'a> {
    data: &'a Value,
    ordered: Vec<&'a Value>,
    by_id: HashMap<&'a str, (&'a Value, &'a Value)>,
    stores: Vec<(&'a str, &'a str, &'a Value)>,
}
fn id(row: &Value) -> &str {
    text(&row["id"])
}
fn count(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default()
}
fn valid_price(p: &Value) -> bool {
    matches!(p.as_u64(),Some(n@50..=5000) if n%50==0)
}
fn obj(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
fn runtime(row: &Value) -> bool {
    row["dynamicOffer"]["priceBehavior"] == "runtime"
}
fn bundle(row: &Value) -> bool {
    row["items"].is_array()
}
fn bounds(v: &Value) -> Result<()> {
    if !v.is_object() {
        return Err("Expected a catalog object.".into());
    }
    if edit::rows(v).len() > 4096 || list(&v["storefrontMembership"]["focused"]).count() > 512 {
        return Err("Split this test into smaller catalogs.".into());
    }
    Ok(())
}
impl<'a> Index<'a> {
    fn new(data: &'a Value) -> Result<Self> {
        bounds(data)?;
        let mut by_id = HashMap::new();
        let mut ordered = vec![];
        for (r, p) in edit::rows(data) {
            if id(r).is_empty() || by_id.insert(id(r), (r, p)).is_some() {
                return Err("Repair duplicate or empty offer IDs before running scenarios.".into());
            }
            ordered.push(r);
        }
        let members = &data["storefrontMembership"];
        let mut stores = vec![("", "All Offers", &members["allOffers"])];
        stores.extend(list(&members["focused"]).map(|s| (id(s), text(&s["name"]), &s["entries"])));
        Ok(Self {
            data,
            ordered,
            by_id,
            stores,
        })
    }
    fn resolve(&self, entry: &Value) -> Option<&'a Value> {
        let primary = entry.get("entitlementId").is_some();
        if primary == entry.get("bundleId").is_some() {
            return None;
        }
        let key = text(&entry[if primary { "entitlementId" } else { "bundleId" }]);
        let &(r, p) = self.by_id.get(key)?;
        if primary == bundle(r) || id(r) != id(p) {
            return None;
        }
        if let Some(k) = entry.get("offerVerseKey") {
            if !primary {
                return None;
            }
            return list(&r["alternateOffers"])
                .find(|a| text(&a["verseKey"]).eq_ignore_ascii_case(text(k)));
        }
        Some(r)
    }
    fn validate_actor(&self, a: &Value) -> Result<()> {
        if a.get("outcome").is_some_and(|v| !v.is_string())
            || a.get("offerId").is_some_and(|v| !v.is_string())
        {
            return Err("Outcome and offerId must be strings.".into());
        }
        if !a.is_object() || obj(a).any(|(k, _)| !FIELDS.contains(&k.as_str())) {
            return Err(
                "Unknown scenario field. Use a synthetic country, platform, age and inventory."
                    .into(),
            );
        }
        for key in ["age", "country", "platform"] {
            let Some(value) = a.get(key) else { continue };
            let valid = match key {
                "age" => matches!(value.as_u64(), Some(0..=130)),
                "country" => edit::COUNTRIES
                    .split_ascii_whitespace()
                    .any(|x| x == text(value)),
                _ => edit::PLATFORMS.contains(&text(value)),
            };
            if !valid {
                return Err(format!("Choose a valid simulated {key}.").into());
            }
        }
        for key in ["inventory", "prices", "quantities"] {
            if a.get(key).is_some_and(|x| !x.is_object()) {
                return Err(format!("Expected {key} keyed by stable ID.").into());
            }
            for (k, n) in obj(&a[key]) {
                let &(r, p) = self
                    .by_id
                    .get(k.as_str())
                    .ok_or("Scenario uses an unknown item ID.")?;
                let valid = match key {
                    "inventory" => {
                        !bundle(r)
                            && id(r) == id(p)
                            && n.as_u64()
                                .is_some_and(|x| x <= count(&r["maxCount"]).min(LIMIT))
                    }
                    "prices" => runtime(r) && valid_price(n),
                    _ => {
                        bundle(r)
                            && n.is_object()
                            && obj(n).all(|(child, qty)| {
                                list(&r["items"]).any(|i| {
                                    i["entitlementId"] == *child
                                        && i["quantityBehavior"] == "runtime"
                                }) && self.by_id.get(child.as_str()).is_some_and(|(e, _)| {
                                    qty.as_u64()
                                        .is_some_and(|x| x <= count(&e["maxCount"]).min(LIMIT))
                                })
                            })
                    }
                };
                if !valid {
                    return Err(format!("Invalid {key} for {k}. Check the price step, quantity behavior and maximum held.").into());
                }
            }
        }
        if a.get("delivery")
            .is_some_and(|d| d != "direct" && d != "store")
        {
            return Err("Delivery must be direct or store.".into());
        }
        if a.get("storefront")
            .is_some_and(|k| !k.is_string() || !self.stores.iter().any(|(id, _, _)| k == *id))
        {
            return Err("Unknown storefront.".into());
        }
        Ok(())
    }
    fn expand(
        &self,
        r: &'a Value,
        a: &Value,
        mult: u64,
        plan: &mut Plan<'a>,
        depth: usize,
    ) -> Result<()> {
        if depth > 6 || plan.cost >= 4096 {
            return Err("Bundle expansion exceeds the safe preview limit.".into());
        }
        plan.cost += 1;
        if !bundle(r) {
            let &(_, owner) = self.by_id.get(id(r)).ok_or("Unknown entitlement")?;
            let qty = plan.units.entry(id(owner)).or_default();
            *qty = qty
                .checked_add(mult)
                .filter(|n| *n <= LIMIT)
                .ok_or("Quantity overflow")?;
            if let Some(retail) = plan.retail {
                plan.retail = mult
                    .checked_mul(count(&r["priceVBucks"]))
                    .and_then(|x| x.checked_add(retail))
                    .filter(|x| *x <= LIMIT);
            }
            return Ok(());
        }
        let first = depth == 0;
        if !first && preset::dynamic_bundle(r) {
            plan.reason("nested_runtime_bundle");
            return Ok(());
        }
        for entry in list(&r["items"]) {
            let Some(child) = self.resolve(entry) else {
                plan.reason("missing_reference");
                continue;
            };
            let key = id(child);
            let quantity = if entry["quantityBehavior"] == "runtime" {
                let k = text(&entry["entitlementId"]);
                let Some(n) = a["quantities"][id(r)][k].as_u64() else {
                    plan.reason("runtime_quantity_required");
                    continue;
                };
                n
            } else if entry["quantityBehavior"] == "fill-to-max" || r["dynamicRemaining"] == true {
                let owner = self.by_id[key].1;
                let n = count(&owner["maxCount"]).saturating_sub(count(&a["inventory"][id(owner)]));
                if n == 0 {
                    plan.reason("at_capacity");
                }
                n
            } else {
                count(&entry["quantity"])
            };
            if quantity > 0 {
                let total = mult
                    .checked_mul(quantity)
                    .filter(|t| *t <= LIMIT)
                    .ok_or("Bundle quantity overflow")?;
                self.expand(child, a, total, plan, depth + 1)?;
            }
        }
        Ok(())
    }
    fn plan(&self, r: &'a Value, a: &Value) -> Result<Plan<'a>> {
        let mut plan = Plan {
            retail: Some(0),
            price: r["priceVBucks"].as_u64().filter(|x| *x <= LIMIT),
            ..Default::default()
        };
        let direct = a["delivery"] == "direct";
        let rules = if r.get("itemType").is_some() {
            &r["offerRestrictions"]
        } else {
            &r["restrictions"]
        };
        for (key, field, blocked, unknown) in [
            (
                "country",
                "blockedCountryCodes",
                "country_blocked",
                "country_required",
            ),
            (
                "platform",
                "blockedPlatformFamilies",
                "platform_blocked",
                "platform_required",
            ),
        ] {
            if list(&rules[field]).next().is_some() {
                if a.get(key).is_none() {
                    plan.reason(unknown);
                } else if list(&rules[field]).any(|v| v == &a[key]) {
                    plan.reason(blocked);
                }
            }
        }
        if let Some(min) = rules["minimumPurchaseAge"].as_u64().filter(|n| *n > 0) {
            match a["age"].as_u64() {
                Some(age) if age < min => plan.reason("age_below_minimum"),
                None => plan.reason("age_required"),
                _ => (),
            }
        }
        if runtime(r) && direct {
            plan.price = a["prices"][id(r)].as_u64();
            if plan.price.is_none() {
                plan.reason("runtime_price_required");
            }
        }
        if !direct && bundle(r) && preset::dynamic_bundle(r) {
            plan.reason("direct_only");
        }
        if !valid_price(&r["priceVBucks"]) {
            plan.reason("invalid_price");
        }
        self.expand(r, a, 1, &mut plan, 0)?;
        if plan.units.is_empty() && !plan.reasons.contains(&"runtime_quantity_required") {
            plan.reason("empty_offer");
        }
        if plan.units.len() > 100
            || plan
                .units
                .values()
                .try_fold(0u64, |acc, n| acc.checked_add(*n).filter(|v| *v <= LIMIT))
                .is_none()
        {
            return Err("Reduce the number or quantities of items for this bundle.".into());
        }
        let mut capacity = vec![];
        for (&key, &add) in &plan.units {
            let owned = count(&a["inventory"][key]);
            let max = count(&self.by_id[key].0["maxCount"]);
            if add > max {
                capacity.push("exceeds_item_maximum");
            } else if owned >= max {
                capacity.push(if max == 1 {
                    "already_owned"
                } else {
                    "at_capacity"
                });
            } else if owned.saturating_add(add) > max {
                capacity.push("insufficient_capacity");
            }
        }
        for reason in capacity {
            plan.reason(reason);
        }
        Ok(plan)
    }
    fn describe(&self, r: &'a Value, a: &Value) -> Result<Value> {
        let p = self.plan(r, a)?;
        let lines:Vec<_>=p.units.iter().map(|(k,qty)|{
            let e=self.by_id[k].0;
            json!({"id":k,"name":e["name"],"quantity":qty,"owned":count(&a["inventory"][*k]),"limit":e["maxCount"],"type":e["itemType"],"autoConsume":e["autoConsume"]==true,"paidRandom":e["flags"]["paidRandomItem"]==true,"odds":e["flags"]["paidRandomItemOdds"]})
        }).collect();
        let price_mode = if runtime(r) {
            if a["delivery"] == "direct" {
                "runtime"
            } else {
                "catalog_fallback"
            }
        } else {
            "fixed"
        };
        let comparison = if bundle(r)
            && !p.reasons.iter().any(|r| {
                matches!(
                    *r,
                    "runtime_quantity_required"
                        | "missing_reference"
                        | "nested_runtime_bundle"
                        | "empty_offer"
                )
            }) {
            p.retail.zip(p.price).map(|(retail,price)|json!({"standalone":retail,"difference":retail as i64-price as i64}))
        } else {
            None
        };
        Ok(
            json!({"id":id(r),"price":p.price,"pricing":price_mode,"items":lines,"available":p.reasons.is_empty(),"reasons":p.reasons,"comparison":comparison}),
        )
    }
    fn preview(&self, a: &Value) -> Result<Value> {
        let direct = a["delivery"] == "direct";
        let store = text(&a["storefront"]);
        let mut skipped = vec![];
        let collection = if direct {
            self.ordered.clone()
        } else {
            let entries = self
                .stores
                .iter()
                .find(|(k, _, _)| *k == store)
                .ok_or("Unknown storefront")?
                .2;
            list(entries)
                .filter_map(|item| {
                    let r = self.resolve(item)?;
                    if bundle(r) && preset::dynamic_bundle(r) {
                        skipped.push(id(r));
                        None
                    } else {
                        Some(r)
                    }
                })
                .collect()
        };
        if collection.len() > 4096 {
            return Err("Storefront exceeds the safe preview limit.".into());
        }
        let listings = collection
            .into_iter()
            .map(|r| self.describe(r, a))
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"listings":listings,"directOnly":skipped,"storefront":store,"delivery":if direct{"direct"}else{"store"}}),
        )
    }
}
#[derive(Default)]
struct Plan<'a> {
    units: BTreeMap<&'a str, u64>,
    price: Option<u64>,
    retail: Option<u64>,
    reasons: Vec<&'static str>,
    cost: usize,
}
impl Plan<'_> {
    fn reason(&mut self, code: &'static str) {
        if !self.reasons.contains(&code) {
            self.reasons.push(code);
        }
    }
}
/// The same schema serves the desktop, CLI, stdio and project clients.
pub fn run(action: &str, v: &Value, scenario: &Value) -> Result<Value> {
    let index = Index::new(v)?;
    if !matches!(action, "check" | "record_matrix") {
        index.validate_actor(scenario)?;
    }
    let mut result = match action {
        "audit" => index.audit()?,
        "preview" => index.preview(scenario)?,
        "simulate" => index.simulate(scenario)?,
        "matrix" => index.matrix(scenario)?,
        "record" => index.record(scenario)?,
        "record_matrix" => index.record_matrix(scenario)?,
        "check" => index.replay(scenario)?,
        _ => {
            return Err(
                "Choose preview, audit, simulate, matrix, record, record_matrix or check.".into(),
            )
        }
    };
    result["format"] = json!(FORMAT);
    result["environment"] = json!("local-simulation");
    result["realTransactions"] = json!(false);
    result["projectWrites"] = json!(false);
    Ok(result)
}

/// Compare the same saved results with the current and proposed catalog. This
/// reports impact without applying operations or retaining a writable proposal.
pub fn projected(v: &Value, binding: bool, suite: &Value, ops: &Value) -> Result<Value> {
    saved::parse(suite)?;
    let (_, next) = crate::review::preview_with_catalog(v, binding, ops)?;
    let current = run("check", v, suite)?;
    let mut future = run("check", &next, suite)?;
    future["projection"] = saved::transition(&current, &future)?;
    future["dryRun"] = json!(true);
    Ok(future)
}

pub fn tool() -> Value {
    json!({"name":"utm_lab","description":"Local, read-only storefront preview, economy audit and deterministic mock purchase traces. No real transactions, player accounts or editor calls. Keys are stable IDs. Matrix runs direct helpers. Record returns a suite for one scenario. For record_matrix, reuse the matrix player in scenario and select 1 to 64 passed cells in cases. Only supply offerId and case from each result. Omit delivery, storefront and outcome. Check compares a supplied suite with this draft. Include operations with check to test a projected patch without applying it. No test files are opened through this tool.","inputSchema":{
        "type":"object","additionalProperties":false,"required":["action"],"properties":{
            "action":{"type":"string","enum":["preview","audit","simulate","matrix","record","record_matrix","check"]},
            "cases":{"type":"array","description":"For record_matrix only. Distinct passed cells of the same matrix, in the desired order.","minItems":1,"maxItems":saved::MAX_CASES,"uniqueItems":true,
                "items":{"type":"object","additionalProperties":false,"required":["offerId","case"],"properties":{
                    "offerId":{"type":"string","minLength":1},"case":{"type":"string","enum":matrix::OUTCOMES.into_iter().chain(["capacity"]).collect::<Vec<_>>()}
                }}},
            "operations":{"type":"array","minItems":1,"maxItems":256,"items":{"type":"object"},
                "description":"Optional on check only. A native catalog patch to evaluate in memory. No file writes or preflight token."},
            "suite":{"type":"object","description":"For check only. Supply the suite object returned by record or record_matrix, with up to 64 distinct checks.","additionalProperties":false,
                "required":["format","checks"],"properties":{"format":{"const":saved::VERSION},
                "checks":{"type":"array","minItems":1,"maxItems":saved::MAX_CASES,"items":{
                    "type":"object","additionalProperties":false,"required":["label","scenario","expected"],
                    "properties":{"label":{"type":"string"},"scenario":{"type":"object"},"expected":{"type":"object"}}}}}},
            "scenario":{"type":"object","additionalProperties":false,"properties":{
                "country":{"type":"string","description":"Synthetic ISO two-letter uppercase code"},
                "age":{"type":"integer","minimum":0,"maximum":130},
                "platform":{"type":"string","enum":edit::PLATFORMS},
                "delivery":{"type":"string","enum":["store","direct"]},
                "storefront":{"type":"string","description":"Store ID. Empty for All Offers."},
                "offerId":{"type":"string","description":"Required for simulate and record. Omit to test all listings in a matrix."},
                "inventory":{"type":"object","additionalProperties":{"type":"integer","minimum":0}},
                "prices":{"type":"object","additionalProperties":{"type":"integer","minimum":50,"maximum":5000,"multipleOf":50}},
                "quantities":{"type":"object","additionalProperties":{"type":"object","additionalProperties":{"type":"integer","minimum":0}}},
                "outcome":{"type":"string","enum":matrix::OUTCOMES}
            }}
        }
    }})
}
pub fn call(v: &Value, a: &Value) -> Result<Value> {
    call_with_binding(v, false, a)
}

pub fn call_with_binding(v: &Value, binding: bool, a: &Value) -> Result<Value> {
    if a["action"] == "check" {
        if a.as_object().is_none_or(|o| {
            !o.contains_key("suite")
                || o.keys()
                    .any(|key| !matches!(key.as_str(), "action" | "suite" | "operations"))
        }) || a["suite"]["format"] != saved::VERSION
        {
            return Err("Pass action check and the suite from record.".into());
        }
        return match a.get("operations") {
            Some(ops) => projected(v, binding, &a["suite"], ops),
            None => run("check", v, &a["suite"]),
        };
    }
    if a["action"] == "record_matrix" {
        let mut request = a.clone();
        request
            .as_object_mut()
            .ok_or("Expected a matrix selection.")?
            .remove("action");
        return run("record_matrix", v, &request);
    }
    if !a.is_object() || obj(a).any(|(k, _)| k != "action" && k != "scenario") {
        return Err("Expected action and optional scenario.".into());
    }
    run(
        text(&a["action"]),
        v,
        a.get("scenario").unwrap_or(&json!({})),
    )
}
