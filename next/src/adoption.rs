//! Explicit 4.x existing-project migration. This module has no filesystem,
//! editor or session access. Both the owner-reviewed proposal and the recovery
//! journal are replayed through the same checks. No identity change via CRUD.
use crate::{
    catalog::Result,
    edit::{self, list, text},
    identity, json, mutation, parity, review, verse, Value,
};
use std::collections::{HashMap, HashSet};

const MODULES: [&str; 5] = [
    "infoModuleName",
    "entitlementsModuleName",
    "pricesModuleName",
    "offersModuleName",
    "deviceClassName",
];
pub const FORMAT: &str = "utm.identity.1";

fn locate(v: &Value, id: &str) -> Result<(String, String, String)> {
    let matches = |r: &Value| r["id"] == id;
    for (group, kind) in [("entitlements", "entitlement"), ("bundles", "bundle")] {
        for (i, r) in list(&v[group]).enumerate() {
            if matches(r) {
                return Ok((format!("/{group}/{i}"), kind.to_owned(), id.to_owned()));
            }
            if let Some(n) = list(&r["alternateOffers"]).position(matches) {
                return Ok((
                    format!("/{group}/{i}/alternateOffers/{n}"),
                    "alternate_offer".into(),
                    text(&r["id"]).into(),
                ));
            }
        }
    }
    if let Some(i) = list(&v["storefrontMembership"]["focused"]).position(matches) {
        return Ok((
            format!("/storefrontMembership/focused/{i}"),
            "storefront".into(),
            id.to_owned(),
        ));
    }
    Err(format!("No existing record for {id}.").into())
}

fn remap(v: &mut Value, parent: &str, from: &str, to: &str) {
    let rewrite = |refs: &mut Value| {
        if let Some(entries) = refs.as_array_mut() {
            for r in entries {
                if r["entitlementId"] == parent
                    && text(&r["offerVerseKey"]).eq_ignore_ascii_case(from)
                {
                    r["offerVerseKey"] = json!(to);
                }
            }
        }
    };
    for (collection, field) in [
        ("/bundles", "items"),
        ("/storefrontMembership/focused", "entries"),
    ] {
        if let Some(rows) = v.pointer_mut(collection).and_then(Value::as_array_mut) {
            for row in rows {
                if let Some(items) = row.get_mut(field) {
                    rewrite(items)
                }
            }
        }
    }
    if let Some(items) = v.pointer_mut("/storefrontMembership/allOffers") {
        rewrite(items)
    }
}
fn permit_only(v: &Value, fields: &[&str]) -> Result<()> {
    if !v
        .as_object()
        .is_some_and(|o| o.keys().all(|k| fields.contains(&k.as_str())))
    {
        return Err("Unexpected fields in migration policy or operation.".into());
    }
    Ok(())
}
fn requested(op: &Value) -> Result<Value> {
    const KEYS: [&str; 6] = [
        "kind",
        "targetId",
        "verseKey",
        "publicIdentity",
        "entitlementId",
        "type",
    ];
    let mut merged = op.clone();
    if let Some(data) = merged.as_object_mut().and_then(|o| o.remove("data")) {
        permit_only(&data, &KEYS[..5])?;
        for (k, v) in data.as_object().ok_or("Invalid adoption request")? {
            if merged.get(k).is_some_and(|current| current != v) {
                return Err("Conflicting adoption identity.".into());
            }
            merged[k] = v.clone()
        }
    }
    permit_only(&merged, &KEYS)?;
    Ok(merged)
}

