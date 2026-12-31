use crate::catalog::Result;
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn ident(s: &str) -> bool {
    !s.is_empty() && !s.as_bytes()[0].is_ascii_digit() && s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')
    && !"abstract allocates and as block break class computes concrete continue decides defer do else enum event external failure false final for if in interface internal loop macro module native no_rollback not or private protected public reads return scoped self set struct super suspends then this transacts true unique using var where weak_map writes".split_whitespace().any(|x|x.eq_ignore_ascii_case(s))
}
pub fn rows(v: &Value) -> Vec<(&Value, &Value)> {
    let mut out = vec![];
    for e in list(&v["entitlements"]) {
        out.push((e, e));
        for a in list(&e["alternateOffers"]) {
            out.push((a, e))
        }
    }
    out.extend(list(&v["bundles"]).map(|b| (b, b)));
    out
}

fn entries(v: &Value, items: &Value, bundle: bool) -> bool {
    let mut seen = HashSet::new();
    items.is_array()
        && list(items).all(|i| {
            let is_item = i.get("entitlementId").is_some();
            if is_item == i.get("bundleId").is_some() {
                return false;
            }
            let (group, id) = if is_item {
                ("entitlements", &i["entitlementId"])
            } else {
                ("bundles", &i["bundleId"])
            };
            let Some(target) = list(&v[group]).find(|e| e["id"] == *id) else {
                return false;
            };
            let key = text(&i["offerVerseKey"]);
            if i.get("offerVerseKey").is_some()
                && (!is_item
                    || key.is_empty()
                    || !list(&target["alternateOffers"])
                        .any(|a| text(&a["verseKey"]).eq_ignore_ascii_case(key)))
            {
                return false;
            }
            if !seen.insert((
                text(id),
                if bundle {
                    String::new()
                } else {
                    key.to_ascii_lowercase()
                },
            )) {
                return false;
            }
            if !bundle {
                return true;
            }
            let Some(q @ 1..=9007199254740991) = i["quantity"].as_u64() else {
                return false;
            };
            match i.get("quantityBehavior") {
                None => !is_item || q <= target["maxCount"].as_u64().unwrap_or(0),
                Some(mode) => is_item && matches!(text(mode), "runtime" | "fill-to-max"),
            }
        })
}
// v4.6.1 src/constants/offerRestrictions.ts. ISO 3166-1 alpha-2 only.
pub const COUNTRIES:&str="AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW";
pub const PLATFORMS: [&str; 9] = [
    "Android",
    "iOS",
    "macOS",
    "Nintendo",
    "PlayStation",
    "Windows",
    "Xbox",
    "Luna",
    "GeForceNow",
];
pub fn validate(v: &Value) -> Value {
    let mut issues = vec![];
    let mut warnings = vec![];
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    for k in list(&v["retiredVerseKeys"]) {
        if !ident(text(k)) || !keys.insert(text(k).to_ascii_lowercase()) {
            issues.push(json!({"field":"retiredVerseKeys","rule":"invalid_or_duplicate"}));
        }
    }
    let membership = &v["storefrontMembership"];
    let mut public_names = HashSet::new();
    let mut check = |r: &Value, kind: &str| {
        let store = kind == "storefront";
        let mut issue =
            |field: &str, rule: &str| issues.push(json!({"id":r["id"],"field":field,"rule":rule}));
        let id = text(&r["id"]);
        if id.trim().is_empty() || !ids.insert(id.to_owned()) {
            issue("id", "required_unique")
        }
        let key = text(&r["verseKey"]);
        // 4.6.1 canonicalBundle serializes { priceBehavior: undefined }
        // as {} when converting dynamicRemaining. Keep these published bytes.
        if r.get("dynamicOffer").is_some_and(|d| {
            let legacy_marker = kind == "bundle"
                && d.as_object().is_some_and(|o| o.is_empty())
                && (r["dynamicRemaining"] == true
                    || list(&r["items"]).any(|item| item["quantityBehavior"] == "fill-to-max"));
            !legacy_marker && d["priceBehavior"] != "runtime"
        }) {
            issue("dynamicOffer", "invalid_price_behavior")
        }
        if !ident(key) || !keys.insert(key.to_ascii_lowercase()) {
            issue("verseKey", "invalid_duplicate_or_retired")
        }
        if let Some(identity) = r.get("publicIdentity") {
            if !crate::identity::valid_stored(identity, kind) {
                issue("publicIdentity", "invalid_stem")
            } else if !crate::identity::valid_overrides(identity, kind) {
                warnings.push(json!({"id":id,"field":"publicIdentity","rule":"inherited_identity"}))
            }
        }
        let fallback = crate::identity::api(key);
        let api = r["publicIdentity"]["apiStem"].as_str().unwrap_or(&fallback);
        if !crate::identity::safe(api) || !public_names.insert(api.to_ascii_lowercase()) {
            issue("verseKey", "reserved_or_duplicate_public_symbol")
        }
        if r.get("durationDescription").is_some_and(|x| !x.is_string()) {
            issue("durationDescription", "text_required")
        }
        if r.get("generateTriggerBinding")
            .is_some_and(|x| !x.is_boolean())
        {
            issue("generateTriggerBinding", "boolean_required")
        }
        for (field, max) in [
            ("name", 50),
            ("shortDescription", 100),
            ("description", 500),
        ] {
            if store && field != "name" {
                continue;
            }
            let s = text(&r[field]);
            if s.trim().is_empty() || s.chars().count() > max {
                issue(field, "required_or_too_long")
            }
        }
        if store {
            if !entries(v, &r["entries"], false) {
                issue("entries", "invalid_membership")
            }
            return;
        }
        if !matches!(r["priceVBucks"].as_u64(),Some(n @ 50..=5000) if n%50==0) {
            issue("priceVBucks", "price_bounds_and_step")
        }
        for field in ["autoConsume", "dynamicRemaining"] {
            if r.get(field).is_some_and(|v| !v.is_boolean()) {
                issue(field, "boolean_required")
            }
        }
        if let Some(t) = r.get("triggers") {
            if !t
                .as_object()
                .is_some_and(|o| o.values().all(Value::is_boolean))
            {
                issue("triggers", "boolean_bindings_required")
            }
        }
        let icon = text(&r["iconTexture"]);
        if !icon.contains('.') || !icon.split('.').all(ident) {
            issue("iconTexture", "texture_expression")
        }
        for field in ["offerRestrictions", "restrictions"] {
            if let Some(s) = r.get(field) {
                if !s.is_object()
                    || ["blockedCountryCodes", "blockedPlatformFamilies"]
                        .iter()
                        .any(|k| {
                            s.get(*k)
                                .is_some_and(|a| !a.is_array() || list(a).any(|x| !x.is_string()))
                        })
                {
                    issue(field, "invalid_restrictions")
                } else {
                    for k in ["blockedCountryCodes", "blockedPlatformFamilies"] {
                        let mut seen = HashSet::new();
                        for val in list(&s[k]) {
                            let val = text(val);
                            if k == "blockedCountryCodes"
                                && !COUNTRIES.split_ascii_whitespace().any(|c| c == val)
                            {
                                issue(field, "country_code")
                            }
                            if k == "blockedPlatformFamilies" && !PLATFORMS.contains(&val) {
                                issue(field, "platform_family")
                            }
                            if !seen.insert(val) {
                                warnings.push(
                                    json!({"id":id,"field":field,"rule":"restriction_duplicate"}),
                                )
                            }
                        }
                    }
                }
            }
            if r[field]
                .get("minimumPurchaseAge")
                .is_some_and(|x| !matches!(x.as_u64(), Some(0..=9007199254740991)))
            {
                issue(field, "minimum_purchase_age")
            }
        }
    };
    for (r, p) in rows(v) {
        check(
            r,
            if r.get("items").is_some() {
                "bundle"
            } else if std::ptr::eq(r, p) {
                "entitlement"
            } else {
                "alternate_offer"
            },
        )
    }
    for r in list(&membership["focused"]).chain(list(&v["offerDisplayGroups"])) {
        check(r, "storefront")
    }
    if !membership.is_null() && !entries(v, &membership["allOffers"], false) {
        issues.push(json!({"field":"allOffers","rule":"invalid_membership"}))
    }
    for r in list(&v["entitlements"]) {
        if r["itemType"] == "durable" && r["autoConsume"] == true {
            issues.push(json!({"id":r["id"],"field":"autoConsume","rule":"durable_not_consumable"}))
        }
        if r["flags"]
            .get("paidRandomItemOdds")
            .is_some_and(|x| !x.is_string())
        {
            issues.push(
                json!({"id":r["id"],"field":"flags.paidRandomItemOdds","rule":"text_required"}),
            );
        }
        let paid = r["flags"]["paidRandomItem"] == true;
        let odds = !text(&r["flags"]["paidRandomItemOdds"]).trim().is_empty();
        if paid != odds {
            warnings.push(json!({"id":r["id"],"field":"flags.paidRandomItemOdds","rule":if paid{"paid_random_odds_required"}else{"random_item_odds_unused"}}))
        }
        if ["paidArea", "paidRandomItem", "consequentialToGameplay"]
            .iter()
            .any(|k| !r["flags"][*k].is_boolean())
        {
            issues.push(json!({"id":r["id"],"field":"flags","rule":"boolean_required"}));
        }
        if r.get("items").is_some()
            || !matches!(
                (text(&r["itemType"]), r["maxCount"].as_u64()),
                ("durable", Some(1)) | ("consumable", Some(1..=10_000_000))
            )
        {
            issues.push(json!({"id":r["id"],"field":"maxCount","rule":"invalid_type_or_count"}))
        }
        if r.get("alternateOffers").is_some_and(|a| !a.is_array()) {
            issues.push(json!({"id":r["id"],"field":"alternateOffers","rule":"array_required"}))
        }
    }
    for b in list(&v["bundles"]) {
        if b["dynamicRemaining"] == true
            || list(&b["items"]).any(|e| e["quantityBehavior"] == "fill-to-max")
        {
            let items = &b["items"];
            if list(items).count() != 1
                || items[0]["quantity"] != 1
                || !items[0]["entitlementId"].is_string()
                || items[0]["quantityBehavior"] == "runtime"
                || b["dynamicOffer"]["priceBehavior"] == "runtime"
            {
                issues.push(json!({"id":b["id"],"field":"items","rule":"invalid_fill_to_max"}));
            }
        }
        if list(&b["items"]).next().is_none() || !entries(v, &b["items"], true) {
            issues.push(json!({"id":b["id"],"field":"items","rule":"invalid_reference_quantity_cycle_or_depth"}))
        }
    }
    if let Err(reason) = crate::catalog::editable_shape(v) {
        issues.push(
            json!({"field":"catalog","rule":"invalid_structure","detail":reason.to_string()}),
        );
    }
    let generated_lengths = crate::checks::extend(v, &mut issues, &mut warnings);
    let draft_ok = issues.is_empty();
    if list(&v["entitlements"]).next().is_none() {
        issues.push(json!({"field":"entitlements","rule":"entitlements_min"}))
    }
    json!({"valid":issues.is_empty(),"draftValid":draft_ok,"generatedLengths":generated_lengths,"issues":issues,"warnings":warnings,"scope":"catalog-v1"})
}

