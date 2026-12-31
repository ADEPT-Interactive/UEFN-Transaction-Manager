//! Offline schema adapter. Imports are values only. A config path is never a filesystem grant.
use crate::{
    catalog::{self, Result},
    edit::{self, list, text},
    json, Value,
};
use std::collections::{HashMap, HashSet};

pub const MODULES: [&str; 6] = [
    "assetFolderName",
    "deviceClassName",
    "infoModuleName",
    "entitlementsModuleName",
    "offersModuleName",
    "pricesModuleName",
];
pub fn defaults() -> Value {
    json!({"assetFolderName":"EntitlementIcons","deviceClassName":"managed_transactions_device","infoModuleName":"ManagedEntitlementInfo","entitlementsModuleName":"ManagedEntitlements","offersModuleName":"ManagedOffers","pricesModuleName":"ManagedTransactionPrices"})
}
pub fn config(fields: &Value) -> Result<Value> {
    let mut names = HashSet::new();
    if fields.as_object().is_none_or(|v| v.len() != MODULES.len()) {
        return Err("Choose the six generator names.".into());
    }
    for key in MODULES {
        let name = text(&fields[key]);
        if !edit::ident(name) || !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("{key} must be a unique Verse identifier.").into());
        }
    }
    Ok(fields.clone())
}
fn fallback_key(seed: &str) -> String {
    let mut id = seed
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase();
    if id.is_empty() {
        id = "item".into();
    }
    if !edit::ident(&id) {
        id = format!("item_{id}")
    }
    id
}
fn add_defaults(row: &mut Value, defaults: Value) -> Result<()> {
    let object = row
        .as_object_mut()
        .ok_or("Each catalog entry must be an object")?;
    for (k, v) in defaults.as_object().ok_or("Invalid schema defaults")? {
        if !object.contains_key(k) {
            object.insert(k.clone(), v.clone());
        }
    }
    Ok(())
}
fn array<'a>(v: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>> {
    if !v.is_object() {
        return Err("Expected a record".into());
    }
    if v.get(key).is_none() {
        v[key] = json!([]);
    }
    v[key]
        .as_array_mut()
        .ok_or_else(|| format!("Expected a {key} array").into())
}
fn normalize(row: &mut Value, kind: &str, i: usize, parent: &str) -> Result<()> {
    if !row.is_object() {
        return Err("Invalid preset entry".into());
    }
    let mut key = text(&row["verseKey"]).to_owned();
    if key.is_empty() {
        let name = text(&row["name"]);
        key = if kind == "offer" {
            fallback_key(&format!("{parent}_alternate_{}", i + 1))
        } else if name.is_empty() {
            format!("{kind}_{}", i + 1)
        } else {
            fallback_key(name)
        };
        row["verseKey"] = json!(key);
    }
    let stem = if kind == "offer" { parent } else { &key };
    add_defaults(row, json!({"id":format!("{kind}-{stem}-{i}"),"name":key}))?;
    if kind == "store" {
        add_defaults(row, json!({"entries":[],"generateTriggerBinding":true}))?;
        return Ok(());
    }
    // Do not embed transient local images or file metadata in generated Verse.
    let o = row.as_object_mut().ok_or("Expected an offer")?;
    o.remove("iconImageData");
    o.remove("iconFileName");
    add_defaults(
        row,
        json!({"priceVBucks":100,"iconTexture":format!("EntitlementIcons.{key}"),"description":"","shortDescription":""}),
    )?;
    if kind == "ent" {
        add_defaults(
            row,
            json!({"itemType":"durable","maxCount":1,"autoConsume":false,"flags":{},"triggers":{}}),
        )?;
        add_defaults(
            &mut row["flags"],
            json!({"paidRandomItem":false,"paidRandomItemOdds":"","paidArea":false,"consequentialToGameplay":true}),
        )?;
        add_defaults(
            &mut row["triggers"],
            json!({"generateTriggerBinding":true,"generateButtonBinding":false,"generateSuccessTriggerBinding":true}),
        )?;
        if row.get("alternateOffers").is_some() {
            for (j, child) in array(row, "alternateOffers")?.iter_mut().enumerate() {
                normalize(child, "offer", j, &key)?;
            }
        }
    }
    if kind == "bundle" {
        let remaining = row["dynamicRemaining"] == true;
        row.as_object_mut().unwrap().remove("dynamicRemaining");
        for item in array(row, "items")? {
            add_defaults(item, json!({"quantity":1}))?;
            if remaining && item.get("quantityBehavior").is_none() {
                item["quantityBehavior"] = json!("fill-to-max");
            }
        }
        // Same serialized marker as the 4.6.1 project schema adapter. It is
        // distinct from runtime pricing and must survive desktop/CLI round trips.
        if remaining && row.get("dynamicOffer").is_none() {
            row["dynamicOffer"] = json!({});
        }
    }
    Ok(())
}

