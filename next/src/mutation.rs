//! Lower an MCP request into atomic local operations without project or transport access.
use crate::{catalog::Result, edit, json, Value};
pub fn translate(
    data: &Value,
    name: &str,
    args: &Value,
    mut allocate: impl FnMut() -> Result<String>,
) -> Result<Value> {
    let mut reserved: std::collections::HashSet<String> = edit::rows(data)
        .into_iter()
        .map(|(r, _)| &r["verseKey"])
        .chain(edit::list(&data["storefrontMembership"]["focused"]).map(|r| &r["verseKey"]))
        .chain(edit::list(&data["retiredVerseKeys"]))
        .map(|k| edit::text(k).to_ascii_lowercase())
        .collect();
    let patch = name == "apply_catalog_patch";
    if let Some(policy) = args.get("migration") {
        if !patch
            || !policy.as_object().is_some_and(|o| {
                o.keys().all(|k| {
                    matches!(
                        k.as_str(),
                        "mode" | "preserveUnmatchedExisting" | "authorizedDeletionIds"
                    )
                })
            })
            || policy.get("mode").is_some_and(|m| m != "new-catalog")
            || policy
                .get("preserveUnmatchedExisting")
                .is_some_and(|v| v != true)
        {
            return Err("MIGRATION_PARITY_REQUIRES_LEGACY_CLIENT".into());
        }
    }
    let batch = if patch {
        args["operations"]
            .as_array()
            .ok_or("EXPECTED_OPERATIONS")?
            .as_slice()
    } else {
        std::slice::from_ref(args)
    };
    if !(1..=256).contains(&batch.len()) {
        return Err("INVALID_BATCH_SIZE".into());
    }
    let mut out = vec![];
    for op in batch {
        let command = if patch { edit::text(&op["type"]) } else { name };
        let mut value = op["data"].clone();
        if command == "set_storefront_membership" {
            let entries = op.get("entries").unwrap_or(&value["entries"]);
            let id = op
                .get("storefrontId")
                .or_else(|| op.get("targetId"))
                .map(edit::text)
                .unwrap_or("all");
            if !entries.is_array() {
                return Err("EXPECTED_ENTRIES".into());
            }
            out.push(if id == "all" {
                json!({"op":"set","group":"allOffers","value":entries})
            } else {
                json!({"op":"update","group":"focused","id":id,"value":{"entries":entries}})
            });
            continue;
        }
        let (action, kind) = command.split_once('_').ok_or("UNSUPPORTED_TOOL")?;
        let (group, key) = match kind {
            "entitlement" => ("entitlements", "entitlementId"),
            "alternate_offer" => ("alternateOffers", "alternateOfferId"),
            "bundle" => ("bundles", "bundleId"),
            "storefront" => ("focused", "storefrontId"),
            _ => return Err("UNSUPPORTED_TOOL".into()),
        };
        if op.get("publicIdentity").is_some() || op.get("verseKey").is_some() {
            return Err("PROTECTED_IDENTITY".into());
        }
        let id = op.get(key).unwrap_or(&op["targetId"]);
        if action == "delete" {
            if patch && !edit::list(&args["migration"]["authorizedDeletionIds"]).any(|v| v == id) {
                return Err("DELETION_NOT_AUTHORIZED".into());
            }
        } else if action == "update" || action == "create" {
            if !value.is_object() {
                return Err("EXPECTED_DATA".into());
            }
            if action == "create" {
                let object = value.as_object().unwrap();
                if object.keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "name"
                            | "shortDescription"
                            | "description"
                            | "durationDescription"
                            | "priceVBucks"
                            | "flags"
                            | "triggers"
                            | "itemType"
                            | "maxCount"
                            | "autoConsume"
                            | "iconTexture"
                            | "dynamicOffer"
                            | "dynamicRemaining"
                            | "offerRestrictions"
                            | "restrictions"
                            | "items"
                            | "entries"
                            | "generateTriggerBinding"
                    )
                }) {
                    return Err("UNSUPPORTED_CREATE_FIELD".into());
                }
                let mut base = edit::text(&value["name"])
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("_")
                    .to_ascii_lowercase();
                if base.is_empty() {
                    base = "item".into()
                } else if !edit::ident(&base) {
                    base = format!("item_{base}")
                }
                let mut candidate = base.clone();
                let mut suffix = 2;
                if kind == "alternate_offer" {
                    let parent = edit::list(&data["entitlements"])
                        .find(|e| e["id"] == op["entitlementId"])
                        .ok_or("UNKNOWN_PARENT")?;
                    if !edit::ident(edit::text(&parent["verseKey"])) {
                        return Err("INVALID_PARENT_IDENTITY".into());
                    }
                    base = format!("{}_alternate", edit::text(&parent["verseKey"]));
                    candidate = format!("{base}_1");
                }
                while !crate::identity::key_allowed(&candidate)
                    || !reserved.insert(candidate.to_ascii_lowercase())
                {
                    candidate = format!("{base}_{suffix}");
                    suffix += 1;
                }
                value["id"] = json!(allocate()?);
                value["verseKey"] = json!(candidate);
                if kind == "entitlement" {
                    let obj = value.as_object_mut().unwrap();
                    obj.entry("itemType").or_insert(json!("durable"));
                    obj.entry("maxCount").or_insert(json!(1));
                    obj.entry("autoConsume").or_insert(json!(false));
                    obj.entry("flags").or_insert(json!({"paidRandomItem":false,"paidRandomItemOdds":"","paidArea":false,"consequentialToGameplay":false}));
                    obj.entry("triggers").or_insert(json!({"generateTriggerBinding":false,"generateButtonBinding":false,"generateSuccessTriggerBinding":false}));
                    obj.insert("alternateOffers".into(), json!([]));
                }
            }
        } else {
            return Err("INVALID_OPERATION".into());
        }
        out.push(
            json!({"op":action,"id":id,"group":group,"parentId":op["entitlementId"],"value":value}),
        );
    }
    Ok(Value::Array(out))
}