// Draft only. No path, editor or filesystem capability.
pub fn patch(mut v: Value, ops: &Value) -> Result<Value> {
    if validate(&v)["draftValid"] != true {
        return Err("validate and resolve input issues before patching".into());
    }
    // A delete followed by a create must not silently give an existing
    // reference, image or agent selection to an unrelated offer.
    let records = |value: &Value| {
        rows(value)
            .into_iter()
            .map(|(r, _)| r)
            .chain(list(&value["storefrontMembership"]["focused"]))
            .map(|r| (text(&r["id"]).to_owned(), r["verseKey"].clone()))
            .collect::<std::collections::HashMap<_, _>>()
    };
    let original = list(ops)
        .any(|op| op["op"] == "delete")
        .then(|| records(&v));
    apply_ops(&mut v, ops)?;
    let mut report = validate(&v);
    if let Some(old) = original {
        for (id, k) in records(&v) {
            if old.get(&id).is_some_and(|before| before != &k) {
                report["valid"] = json!(false);
                report["draftValid"] = json!(false);
                if let Some(entries) = report["issues"].as_array_mut() {
                    entries.push(json!({"field":"id","id":id,"rule":"retired_id_reuse"}));
                }
            }
        }
    }
    if report["draftValid"] == true {
        Ok(json!({"validation":report,"catalog":v}))
    } else {
        Ok(json!({"validation":report}))
    }
}

