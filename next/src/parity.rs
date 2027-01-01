//! Read-only commercial, identity and runtime migration checks from 4.6.1.
//! A passing table never authorizes an identity change or a disk write.
use crate::{
    edit::{list, text},
    json, Value,
};
use std::collections::HashSet;

pub(crate) fn target(op: &Value) -> &str {
    if text(&op["type"]).starts_with("create_") {
        return text(op.get("id").unwrap_or(&op["data"]["id"])).trim();
    }
    [
        "targetId",
        "alternateOfferId",
        "entitlementId",
        "bundleId",
        "storefrontId",
        "id",
    ]
    .iter()
    .filter_map(|key| op.get(*key))
    .chain([&op["data"]["targetId"], &op["data"]["id"]])
    .find(|v| !v.is_null())
    .map(text)
    .unwrap_or("")
    .trim()
}
fn event(source: &str, boundary: &str) -> bool {
    ["Await", "Subscribe"].iter().any(|p| {
        source.match_indices(p).any(|(i, _)| {
            let tail = &source[i + p.len()..];
            let name = tail.strip_prefix("<Stem>").unwrap_or(tail);
            if name != tail {
                return name.starts_with(boundary);
            }
            let token = name
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default();
            token.find(boundary).is_some_and(|pos| pos > 0)
        })
    })
}
fn runtime(r: &Value, issue: &mut impl FnMut(&str, &str)) {
    let pair = &r["runtimePropagation"];
    for side in ["legacy", "proposed"] {
        for (key,field,allowed) in [
          ("initialState","source","reconciliation authoritative-query none"),
          ("liveChange","source","persistent-granted-event persistent-granted-and-removed-events persistent-consumed-event authoritative-ad-hoc none"),
          ("externalState","description","mirrored event-driven authoritative-ad-hoc none")
        ]{
            let value=&pair[side][key];
            if text(&value[field]).trim().is_empty(){issue(&format!("runtimePropagation.{side}.{key}.{field}"),"Describe the evidence or explain why it is inapplicable.")}
            if !allowed.split_whitespace().any(|m|value["mode"]==m){issue(&format!("runtimePropagation.{side}.{key}.mode"),"Unknown propagation mode.")}
        }
    }
    let p = &pair["proposed"];
    let initial = text(&p["initialState"]["mode"]);
    let live = text(&p["liveChange"]["mode"]);
    let source = text(&p["liveChange"]["source"]);
    match (
        text(&r["itemType"]["proposed"]),
        text(&p["externalState"]["mode"]),
    ) {
        ("durable", "mirrored") => {
            if initial != "reconciliation"
                || !text(&p["initialState"]["source"])
                    .to_ascii_lowercase()
                    .contains("reconcil")
            {
                issue(
                    "runtimePropagation.proposed.initialState",
                    "Name the authoritative reconciliation path.",
                )
            }
            if !matches!(
                live,
                "persistent-granted-event" | "persistent-granted-and-removed-events"
            ) {
                issue(
                    "runtimePropagation.proposed.liveChange",
                    "A mirror needs a persistent grant listener.",
                )
            }
            if !event(source, "GrantedEvent")
                || live == "persistent-granted-and-removed-events" && !event(source, "RemovedEvent")
            {
                issue(
                    "runtimePropagation.proposed.liveChange.source",
                    "Identify the generated grant and applicable removal APIs.",
                )
            }
        }
        ("durable", "authoritative-ad-hoc") => {
            if initial != "authoritative-query" {
                issue(
                    "runtimePropagation.proposed.initialState.mode",
                    "Identify the authoritative query.",
                )
            }
            if !matches!(live, "none" | "authoritative-ad-hoc") {
                issue(
                    "runtimePropagation.proposed.liveChange.mode",
                    "Use an on-demand check for this model.",
                )
            }
        }
        ("durable", "none") if initial != "none" || live != "none" => issue(
            "runtimePropagation.proposed",
            "State is marked absent but propagation is enabled.",
        ),
        ("consumable", _)
            if r["immediateConsume"]["proposed"] == true
                && (live != "persistent-consumed-event" || !event(source, "ConsumedEvent")) =>
        {
            issue(
                "runtimePropagation.proposed.liveChange",
                "Apply immediate effects only on the generated consumption event.",
            )
        }
        _ => (),
    }
}