pub fn dynamic_bundle(row: &Value) -> bool {
    row["dynamicOffer"]["priceBehavior"] == "runtime"
        || row["dynamicRemaining"] == true
        || list(&row["items"]).any(|x| x.get("quantityBehavior").is_some())
}
fn resolve(entries: &mut [Value], data: &Value) -> Result<()> {
    for entry in entries {
        if !entry.is_object() {
            return Err("Invalid storefront or bundle entry".into());
        }
        let (field, collection) = if entry.get("bundleId").is_some() {
            ("bundleId", "bundles")
        } else {
            ("entitlementId", "entitlements")
        };
        let id = text(&entry[field]);
        let matches = |r: &&Value| {
            ["id", "verseKey"]
                .iter()
                .any(|k| text(&r[*k]).eq_ignore_ascii_case(id))
        };
        let mut candidates = list(&data[collection]).filter(matches);
        if let Some(row) = candidates.next() {
            if candidates.next().is_some() {
                return Err(
                    "Ambiguous legacy item reference. Repair the source preset first.".into(),
                );
            }
            entry[field] = row["id"].clone();
            if field == "entitlementId" && entry["offerVerseKey"].is_string() {
                let key = text(&entry["offerVerseKey"]);
                if key.eq_ignore_ascii_case(text(&row["verseKey"])) {
                    entry.as_object_mut().unwrap().remove("offerVerseKey");
                } else {
                    let mut choices = list(&row["alternateOffers"]).filter(|r| {
                        ["id", "verseKey"]
                            .iter()
                            .any(|k| text(&r[*k]).eq_ignore_ascii_case(key))
                    });
                    if let Some(alt) = choices.next() {
                        if choices.next().is_some() {
                            return Err("Ambiguous alternate offer.".into());
                        }
                        entry["offerVerseKey"] = alt["verseKey"].clone();
                    }
                }
            }
        }
    }
    Ok(())
}
/// Values carried by a portable JSON export. No project path, automatic
/// editor connection, or dismissed warning is transferred to a new machine.
pub fn options(doc: &Value) -> Value {
    let cfg = &doc["config"];
    if !cfg.is_object() {
        return Value::Null;
    }
    let mut clean = json!({});
    for key in ["autoBackup", "enableVerseWorkflowServer"] {
        if let Some(v) = cfg[key].as_bool() {
            clean[key] = json!(v)
        }
    }
    if let Some(name) = cfg["targetVerseFileName"]
        .as_str()
        .and_then(|n| crate::verse::validate_filename(n).ok())
    {
        clean["targetVerseFileName"] = json!(name);
    }
    json!({"config":clean})
}

pub struct Input {
    pub data: Value,
    pub preferences: Value,
    pub portable: Value,
    pub target: String,
    pub binding: bool,
}

/// Shared by Studio, CLI and stdio. FileService.exportPresetJson stores names
/// under config, while a managed Verse manifest uses generatedModuleConfiguration.
/// Preserve the raw exporter for archives and normalize only authoring inputs.
pub fn input(bytes: &[u8]) -> Result<Input> {
    read_input(bytes, false)
}
/// Standalone older JSON can lack generator settings. Apply the same defaults
/// to a detached working document in Studio and both generator entry points.
/// Never infer a module name for managed Verse or an archived project.
pub fn authoring(bytes: &[u8]) -> Result<Input> {
    read_input(bytes, true)
}
fn read_input(bytes: &[u8], standalone: bool) -> Result<Input> {
    let catalog::Decoded {
        mut data,
        preferences,
        original,
    } = catalog::decode(bytes, true)?;
    let raw = original.as_deref().unwrap_or(bytes);
    let is_json = std::str::from_utf8(raw)?
        .trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with('{');
    let (mut target, mut binding) = crate::verse::source_options(raw)?;
    let portable = if is_json { options(&data) } else { Value::Null };
    if is_json && data.get("config").is_some() {
        if !data["config"].is_object() {
            return Err("Expected preset settings.".into());
        }
        if data["config"].get("targetVerseFileName").is_some()
            && !portable["config"]["targetVerseFileName"].is_string()
        {
            return Err("Preset contains an invalid Verse filename. Import into a project to retain its own target.".into());
        }
        target = portable["config"]["targetVerseFileName"]
            .as_str()
            .unwrap_or(target);
        (data, binding) = normalize_document(data, &defaults())?;
    } else if standalone
        && is_json
        && original.is_none()
        && (data["schemaVersion"] != 4
            || data.get("generatedModuleConfiguration").is_none()
            || data.get("storefrontMembership").is_none())
    {
        (data, binding) = normalize_document(data, &defaults())?;
    }
    if let (true, Some(cfg)) = (is_json, preferences.get("config")) {
        if let Some(name) = cfg["targetVerseFileName"].as_str() {
            target = crate::verse::validate_filename(name)?;
        }
        binding = cfg["generateStorefrontBinding"]
            .as_bool()
            .unwrap_or(binding);
    }
    let target = target.to_owned();
    Ok(Input {
        data,
        preferences,
        portable,
        target,
        binding,
    })
}