fn apply_ops(v: &mut Value, ops: &Value) -> Result<()> {
    if v["schemaVersion"] != 4 || v.get("offerDisplayGroups").is_some() {
        return Err("patch requires canonical schema 4".into());
    }
    let ops = ops.as_array().ok_or("expected operations array")?;
    if !(1..=256).contains(&ops.len()) {
        return Err("expected 1–256 operations".into());
    }
    for op in ops {
        if !op.as_object().is_some_and(|o| {
            o.keys()
                .all(|k| matches!(k.as_str(), "op" | "group" | "id" | "parentId" | "value"))
        }) {
            return Err("unexpected operation property".into());
        }
        let group = text(&op["group"]);
        let target = match group {
            "entitlements" | "bundles" => &mut v[group],
            "alternateOffers" => &mut v["entitlements"]
                .as_array_mut()
                .ok_or("missing entitlements")?
                .iter_mut()
                .find(|e| e["id"] == op["parentId"])
                .ok_or("unknown parent")?["alternateOffers"],
            "focused" if v["storefrontMembership"].is_object() => {
                &mut v["storefrontMembership"]["focused"]
            }
            "allOffers" if op["op"] == "set" && op["value"].is_array() => {
                if !v["storefrontMembership"].is_object() {
                    return Err("missing storefrontMembership".into());
                }
                v["storefrontMembership"]["allOffers"] = op["value"].clone();
                continue;
            }
            _ => return Err("unknown group or action".into()),
        };
        if target.is_null() && op["op"] == "create" {
            *target = json!([])
        }
        let records = target.as_array_mut().ok_or("expected collection")?;
        let item = &op["value"];
        if op["op"] == "create"
            && item.is_object()
            && item["id"].is_string()
            && !records.iter().any(|r| r["id"] == item["id"])
        {
            if std::iter::once(item)
                .chain(list(&item["alternateOffers"]))
                .any(|r| r.get("publicIdentity").is_some())
            {
                return Err(
                    "Use the reviewed identity migration to adopt issued public symbols.".into(),
                );
            }
            records.push(item.clone());
            continue;
        }
        let id = op["id"].as_str().ok_or("missing id")?;
        let i = records
            .iter()
            .position(|r| r["id"] == id)
            .ok_or("unknown id")?;
        if op["op"] == "delete" {
            let old = records.remove(i);
            let retired = &mut v["retiredVerseKeys"];
            if retired.is_null() {
                *retired = json!([])
            }
            for row in std::iter::once(&old).chain(list(&old["alternateOffers"])) {
                retired
                    .as_array_mut()
                    .ok_or("invalid retired keys")?
                    .push(row["verseKey"].clone());
            }
        } else if op["op"] == "update" {
            let old_fill_marker = group == "bundles"
                && records[i]["dynamicOffer"]
                    .as_object()
                    .is_some_and(|o| o.is_empty())
                && item.get("dynamicOffer").is_none()
                && (item.get("items").is_some() || item.get("dynamicRemaining").is_some());
            for (k, val) in item.as_object().ok_or("missing update fields")? {
                let allowed = match group {
                    "focused" => {
                        matches!(k.as_str(), "name" | "entries" | "generateTriggerBinding")
                    }
                    _ => {
                        matches!(
                            k.as_str(),
                            "name"
                                | "description"
                                | "shortDescription"
                                | "durationDescription"
                                | "priceVBucks"
                                | "iconTexture"
                        ) || (group == "bundles" && k == "items")
                            || (group == "entitlements"
                                && matches!(
                                    k.as_str(),
                                    "maxCount"
                                        | "autoConsume"
                                        | "itemType"
                                        | "triggers"
                                        | "flags"
                                        | "offerRestrictions"
                                ))
                            || matches!(k.as_str(), "restrictions" | "dynamicOffer")
                            || (group == "bundles" && k == "dynamicRemaining")
                    }
                };
                if !allowed {
                    return Err(format!("protected or unsupported field {k}").into());
                }
                if val.is_null()
                    && matches!(
                        k.as_str(),
                        "dynamicOffer"
                            | "restrictions"
                            | "offerRestrictions"
                            | "durationDescription"
                            | "dynamicRemaining"
                    )
                {
                    records[i]
                        .as_object_mut()
                        .ok_or("expected a record")?
                        .remove(k);
                } else {
                    records[i][k] = val.clone();
                }
            }
            if old_fill_marker
                && records[i]["dynamicRemaining"] != true
                && !list(&records[i]["items"]).any(|e| e["quantityBehavior"] == "fill-to-max")
            {
                records[i]
                    .as_object_mut()
                    .ok_or("expected a bundle")?
                    .remove("dynamicOffer");
            }
        } else {
            return Err("unknown operation".into());
        }
    }
    Ok(())
}