fn adopt(v: &mut Value, op: &Value) -> Result<()> {
    let id = text(&op["targetId"]);
    let (path, kind, parent) = locate(v, id)?;
    if op["kind"] != kind || op.get("entitlementId").is_some_and(|x| x != &parent) {
        return Err("Wrong identity kind or parent.".into());
    }
    let key = text(&op["verseKey"]);
    if !edit::ident(key) || !identity::valid_overrides(&op["publicIdentity"], &kind) {
        return Err(format!("Incomplete public identity for {id}.").into());
    }
    let r = v.pointer(&path).ok_or("Missing adoption target")?;
    let old = text(&r["verseKey"]).to_owned();
    // An explicitly adopted identity is immutable. A pre-UTM, provisional
    // catalog key may change only to exactly match the confirmed source table.
    if let Some(issued) = r.get("publicIdentity") {
        if old != key
            || issued
                .as_object()
                .is_none_or(|o| o.iter().any(|(k, x)| op["publicIdentity"][k] != *x))
        {
            return Err(format!("Conflicting published identity for {id}.").into());
        }
    }
    if !key.eq_ignore_ascii_case(&old) {
        if list(&v["retiredVerseKeys"]).any(|k| text(k).eq_ignore_ascii_case(key))
            || edit::rows(v)
                .into_iter()
                .map(|(x, _)| x)
                .chain(list(&v["storefrontMembership"]["focused"]))
                .any(|x| text(&x["verseKey"]).eq_ignore_ascii_case(key))
        {
            return Err(format!("Existing or retired Verse key {key} cannot be reused.").into());
        }
        if v.get("retiredVerseKeys").is_none() {
            v["retiredVerseKeys"] = json!([]);
        }
        v["retiredVerseKeys"]
            .as_array_mut()
            .ok_or("Invalid retired keys")?
            .push(json!(old));
    }
    if old != key && matches!(kind.as_str(), "entitlement" | "alternate_offer") {
        remap(v, &parent, &old, key);
    }
    let r = v.pointer_mut(&path).ok_or("Missing adoption target")?;
    r["verseKey"] = json!(key);
    r["publicIdentity"] = op["publicIdentity"].clone();
    Ok(())
}

fn public_map(v: &Value, binding: bool, target: &str) -> Result<HashMap<String, Value>> {
    let contract = verse::integration_for(v, binding, target)?;
    let mut result = HashMap::new();
    for group in ["entitlements", "alternateOffers", "bundles", "storefronts"] {
        for r in list(&contract[group]) {
            result.insert(text(&r["stableId"]).to_owned(), r["publicIdentity"].clone());
        }
    }
    Ok(result)
}

fn terms(v: &Value, row: &Value) -> Result<()> {
    let id = text(&row["proposedId"]);
    let (path, kind, parent) = locate(v, id)?;
    let record = v.pointer(&path).ok_or("Missing transaction")?;
    if row["kind"] != kind {
        return Err(format!("Wrong proposed kind for {id}.").into());
    }
    let check = |key: &str, value: &Value| -> Result<()> {
        if &row[key]["proposed"] != value {
            return Err(format!("Confirmed {key} does not match the proposed record {id}.").into());
        }
        Ok(())
    };
    check("name", &record["name"])?;
    if kind == "storefront" {
        return Ok(());
    }
    for f in ["description", "shortDescription", "priceVBucks"] {
        check(f, &record[f])?
    }
    let parent_path = locate(v, &parent)?.0;
    let owner = v.pointer(&parent_path).ok_or("Unknown entitlement")?;
    if kind != "bundle" {
        for f in ["itemType", "autoConsume", "maxCount"] {
            check(f, &owner[f])?
        }
    }
    let restriction = record
        .get("offerRestrictions")
        .or_else(|| record.get("restrictions"))
        .unwrap_or(&Value::Null);
    check("restrictions", restriction)?;
    check("iconSource", &record["iconTexture"])?;
    Ok(())
}