/// Converts in memory only, keeping published keys, IDs, public stems, array order and modules.
pub fn decode(bytes: &[u8], fallback: &Value) -> Result<(Value, bool)> {
    normalize_document(catalog::parse(bytes)?, fallback)
}

fn normalize_document(mut input: Value, fallback: &Value) -> Result<(Value, bool)> {
    if input.get("format").is_some() {
        return Err("Choose a regular catalog preset.".into());
    }
    let binding = input["config"]["generateStorefrontBinding"]
        .as_bool()
        .unwrap_or(false);
    let mut cfg = if input.get("generatedModuleConfiguration").is_some() {
        config(&input["generatedModuleConfiguration"])?
    } else {
        config(fallback)?
    };
    for k in MODULES {
        if let Some(v) = input["config"].get(k) {
            if input.get("generatedModuleConfiguration").is_some() && *v != cfg[k] {
                return Err(format!("Preset contains two different values for {k}.").into());
            }
            cfg[k] = v.clone();
        }
    }
    let mut out = json!({"schemaVersion":4,"generatedModuleConfiguration":config(&cfg)?});
    for (group, kind) in [("entitlements", "ent"), ("bundles", "bundle")] {
        for (i, row) in array(&mut input, group)?.iter_mut().enumerate() {
            normalize(row, kind, i, "")?;
        }
        out[group] = input[group].take();
    }
    if input.get("retiredVerseKeys").is_some() {
        out["retiredVerseKeys"] = input["retiredVerseKeys"].take();
    }
    let mut member = if input.get("storefrontMembership").is_some() {
        input["storefrontMembership"].take()
    } else {
        let mut entries = vec![];
        for (r, parent) in edit::rows(&out) {
            if r.get("items").is_some() {
                if !dynamic_bundle(r) {
                    entries.push(json!({"bundleId":r["id"]}));
                }
            } else if std::ptr::eq(r, parent) {
                entries.push(json!({"entitlementId":r["id"]}));
            } else {
                entries.push(json!({"entitlementId":parent["id"],"offerVerseKey":r["verseKey"]}));
            }
        }
        let groups = if input["offerDisplayGroups"].is_array() {
            input["offerDisplayGroups"].take()
        } else {
            json!([])
        };
        json!({"allOffers":entries,"focused":groups})
    };
    resolve(array(&mut member, "allOffers")?, &out)?;
    for (i, row) in array(&mut member, "focused")?.iter_mut().enumerate() {
        normalize(row, "store", i, "")?;
        resolve(array(row, "entries")?, &out)?;
    }
    let lookup = out.clone();
    for row in array(&mut out, "bundles")? {
        resolve(array(row, "items")?, &lookup)?;
    }
    out["storefrontMembership"] = member;
    Ok((out, binding))
}
/// Only permit a project-bound replacement that preserves every existing identity or retires it.
/// Equality of human-readable names is never evidence that two identities are interchangeable.
pub fn replacement(before: &Value, mut after: Value) -> Result<Value> {
    let identities = |data: &Value| {
        let mut result: HashMap<String, Value> = HashMap::new();
        let mut add = |r: &Value, kind: &str, parent: &Value| {
            let id = text(&r["id"]).to_string();
            result.insert(
                id,
                json!([kind, r["verseKey"], r["publicIdentity"], parent]),
            );
        };
        for (r, p) in edit::rows(data) {
            if !std::ptr::eq(r, p) {
                add(r, "alternate", &p["id"]);
            } else if r.get("items").is_some() {
                add(r, "bundle", &Value::Null);
            } else {
                add(r, "primary", &Value::Null);
            }
        }
        for row in list(&data["storefrontMembership"]["focused"]) {
            add(row, "store", &Value::Null);
        }
        result
    };
    let old = identities(before);
    if !old.is_empty() || list(&before["retiredVerseKeys"]).next().is_some() {
        if before["generatedModuleConfiguration"] != after["generatedModuleConfiguration"] {
            return Err(
                "Preset changes an established module name. Open it as a separate catalog.".into(),
            );
        }
    }
    let current = identities(&after);
    let mut retired: Vec<Value> = list(&before["retiredVerseKeys"]).cloned().collect();
    for (id, identity) in old {
        match current.get(&id) {
            Some(item) if *item != identity => {
                return Err(format!("Preset changes public identity for {id}.").into())
            }
            None => retired.push(identity[1].clone()),
            _ => (),
        }
    }
    if !retired.is_empty() || after.get("retiredVerseKeys").is_some() {
        let keys = array(&mut after, "retiredVerseKeys")?;
        for key in retired {
            if !keys
                .iter()
                .any(|k| text(k).eq_ignore_ascii_case(text(&key)))
            {
                keys.push(key);
            }
        }
    }
    let report = edit::validate(&after);
    if report["valid"] != true {
        return Err(format!("Preset issues: {}", report["issues"]).into());
    }
    crate::verse::generate(&after, false)?;
    Ok(after)
}