/// A repair is a single, human-reviewed update. Keep the normal patch path
/// strict so an agent or an untrusted import cannot use it for partial writes.
pub fn repair(mut v: Value, op: &Value) -> Result<Value> {
    let before = validate(&v);
    if before["draftValid"] == true {
        return Err("No blocking catalog errors to repair.".into());
    }
    if list(&before["issues"]).any(|e| e["field"] == "id") {
        return Err("Record IDs are ambiguous. Restore a backup or open a corrected copy.".into());
    }
    let all = op["op"] == "set" && op["group"] == "allOffers";
    let id = if all {
        None
    } else {
        Some(op["id"].as_str().ok_or("Choose a record to repair.")?)
    };
    let matches = |key: &str| {
        list(&before["issues"]).any(|e| {
            if e["id"].as_str() != id {
                return false;
            }
            let field = text(&e["field"]);
            field.split('.').next() == Some(key)
                || matches!(
                    (text(&e["rule"]), key),
                    (
                        "generated_description_length",
                        "durationDescription" | "flags"
                    ) | ("invalid_type_or_count", "itemType")
                        | ("durable_not_consumable", "itemType")
                        | ("invalid_fill_to_max", "dynamicRemaining" | "dynamicOffer")
                )
        })
    };
    if !(all && matches("allOffers")
        || !all
            && op["op"] == "update"
            && op["value"]
                .as_object()
                .is_some_and(|o| !o.is_empty() && o.keys().all(|k| matches(k))))
    {
        return Err("During repair, change only a field identified in Validation. Resolve other errors before editing unrelated settings.".into());
    }
    apply_ops(&mut v, &json!([op]))?;
    let after = validate(&v);
    // Compare the entire issue multiset (including the offending dependency
    // and quantity), so moving an error to another record is never progress.
    let mut fixed = list(&before["issues"]).cloned().collect::<Vec<_>>();
    for issue in list(&after["issues"]) {
        let Some(i) = fixed.iter().position(|old| old == issue) else {
            return Err(format!("That repair introduced another issue: {}", issue).into());
        };
        fixed.swap_remove(i);
    }
    if fixed.is_empty() {
        return Err(
            "That change did not clear a blocking issue. Review the field hint and retry.".into(),
        );
    }
    Ok(json!({"catalog":v,"validation":after,"resolved":fixed,"format":"utm.repair.1"}))
}
#[cfg(test)]
mod repair_tests {
    use super::*;
    #[test]
    fn old_fill_marker_is_not_runtime_pricing() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../tests/generated-cases.json")).unwrap();
        let mut v = fixtures["inputs"]["api"].clone();
        let index = v["bundles"]
            .as_array()
            .unwrap()
            .iter()
            .position(|r| r["id"] == "dynamic")
            .unwrap();
        assert_eq!(v["bundles"][index]["dynamicOffer"], json!({}));
        assert_eq!(validate(&v)["valid"], true);
        let mut items = v["bundles"][index]["items"].clone();
        items[0].as_object_mut().unwrap().remove("quantityBehavior");
        let patch_ops =
            json!([{"op":"update","group":"bundles","id":"dynamic","value":{"items":items}}]);
        let updated = patch(v.clone(), &patch_ops).unwrap();
        assert!(updated["catalog"]["bundles"][index]
            .get("dynamicOffer")
            .is_none());
        assert_eq!(v["bundles"][index]["dynamicOffer"], json!({}));
        for (price, rule) in [
            (json!({"priceBehavior":"runtime"}), "invalid_fill_to_max"),
            (json!({"priceBehavior":"invalid"}), "invalid_price_behavior"),
            (json!({"bad":true}), "invalid_price_behavior"),
            (json!(false), "invalid_price_behavior"),
        ] {
            v["bundles"][index]["dynamicOffer"] = price;
            assert!(list(&validate(&v)["issues"]).any(|i| i["rule"] == rule));
        }
        v["bundles"][index]["dynamicOffer"] = json!({});
        v["bundles"][index]["items"][0]["quantity"] = json!(2);
        assert!(list(&validate(&v)["issues"]).any(|i| i["rule"] == "invalid_fill_to_max"));
        v["bundles"][index]["items"][0]["quantity"] = json!(1);
        v["entitlements"][0]["dynamicOffer"] = json!({});
        assert!(list(&validate(&v)["issues"]).any(|i| i["rule"] == "invalid_price_behavior"));
    }
    #[test]
    fn repairs_are_monotonic_and_immutable() {
        let mut v: Value = serde_json::from_str(include_str!("../tests/catalog.json")).unwrap();
        v["entitlements"][0]["priceVBucks"] = json!(125);
        v["entitlements"][1]["name"] = json!("");
        let change = |id: &str, fields: Value| json!({"op":"update","group":"entitlements","id":id,"value":fields});
        let op = change("pass", json!({"priceVBucks":150}));
        assert!(patch(v.clone(), &json!([op])).is_err());
        for bad in [
            change("pass", json!({"priceVBucks":153})),
            change("pass", json!({"priceVBucks":150,"name":"changed"})),
            change("pass", json!({"priceVBucks":150,"verseKey":"other"})),
            change("box", json!({"name":"Prize wheel"})),
            json!({"group":"entitlements","op":"delete","id":"box"}),
        ] {
            assert!(repair(v.clone(), &bad).is_err(), "{bad}")
        }
        let first = repair(v.clone(), &op).unwrap();
        assert_eq!(first["validation"]["valid"], false);
        assert_eq!(list(&first["resolved"]).count(), 1);
        assert!(crate::verse::generate(&first["catalog"], false).is_err());
        let last = change("box", json!({"name":"Second"}));
        let journal = json!([{"format":"utm.repair.1","operation":op},{"format":"utm.repair.1","operation":last}]);
        let result = crate::sync::replay(v.clone(), &journal).unwrap();
        assert_eq!(result["validation"]["valid"], true);
        assert_eq!(
            result["catalog"]["entitlements"][0]["publicIdentity"],
            v["entitlements"][0]["publicIdentity"]
        );
        assert!(repair(result["catalog"].clone(), &op).is_err());
        v["entitlements"][1]["id"] = json!("pass");
        assert!(repair(v, &op).is_err());
    }
}

/// Read-only inspector lint. The renderer never receives or commits the proposed
/// catalog. Apply still validates, checks the revision and writes the undo record.
pub fn lint(mut v: Value, id: &str, fields: &Value) -> Result<Value> {
    let op = {
        let (r, p) = rows(&v)
            .into_iter()
            .find(|(r, _)| r["id"] == id)
            .ok_or("Unknown record")?;
        let group = if !std::ptr::eq(r, p) {
            "alternateOffers"
        } else if r.get("items").is_some() {
            "bundles"
        } else {
            "entitlements"
        };
        json!({"op":"update","group":group,"id":id,"parentId":p["id"],"value":fields})
    };
    apply_ops(&mut v, &json!([op]))?;
    Ok(validate(&v))
}
