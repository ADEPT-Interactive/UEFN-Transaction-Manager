//! Rules shared by the editor, command line, MCP and the Verse generator.
//! These are local authoring checks. They cannot predict moderation outcomes.
use crate::{
    edit::{list, rows, text},
    json, preset, Value,
};
use std::collections::{BTreeMap, HashMap, HashSet};

mod language;
mod symbols;

type Problems = Vec<Value>;
const EXACT_MAX: u64 = 9_007_199_254_740_991;

fn increment<'a>(values: &mut BTreeMap<&'a str, u64>, id: &'a str, amount: u64) {
    let old = values.entry(id).or_default();
    *old = old.saturating_add(amount).min(EXACT_MAX + 1);
}

/// Expand each distinct bundle at most once per level. A remaining edge after
/// five levels means a cycle or excessive nesting. Paths that converge must
/// add, even if two parents use different offer variants for the same item.
fn totals<'a>(
    b: &'a Value,
    bundles: &HashMap<&'a str, &'a Value>,
    issues: &mut Problems,
    limits: &HashMap<&str, u64>,
) {
    let root = text(&b["id"]);
    let mut quantities = BTreeMap::new();
    let mut frontier = BTreeMap::from([(root, 1_u64)]);
    for _ in 0..5 {
        if frontier.is_empty() {
            break;
        }
        let mut next = BTreeMap::new();
        for (id, count) in frontier {
            let Some(row) = bundles.get(id) else { continue };
            for e in list(&row["items"]) {
                let Some(q) = e["quantity"].as_u64() else {
                    continue;
                };
                let amount = q.saturating_mul(count);
                if let Some(key) = e["entitlementId"].as_str() {
                    increment(&mut quantities, key, amount);
                } else if let Some(child) = e["bundleId"].as_str() {
                    increment(&mut next, child, amount);
                }
            }
        }
        frontier = next;
    }
    if !frontier.is_empty() {
        issues.push(json!({"id":root,"field":"items","rule":"bundle_cycle_or_depth","via":frontier.keys().next()}));
        return;
    }
    if quantities.len() > 100 {
        issues.push(json!({"id":root,"field":"items","rule":"max_distinct_entitlements","actual":quantities.len()}));
        return;
    }
    for (item, n) in quantities {
        if n > EXACT_MAX {
            issues.push(json!({"id":root,"field":"items","rule":"bundle_effective_quantity_overflow","entitlementId":item}));
        } else if let Some(max) = limits.get(item).filter(|&&limit| n > limit) {
            issues.push(json!({"id":root,"field":"items","rule":"bundle_effective_quantity","entitlementId":item,"actual":n,"limit":max}));
        }
    }
}

fn membership(
    entries: &Value,
    group: Option<&Value>,
    bundles: &HashMap<&str, &Value>,
    issues: &mut Problems,
    warnings: &mut Problems,
) {
    if !entries.is_array() {
        return;
    }
    let field = if group.is_some() {
        "entries"
    } else {
        "allOffers"
    };
    let id = group.and_then(|r| r["id"].as_str());
    if list(entries).next().is_none() {
        let rule = if id.is_some() {
            "offer_display_entries_min"
        } else {
            "all_offers_empty"
        };
        warnings.push(json!({"field":field,"id":id,"rule":rule}));
    }
    for entry in list(entries) {
        if let Some(key) = entry["bundleId"].as_str() {
            if bundles.get(key).is_some_and(|r| preset::dynamic_bundle(r)) {
                issues.push(json!({"id":id,"field":field,"rule":"dynamic_bundle_storefront_unsupported","bundleId":key}));
            }
        }
    }
}

pub(crate) fn extend(v: &Value, issues: &mut Problems, warnings: &mut Problems) -> Value {
    let mut lengths = json!({});
    symbols::check(v, issues);
    let bundles = list(&v["bundles"])
        .map(|b| (text(&b["id"]), b))
        .collect::<HashMap<_, _>>();
    let limits = list(&v["entitlements"])
        .map(|r| (text(&r["id"]), r["maxCount"].as_u64().unwrap_or(0)))
        .collect::<HashMap<_, _>>();
    let s = &v["storefrontMembership"];
    membership(&s["allOffers"], None, &bundles, issues, warnings);
    for g in list(&s["focused"]).chain(list(&v["offerDisplayGroups"])) {
        membership(&g["entries"], Some(g), &bundles, issues, warnings);
    }
    for b in list(&v["bundles"]) {
        totals(b, &bundles, issues, &limits);
    }
    for (r, owner) in rows(v) {
        let id = &r["id"];
        // The same formatter is used for generated copy and bounds checks.
        if let Ok(copy) = crate::verse::description(v, r, owner) {
            let n = copy.chars().count();
            if let Some(key) = id.as_str() {
                lengths[key] = json!(n)
            }
            if n > 500 && text(&r["description"]).chars().count() <= 500 {
                issues.push(json!({"id":id,"field":"description","rule":"generated_description_length","actual":n,"limit":500}));
            }
        }
        if text(&r["durationDescription"]).trim().is_empty()
            && language::timed(text(&r["description"]))
        {
            issues
                .push(json!({"id":id,"field":"durationDescription","rule":"duration_disclosure"}));
        }
        for (field, value) in [
            ("name", &r["name"]),
            ("shortDescription", &r["shortDescription"]),
            ("description", &r["description"]),
            ("durationDescription", &r["durationDescription"]),
            (
                "flags.paidRandomItemOdds",
                &r["flags"]["paidRandomItemOdds"],
            ),
        ] {
            let value = text(value);
            if !value.is_empty() {
                language::check(id, field, value, issues, warnings)
            }
        }
    }
    if let Some(cfg) = v.get("generatedModuleConfiguration") {
        let mut keys = HashSet::new();
        for field in [
            "assetFolderName",
            "deviceClassName",
            "infoModuleName",
            "entitlementsModuleName",
            "pricesModuleName",
            "offersModuleName",
        ] {
            let name = text(&cfg[field]);
            if !crate::edit::ident(name) {
                issues.push(json!({"field":field,"rule":"config_identifier"}));
            } else if !keys.insert(name.to_ascii_lowercase()) {
                issues.push(json!({"field":field,"rule":"config_identifier_unique"}));
            }
        }
    }
    lengths
}