/// Normalize explicitly supplied IDs for existing-project creates. The preview,
/// apply and replay paths never depend on a randomly generated identity.
fn ordinary(v: &Value, operations: &[Value], policy: &Value) -> Result<Value> {
    let mut ops = Vec::new();
    let mut ids = Vec::new();
    let mut removed = HashSet::new();
    for operation in operations {
        let command = text(&operation["type"]);
        if command == "adopt_existing_identity" {
            continue;
        }
        let mut op = operation.clone();
        if command.starts_with("create_") {
            let id = parity::target(operation);
            if id.is_empty()
                || id.len() > 256
                || id.chars().any(char::is_control)
                || operation["data"].get("id").is_some_and(|x| x != id)
                || locate(v, id).is_ok()
            {
                return Err("Supply a unique stable ID for every migrated creation.".into());
            }
            ids.push(id.to_owned());
            if let Some(o) = op.get_mut("data").and_then(Value::as_object_mut) {
                o.remove("id");
            }
        }
        if command.starts_with("delete_") {
            let id = parity::target(operation);
            let (path, _, _) = locate(v, id)?;
            let row = v.pointer(&path).ok_or("Unknown delete target")?;
            let authorized = |who: &str| list(&policy["authorizedDeletionIds"]).any(|k| k == who);
            if !authorized(id) || list(&row["alternateOffers"]).any(|r| !authorized(text(&r["id"])))
            {
                return Err(
                    "Every deleted record, including alternates, requires explicit approval."
                        .into(),
                );
            }
            removed.insert(id);
        }
        ops.push(op)
    }
    if ops.is_empty() {
        return Ok(v.clone());
    }
    let mut ids = ids.into_iter();
    let args = json!({"operations":ops,"migration":{"mode":"new-catalog","authorizedDeletionIds":policy["authorizedDeletionIds"]}});
    let patch = mutation::translate(v, "apply_catalog_patch", &args, || {
        ids.next().ok_or_else(|| "Missing migration ID".into())
    })?;
    let result = edit::patch(v.clone(), &patch)?;
    if !result["catalog"].is_object() {
        return Err(format!(
            "Invalid proposed operations: {}",
            result["validation"]["issues"]
        )
        .into());
    }
    if removed
        .iter()
        .any(|id| locate(&result["catalog"], id).is_ok())
    {
        return Err("Cannot reassign a deleted ID.".into());
    }
    Ok(result["catalog"].clone())
}

pub fn journal(args: &Value, file: &str) -> Result<Value> {
    Ok(
        json!({"format":FORMAT,"targetFile":verse::validate_filename(file)?,"migration":args["migration"],"operations":args["operations"]}),
    )
}