pub fn check(args: &Value) -> Value {
    let mut issues = vec![];
    let mut warnings = vec![];
    let mut ids = HashSet::new();
    let count = list(&args["entries"]).count();
    if count == 0 {
        issues.push(
            json!({"field":"entries","message":"Provide a row for every migrated transaction."}),
        );
    }
    let operations = &args["operations"];
    if args.get("operations").is_some() && !operations.is_array() {
        issues.push(json!({"field":"operations","message":"Expected an operation list."}));
    }
    let adopted: HashSet<_> = list(operations)
        .filter(|o| o["type"] == "adopt_existing_identity")
        .map(|o| target(o).to_lowercase())
        .collect();
    for r in list(&args["entries"]) {
        let source = text(&r["legacySourceIdentity"]).trim();
        let id = text(&r["proposedId"]).trim();
        let finding = |field: &str, message: &str| json!({"legacySourceIdentity":source,"proposedId":id,"field":field,"message":message});
        let mut issue = |field: &str, message: &str| issues.push(finding(field, message));
        if source.is_empty() {
            issue("legacySourceIdentity", "Identify the legacy declaration.")
        }
        if id.is_empty() || !ids.insert(id.to_lowercase()) {
            issue("proposedId", "Provide a unique stable ID.")
        }
        let kind = text(&r["kind"]);
        if !matches!(
            kind,
            "entitlement" | "alternate_offer" | "bundle" | "storefront"
        ) {
            issue("kind", "Unknown transaction kind.")
        }
        match text(&r["status"]) {
            "confirmed" => (),
            "inferred" => warnings.push(finding(
                "status",
                "Obtain owner confirmation before migration.",
            )),
            _ => issue("status", "Resolve missing or ambiguous evidence."),
        }
        for key in [
            "name",
            "description",
            "shortDescription",
            "itemType",
            "maxCount",
            "immediateConsume",
            "autoConsume",
            "priceVBucks",
            "restrictions",
            "iconSource",
            "gameplayConsequence",
            "consequenceBoundary",
            "repeatedPurchaseBehavior",
            "relationships",
            "runtimePropagation",
            "publicIdentity",
        ] {
            if key == "publicIdentity"
                && !adopted.contains(&id.to_lowercase())
                && r.get(key).is_none()
            {
                continue;
            }
            let pair = &r[key];
            if pair.get("legacy").is_none() || pair.get("proposed").is_none() {
                issue(key, "Supply both legacy and proposed values.");
                continue;
            }
            for side in ["legacy", "proposed"] {
                let v = &pair[side];
                let ok = match key {
                    "maxCount" | "priceVBucks" => v.is_number(),
                    "autoConsume" | "immediateConsume" => v.is_boolean(),
                    "itemType" => matches!(text(v), "durable" | "consumable"),
                    "consequenceBoundary" => matches!(
                        text(v),
                        "grant" | "successful-consumption" | "removal" | "reconciliation" | "other"
                    ),
                    "runtimePropagation" => v.is_object(),
                    "restrictions" => !v.is_string() || !text(v).trim().is_empty(),
                    "publicIdentity" => {
                        let mut keys = vec!["kind", "stableId", "verseKey", "apiStem"];
                        if kind != "storefront" {
                            keys.extend(["metadataStem", "priceStem", "offerStem"]);
                            if kind != "alternate_offer" {
                                keys.push("entitlementStem")
                            }
                        }
                        for k in keys {
                            if text(&v[k]).trim().is_empty() {
                                issue(
                                    &format!("publicIdentity.{side}.{k}"),
                                    "Missing published identity component.",
                                )
                            }
                        }
                        for k in ["paths", "modules"] {
                            if !v[k].as_object().is_some_and(|m| {
                                !m.is_empty() && m.values().all(|s| !text(s).trim().is_empty())
                            }) {
                                issue(
                                    &format!("publicIdentity.{side}.{k}"),
                                    "Provide nonblank paths and modules.",
                                )
                            }
                        }
                        v["kind"] == kind
                            && v["stableId"] == id
                            && !text(&v["paths"]["api"]).trim().is_empty()
                    }
                    _ => !text(v).trim().is_empty(),
                };
                if !ok {
                    issue(
                        &format!("{key}.{side}"),
                        "Check the type and content of this value.",
                    )
                }
            }
            if !matches!(
                key,
                "runtimePropagation"
                    | "iconSource"
                    | "gameplayConsequence"
                    | "repeatedPurchaseBehavior"
                    | "relationships"
            ) && pair["legacy"] != pair["proposed"]
            {
                issue(key, "The proposed value differs from the legacy value.")
            }
        }
        if r["autoConsume"]["proposed"] != r["immediateConsume"]["legacy"] {
            issue("autoConsume", "Match the source immediate-use behavior.")
        }
        if r["itemType"]["proposed"] == "durable" && r["maxCount"]["proposed"] != 1 {
            issue("maxCount", "Durable items require a maximum count of one.")
        }
        runtime(r, &mut issue)
    }
    for op in list(operations) {
        let kind = text(&op["type"]);
        if kind == "adopt_existing_identity"
            || kind.starts_with("create_")
            || kind.starts_with("update_")
        {
            let id = target(op);
            if id.is_empty() || !ids.contains(&id.to_lowercase()) {
                issues.push(json!({"field":"operations","proposedId":id,"message":"No matching migration row for this operation."}))
            }
        }
    }
    json!({"valid":issues.is_empty(),"confirmed":count>0 && list(&args["entries"]).all(|r|r["status"]=="confirmed"),"entries":count,"issues":issues,"warnings":warnings})
}
