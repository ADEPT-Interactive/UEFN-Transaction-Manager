//! Check generated paths before formatting any Verse. Names are immutable in
//! ordinary edits, so diagnostics identify both owners rather than suggesting a rename.
use super::{HashMap, Problems};
use crate::{
    edit::{ident, list, rows, text},
    identity, json,
    verse::stem,
    Value,
};

pub(super) fn check(v: &Value, issues: &mut Problems) {
    let mut owners: HashMap<String, String> = HashMap::new();
    let mut register = |domain: &str, symbol: String, id: &str, field: &str| {
        if !ident(&symbol) {
            return;
        }
        let key = format!("{}:{}", domain, symbol.to_ascii_lowercase());
        let conflict = if domain == "global" && !identity::safe(&symbol) {
            Some("generator".to_owned())
        } else {
            owners.insert(key, id.into())
        };
        if let Some(other) = conflict {
            let rule = if domain == "global" {
                "generated_symbol_unique"
            } else {
                "public_identity_unique"
            };
            issues.push(json!({"id":id,"field":field,"rule":rule,"symbol":symbol,"previousOwner":other,"namespace":domain}));
        }
    };
    if let Some(cfg) = v.get("generatedModuleConfiguration") {
        for key in [
            "assetFolderName",
            "deviceClassName",
            "infoModuleName",
            "entitlementsModuleName",
            "pricesModuleName",
            "offersModuleName",
        ] {
            register("global", text(&cfg[key]).into(), "config", key);
        }
        register(
            "global",
            format!("{}_event_subscription", text(&cfg["deviceClassName"])),
            "config",
            "deviceClassName",
        );
    }
    for (r, parent) in rows(v) {
        let id = text(&r["id"]);
        let api = stem(r, "apiStem");
        let primary = std::ptr::eq(r, parent) && parent.get("items").is_none();
        register("global", api.clone(), id, "verseKey");
        for (namespace, field) in [
            ("metadata", "metadataStem"),
            ("price", "priceStem"),
            ("offer", "offerStem"),
        ] {
            register(namespace, stem(r, field), id, "publicIdentity");
        }
        register("global", format!("Open{api}Purchase"), id, "verseKey");
        if !primary {
            continue;
        }
        register(
            "entitlement",
            stem(r, "entitlementStem"),
            id,
            "publicIdentity",
        );
        let consumable = r["itemType"] == "consumable";
        for event in ["Granted", "Removed", "Reconciled", "Consumed"] {
            if event == "Consumed" && !consumable {
                continue;
            }
            for name in [
                format!("{api}_{event}Signal"),
                format!("Await{api}{event}Event"),
                format!("Subscribe{api}{event}Event"),
            ] {
                register("global", name, id, "verseKey");
            }
        }
        for name in [
            format!("Get{api}Count"),
            format!("Has{api}"),
            format!("Process{api}Grant"),
            format!("Process{api}Removal"),
            format!("Grant{api}"),
        ] {
            register("global", name, id, "verseKey");
        }
        if consumable {
            register("global", format!("Consume{api}"), id, "verseKey")
        }
        for (flag, role) in [
            ("generateTriggerBinding", "PurchaseTriggers"),
            ("generateButtonBinding", "PurchaseButtons"),
            ("generateSuccessTriggerBinding", "SuccessTriggers"),
            (
                "generateOwnershipConfirmedTriggerBinding",
                "OwnershipConfirmedTriggers",
            ),
        ] {
            if r["triggers"][flag] == true
                && (!consumable || flag != "generateOwnershipConfirmedTriggerBinding")
            {
                register("global", format!("{api}_{role}"), id, "triggers");
            }
        }
    }
    for g in list(&v["storefrontMembership"]["focused"]).chain(list(&v["offerDisplayGroups"])) {
        let id = text(&g["id"]);
        let api = stem(g, "apiStem");
        for symbol in [
            format!("{api}Title"),
            format!("Show{api}Offers"),
            format!("Open{api}"),
            api.clone(),
        ] {
            register("global", symbol, id, "verseKey");
        }
        if g["generateTriggerBinding"] == true {
            register(
                "global",
                format!("{api}_OpenTriggers"),
                id,
                "generateTriggerBinding",
            )
        }
    }
}