/// Only caller-owned, review-bound data enters this path. Inputs never include
/// authorization tokens, transport state or editor credentials.
pub fn preview(v: &Value, binding: bool, file: &str, args: &Value) -> Result<Value> {
    let policy = &args["migration"];
    let operations = args["operations"]
        .as_array()
        .ok_or("Expected migration operations")?;
    if !(1..=256).contains(&operations.len()) {
        return Err("Expected 1–256 migration operations.".into());
    }
    permit_only(
        policy,
        &[
            "mode",
            "parity",
            "moduleConfiguration",
            "authorizedDeletionIds",
            "preserveUnmatchedExisting",
        ],
    )?;
    if policy["mode"] != "existing-project"
        || policy
            .get("preserveUnmatchedExisting")
            .is_some_and(|x| x != true)
        || policy
            .get("authorizedDeletionIds")
            .is_some_and(|ids| !ids.is_array() || list(ids).any(|id| text(id).is_empty()))
    {
        return Err("Existing-project migration must preserve unmatched records.".into());
    }
    let entries = &policy["parity"];
    if !entries.is_array() || list(entries).count() > 4096 {
        return Err("A bounded migration parity table is required.".into());
    }
    let check = parity::check(&json!({"entries":entries,"operations":operations}));
    if check["valid"] != true || check["confirmed"] != true {
        return Err(format!(
            "Unconfirmed or inconsistent migration parity: {}",
            check["issues"]
        )
        .into());
    }
    let initial = public_map(v, binding, file)?;
    let mut proposed = ordinary(v, operations, policy)?;
    let mut changed_modules = false;
    if let Some(modules) = policy.get("moduleConfiguration") {
        permit_only(modules, &MODULES)?;
        for (key, value) in modules.as_object().ok_or("Missing module configuration")? {
            if !edit::ident(text(value)) {
                return Err("Invalid module identifier.".into());
            }
            if proposed["generatedModuleConfiguration"][key] != *value {
                proposed["generatedModuleConfiguration"][key] = value.clone();
                changed_modules = true;
            }
        }
    }
    // 4.x reports "current" after applying the declared module configuration.
    // Keep the original on-disk identity too, so the owner can review both.
    let configured = public_map(&proposed, binding, file)?;
    let mut adopted = HashSet::new();
    let mut targets = Vec::new();
    for source in operations
        .iter()
        .filter(|x| x["type"] == "adopt_existing_identity")
    {
        let op = requested(source)?;
        let id = text(&op["targetId"]).to_owned();
        if !adopted.insert(id.clone()) {
            return Err("Duplicate adoption target.".into());
        }
        adopt(&mut proposed, &op)?;
        targets.push(id);
    }
    let effective = public_map(&proposed, binding, file)?;
    let mut mapped = HashMap::new();
    let mut sources = HashSet::new();
    for row in list(entries) {
        let id = text(&row["proposedId"]);
        if !sources.insert(text(&row["legacySourceIdentity"]).trim().to_lowercase()) {
            return Err("Each source identity must have exactly one destination.".into());
        }
        terms(&proposed, row)?;
        let identity = effective.get(id).ok_or("No identity for proposed record")?;
        if adopted.contains(id) || row.get("publicIdentity").is_some() || changed_modules {
            if row["publicIdentity"]["legacy"] != *identity
                || row["publicIdentity"]["proposed"] != *identity
            {
                return Err(
                    format!("Public symbol, module, path or target mismatch for {id}.").into(),
                );
            }
        }
        mapped.insert(id, row);
    }
    for (id, value) in &effective {
        if let Some(start) = initial.get(id) {
            if value != start {
                if !adopted.contains(id) || !mapped.contains_key(id.as_str()) {
                    return Err(format!(
                        "The change would alter an unreviewed published identity for {id}."
                    )
                    .into());
                }
                let path = locate(v, id)?.0;
                if v.pointer(&path)
                    .is_some_and(|r| r.get("publicIdentity").is_some())
                {
                    return Err(format!(
                        "Existing explicit public identity for {id} must be preserved."
                    )
                    .into());
                }
            }
        }
    }
    let mut evidence = Vec::new();
    for id in targets {
        let row = mapped
            .get(id.as_str())
            .ok_or("A parity row is required for each adoption target.")?;
        let requested = &row["publicIdentity"]["proposed"];
        let actual = effective.get(&id).ok_or("No effective identity")?;
        let current = configured.get(&id).unwrap_or(&Value::Null);
        let before = initial.get(&id).unwrap_or(&Value::Null);
        evidence.push(json!({"targetId":id,"kind":row["kind"],"current":current,"requested":requested,"effective":actual,
            "beforeConfiguration":before,"sourceChanged":before!=actual,"identityChanged":requested!=actual,"currentCatalogIdentityChanged":current!=actual,
            "reason":"Confirmed source identity, generated paths and target configuration checked."}));
    }
    let validation = edit::validate(&proposed);
    let delta = review::catalog(v, binding, &proposed, binding)?;
    let generated = verse::generate_for(&proposed, binding, file)?;
    Ok(
        json!({"dryRun":true,"compiled":false,"projectWrites":false,"catalog":proposed,"validation":validation,
        "identityEvidence":evidence,"parity":check,"review":delta,"verse":generated["verse"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, sync};
    fn fixture() -> Result<(Value, Value)> {
        let a = catalog::parse(include_bytes!("../tests/adoption-before.fixture"))?;
        let b = crate::parse_fields(include_str!("../tests/adoption-req.json"))?;
        Ok((a, b))
    }
    #[test]
    fn exact_tagged_migration_and_replay() -> Result<()> {
        let (a, request) = fixture()?;
        let before = a.clone();
        let result = preview(&a, false, verse::DEFAULT_FILE, &request)?;
        assert_eq!(a, before);
        assert_eq!(
            result["verse"],
            include_str!("../tests/adoption-after.golden")
        );
        assert_eq!(list(&result["identityEvidence"]).count(), 10);
        assert_eq!(list(&result["catalog"]["retiredVerseKeys"]).count(), 6);
        let journal = journal(&request, verse::DEFAULT_FILE)?;
        let restored = sync::replay(before, &json!([journal]))?;
        assert_eq!(restored["catalog"], result["catalog"]);
        let again = preview(&result["catalog"], false, verse::DEFAULT_FILE, &request)?;
        assert_eq!(again["catalog"], result["catalog"]);
        assert_eq!(again["review"]["changes"], json!([]));
        Ok(())
    }
    #[test]
    fn reject_incomplete_scope_and_disputed_terms() -> Result<()> {
        let (v, req) = fixture()?;
        for (path, changed) in [
            ("/migration/parity/0/priceVBucks/proposed", json!(50)),
            ("/migration/parity/1/status", json!("inferred")),
            ("/migration/parity/1/kind", json!("storefront")),
            (
                "/migration/parity/1/iconSource/proposed",
                json!("Icons.Other"),
            ),
            (
                "/migration/moduleConfiguration/deviceClassName",
                json!("unauthorized"),
            ),
            ("/migration/mode", json!("new-catalog")),
            ("/migration/preserveUnmatchedExisting", json!(false)),
            ("/operations/0/targetId", json!("other")),
            ("/operations/0/publicIdentity/priceStem", json!("Price")),
            ("/operations/0/publicIdentity/apiStem", json!("UnsafeName")),
            ("/operations/0/verseKey", json!("seeker_pass")),
        ] {
            let mut broken = req.clone();
            *broken.pointer_mut(path).unwrap() = changed;
            assert!(
                preview(&v, false, verse::DEFAULT_FILE, &broken).is_err(),
                "{path}"
            );
        }
        let mut broken = req.clone();
        for side in ["legacy", "proposed"] {
            broken["migration"]["parity"][1]["name"][side] = json!("Unrelated");
        }
        assert!(preview(&v, false, verse::DEFAULT_FILE, &broken).is_err());
        let mut partial = req.clone();
        partial["operations"].as_array_mut().unwrap().pop();
        partial["migration"]["parity"].as_array_mut().unwrap().pop();
        assert!(preview(&v, false, verse::DEFAULT_FILE, &partial).is_err());
        assert!(preview(&v, false, "Different.verse", &req).is_err());
        Ok(())
    }
    #[test]
    fn reference_updates_are_scoped_to_owner_and_offer() -> Result<()> {
        let mut cat = json!({"entitlements":[{"id":"p","verseKey":"pass","alternateOffers":[{"id":"a","verseKey":"old"}]}],
       "bundles":[{"id":"kit","verseKey":"kit","items":[{"entitlementId":"p","offerVerseKey":"old"},{"entitlementId":"p"}]}],
       "storefrontMembership":{"allOffers":[{"entitlementId":"p","offerVerseKey":"OLD"}],"focused":[{"id":"gate","entries":[{"entitlementId":"p","offerVerseKey":"old"},{"entitlementId":"q","offerVerseKey":"old"}]}]}});
        let op = json!({"kind":"alternate_offer","targetId":"a","entitlementId":"p","verseKey":"gate_pass",
       "publicIdentity":{"apiStem":"GatePass","metadataStem":"GatePass","priceStem":"gate_pass","offerStem":"gate_pass"}});
        let mut wrong = op.clone();
        wrong["entitlementId"] = json!("q");
        assert!(adopt(&mut cat, &wrong).is_err());
        let mut retired = cat.clone();
        retired["retiredVerseKeys"] = json!(["gate_pass"]);
        assert!(adopt(&mut retired, &op).is_err());
        adopt(&mut cat, &op)?;
        assert_eq!(cat["retiredVerseKeys"], json!(["old"]));
        assert_eq!(cat["bundles"][0]["items"][0]["offerVerseKey"], "gate_pass");
        assert_eq!(cat["bundles"][0]["items"][1], json!({"entitlementId":"p"}));
        assert_eq!(
            cat["storefrontMembership"]["focused"][0]["entries"][1]["offerVerseKey"],
            "old"
        );
        assert_eq!(
            cat["storefrontMembership"]["allOffers"][0]["offerVerseKey"],
            "gate_pass"
        );
        Ok(())
    }
}
