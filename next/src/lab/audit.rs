use super::*;

fn add(issues: &mut Vec<Value>, severity: &str, code: &str, key: &str, field: &str, detail: &str) {
    issues.push(json!({"severity":severity,"code":code,"id":key,"field":field,"message":detail}));
}

impl Index<'_> {
    pub(super) fn audit(&self) -> Result<Value> {
        let mut issues = vec![];
        let report = edit::validate(self.data);
        for (group, level) in [("issues", "error"), ("warnings", "warning")] {
            for i in list(&report[group]) {
                add(
                    &mut issues,
                    level,
                    text(&i["rule"]),
                    id(i),
                    text(&i["field"]),
                    &text(&i["rule"]).replace('_', " "),
                );
            }
        }
        if let Err(e) = preset::config(&self.data["generatedModuleConfiguration"]) {
            add(
                &mut issues,
                "error",
                "configuration",
                "",
                "modules",
                &e.to_string(),
            );
        }
        if report["valid"] == true {
            if let Err(e) = crate::verse::generate(self.data, false) {
                add(
                    &mut issues,
                    "error",
                    "generator",
                    "",
                    "verse",
                    &e.to_string(),
                )
            }
        }
        let mut comparisons = vec![];
        let mut links = vec![];
        let mut nodes = vec![];
        let mut reached = HashSet::new();
        let mut direct = HashSet::new();
        let mut adjacency: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut entries = HashMap::<&str, Vec<&str>>::new();
        let mut signatures = BTreeMap::<String, &Value>::new();
        for &(store, name, members) in &self.stores {
            let source = format!("store:{store}");
            nodes.push(json!({"key":source,"id":store,"type":"store","name":name}));
            let mut actual = 0;
            for m in list(members) {
                let Some(r) = self.resolve(m) else {
                    continue;
                };
                if bundle(r) && preset::dynamic_bundle(r) {
                    add(&mut issues,"warning","dynamic_bundle_not_listed",id(r),"items",&format!("{name} skips this runtime bundle. Open it through its generated helper."));
                    continue;
                }
                if runtime(r) {
                    add(&mut issues,"info","catalog_price_used",id(r),"priceVBucks",&format!("{name} shows the catalog price. Runtime prices are supplied to the purchase helper."));
                }
                actual += 1;
                direct.insert(id(r));
                entries.entry(id(r)).or_default().push(store);
                links.push(json!({"from":source,"to":format!("offer:{}",id(r)),"type":"lists"}));
            }
            if actual == 0 {
                add(
                    &mut issues,
                    "warning",
                    "empty_store",
                    store,
                    "entries",
                    &format!("{name} has no eligible listings."),
                );
            }
        }
        for &r in &self.ordered {
            let key = id(r);
            let root = self.by_id[key].1;
            if key != id(root) {
                links.push(json!({"from":format!("offer:{key}"),"to":format!("offer:{}",id(root)),"type":"shares_ownership"}));
            }
            for m in list(&r["items"]) {
                if let Some(child) = self.resolve(m) {
                    adjacency.entry(key).or_default().push(id(child));
                    links.push(json!({"from":format!("offer:{key}"),"to":format!("offer:{}",id(child)),"type":"includes","quantity":m["quantity"],"behavior":m["quantityBehavior"]}));
                    if !m["quantityBehavior"].is_null() && m["bundleId"].is_string()
                        || bundle(child) && preset::dynamic_bundle(child)
                    {
                        add(&mut issues,"error","nested_dynamic",key,"items","Keep nested bundles fixed or replace them with individual entitlement entries.");
                    }
                    if child.get("offerRestrictions").is_some()
                        || child.get("restrictions").is_some()
                    {
                        add(&mut issues,"info","review_child_rules",key,"restrictions","A member has purchase restrictions. Compare the bundle rules with its member offers.");
                    }
                }
            }
            if r["flags"]["paidRandomItem"] == true {
                let odds = text(&r["flags"]["paidRandomItemOdds"]);
                if !odds.chars().any(|c| c.is_ascii_digit()) {
                    add(
                        &mut issues,
                        "warning",
                        "numeric_odds",
                        key,
                        "flags.paidRandomItemOdds",
                        "Review the actual numerical odds shown to players.",
                    );
                }
            }
            if text(&r["iconTexture"])
                .to_lowercase()
                .contains("placeholder")
            {
                add(
                    &mut issues,
                    "info",
                    "placeholder",
                    key,
                    "iconTexture",
                    "Replace the placeholder with the final project texture.",
                );
            }
            if !text(&r["durationDescription"]).trim().is_empty()
                && text(&r["durationDescription"]).len() > 500
            {
                add(
                    &mut issues,
                    "warning",
                    "duration_length",
                    key,
                    "durationDescription",
                    "Check the duration disclosure in the player view.",
                );
            }
            if bundle(r) && preset::dynamic_bundle(r) {
                comparisons.push(json!({"id":key,"type":"runtime","price":r["priceVBucks"]}));
                continue;
            }
            let p = match self.plan(r, &json!({"delivery":"store"})) {
                Ok(p) => p,
                Err(e) => {
                    add(
                        &mut issues,
                        "error",
                        "expansion",
                        key,
                        "items",
                        &e.to_string(),
                    );
                    continue;
                }
            };
            if p.reasons.contains(&"exceeds_item_maximum") {
                add(
                    &mut issues,
                    "error",
                    "aggregate_max",
                    key,
                    "items",
                    "Nested contents exceed an entitlement’s maximum. Reduce a quantity.",
                );
            }
            if bundle(r)
                && !p.reasons.iter().any(|k| {
                    matches!(
                        *k,
                        "missing_reference" | "nested_runtime_bundle" | "empty_offer"
                    )
                })
            {
                if let Some(total) = p.retail {
                    let price = count(&r["priceVBucks"]);
                    let difference = total as i64 - price as i64;
                    if difference < 0 {
                        add(&mut issues,"warning","bundle_premium",key,"priceVBucks",&format!("This bundle costs {} V-Bucks more than the included offers at list prices.",-difference));
                    }
                    comparisons.push(json!({"id":key,"type":"fixed","price":price,"standalone":total,"difference":difference,"quantities":p.units}));
                } else {
                    add(
                        &mut issues,
                        "warning",
                        "comparison_too_large",
                        key,
                        "items",
                        "Quantities are too large for a reliable comparison.",
                    );
                }
            }
            if !p.units.is_empty() && !runtime(r) {
                let rules = if r.get("itemType").is_some() {
                    &r["offerRestrictions"]
                } else {
                    &r["restrictions"]
                };
                let signature = json!([p.units, rules, r["durationDescription"]]).to_string();
                if let Some(first) = signatures.get(&signature) {
                    let same = first["priceVBucks"] == r["priceVBucks"];
                    add(&mut issues,"info",if same{"equivalent_listing"}else{"price_overlap"},key,"priceVBucks",
                        &format!("Same items, quantities and listing rules as {}. Compare pricing and store placement.",text(&first["name"])));
                } else {
                    signatures.insert(signature, r);
                }
            }
        }
        let mut queue = direct.iter().copied().collect::<Vec<_>>();
        while let Some(next) = queue.pop() {
            if !reached.insert(next) {
                continue;
            }
            if let Some(children) = adjacency.get(next) {
                queue.extend(children);
            }
        }
        for &r in &self.ordered {
            let key = id(r);
            let kind = if bundle(r) {
                "bundle"
            } else if id(self.by_id[key].1) != key {
                "alternate"
            } else {
                text(&r["itemType"])
            };
            let bound = r["triggers"]["generateButtonBinding"] == true
                || r["triggers"]["generateTriggerBinding"] == true;
            let route = if direct.contains(key) {
                "listed"
            } else if reached.contains(key) {
                "bundle"
            } else if bound {
                "binding"
            } else {
                "code_only"
            };
            if route == "code_only" {
                add(&mut issues,"info","code_only",key,"entries","No route through a storefront, listed bundle or generated input binding. Verify the direct Verse call or add a listing.");
            }
            nodes.push(json!({"key":format!("offer:{key}"),"id":key,"type":kind,"name":r["name"],"route":route,"stores":entries.get(key)}));
        }
        let errors = issues.iter().filter(|r| r["severity"] == "error").count();
        let warnings = issues.iter().filter(|r| r["severity"] == "warning").count();
        Ok(
            json!({"issues":issues,"errors":errors,"warnings":warnings,"comparisons":comparisons,
            "graph":{"nodes":nodes,"edges":links},"coverage":{"offers":self.ordered.len(),"listed":direct.len(),"storeReachable":reached.len()},
            "comparisonBasis":"Included entitlement offers at catalog prices. Runtime choices and unseen player-specific rules are excluded."}),
        )
    }
}
