//! Build the integration surface from the same validated device as the preview.
use super::*;
use std::collections::HashMap;

fn identity(r: &Value, parent: &Value, kind: &str, modules: &Value) -> Value {
    let api = stem(r, "apiStem");
    let device = text(&modules["device"]);
    let mut out = json!({"kind":kind,"stableId":r["id"],"verseKey":r["verseKey"],"apiStem":api,"modules":modules,"paths":{"api":format!("{device}.{api}")}});
    if kind == "storefront" {
        for (key, name) in [
            ("open", format!("Open{api}")),
            ("show", format!("Show{api}Offers")),
            ("title", format!("{api}Title")),
        ] {
            out["paths"][key] = json!(format!("{device}.{name}"));
        }
    } else {
        for (key, module, suffix) in [
            ("metadata", "info", ""),
            ("price", "prices", "_price"),
            ("offer", "offers", "_offer"),
            ("entitlement", "entitlements", "_entitlement"),
        ] {
            if key == "entitlement" && kind == "bundle" {
                continue;
            }
            let field = format!("{key}Stem");
            let symbol = stem(if key == "entitlement" { parent } else { r }, &field);
            out["paths"][key] = json!(format!("{}.{symbol}{suffix}", text(&modules[module])));
            out[field] = json!(symbol);
        }
    }
    out
}

pub fn integration(v: &Value, store: bool) -> Result<Value> {
    integration_for(v, store, "managed_transactions.verse")
}
pub fn integration_for(v: &Value, store: bool, target: &str) -> Result<Value> {
    let generated = generate_for(v, store, target)?;
    let code = text(&generated["verse"]);
    let cfg = &v["generatedModuleConfiguration"];
    let device = text(&cfg["deviceClassName"]);
    let offers = text(&cfg["offersModuleName"]);
    let modules = json!({"info":cfg["infoModuleName"],"entitlements":cfg["entitlementsModuleName"],"prices":cfg["pricesModuleName"],"offers":offers});
    let mut names = modules.clone();
    names["device"] = json!(device);
    names["targetFile"] = json!(target);
    let mut methods = HashMap::new();
    let mut fields = HashSet::new();
    let mut options: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut current = None;
    for line in code.lines() {
        if let Some(line) = line.strip_prefix("    ").filter(|s| !s.starts_with(' ')) {
            current = line.strip_suffix("RuntimeOptions<public> := struct:");
            if let Some((name, rest)) = line.split_once("<public>(") {
                methods.insert(
                    name,
                    format!("({}", rest.split(" =").next().unwrap_or_default()),
                );
            }
            if let Some((name, _)) = line.split_once(" : []") {
                fields.insert(name);
            }
        } else if let Some(api) = current {
            if let Some((key, ty)) = line.trim().split_once(':') {
                if matches!(ty, "float" | "int") {
                    options.entry(api).or_default().push(key);
                }
            }
        }
    }
    let imports: Vec<_> = code
        .lines()
        .filter_map(|s| s.strip_prefix("using { ")?.strip_suffix(" }"))
        .collect();
    let mut out = json!({"generatorVersion":env!("CARGO_PKG_VERSION"),"managedVerseFile":names["targetFile"],"generatedDeviceClass":device,"modules":modules,"requiredImports":imports,"editableFields":{"debugLogging":"EnableDebugLogging","entitlementBindings":[],"storefrontBindings":[]},"entitlements":[],"alternateOffers":[],"bundles":[],"storefronts":[],"examples":[],"callbackExamples":[],"runtimeConstraints":["Register callbacks during OnBegin. They receive future events only. Cancel the subscription during OnEnd.","Use reconciliation for initial ownership and persistent granted and removed events for live changes.","Grant and Consume report operation status. Apply immediate-use effects only after the authoritative Consumed event.","Keep gameplay calculations in project Verse. Runtime price and quantity require validated options."]});
    let bindings = |api: &str, roles: &[&str]| {
        let mut obj = json!({});
        for role in roles {
            let name = format!("{api}_{role}");
            if fields.contains(name.as_str()) {
                obj[format!("{}{}", role[..1].to_ascii_lowercase(), &role[1..])] = json!(name);
            }
        }
        obj
    };
    let push =
        |arr: &mut Value, item: Value| arr.as_array_mut().expect("contract array").push(item);
    if store {
        push(
            &mut out["editableFields"]["storefrontBindings"],
            json!({"stableId":"all-offers","openButtons":"AllOffersStore_OpenButtons"}),
        );
    }
    for (r, p) in rows(v) {
        let api = stem(r, "apiStem");
        let helper = format!("Open{api}Purchase");
        let signature = methods
            .get(helper.as_str())
            .ok_or("missing generated purchase helper")?;
        let (group, kind) = if r.get("items").is_some() {
            ("bundles", "bundle")
        } else if std::ptr::eq(r, p) {
            ("entitlements", "entitlement")
        } else {
            ("alternateOffers", "alternate_offer")
        };
        let mut item = json!({"stableId":r["id"],"verseKey":r["verseKey"],"publicIdentity":identity(r,p,kind,&names),"objectType":kind});
        let mut args = "Player".to_owned();
        if let Some(keys) = options.get(api.as_str()) {
            let ty = format!("{offers}.{api}RuntimeOptions");
            item["runtimeOptionsType"] = json!(ty);
            item["runtimeOptionsFields"] = json!(keys);
            item["dynamicOfferFactory"] = json!(format!("{offers}.Make{api}DynamicOffer"));
            item["dynamicOfferFactorySignature"] =
                json!(format!("(Options:{ty})<transacts>:?offer"));
            args += &format!(
                ", {ty}{{{}}}",
                keys.iter()
                    .map(|k| format!("{k} := Calculate{k}(Player)"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        push(
            &mut out["examples"],
            json!(format!("Transactions.{helper}({args})")),
        );
        if kind == "entitlement" {
            let consume = r["itemType"] == "consumable";
            item["objectType"] = r["itemType"].clone();
            item["primaryPurchaseHelper"] = json!({"name":helper,"signature":signature});
            for (field, value) in [
                ("ownershipHelper", format!("Has{api}")),
                ("countHelper", format!("Get{api}Count")),
                ("grantHelper", format!("Grant{api}")),
                ("reconciliationHelper", format!("Await{api}ReconciledEvent")),
            ] {
                item[field] = json!(value);
            }
            if consume {
                item["consumeHelper"] = json!(format!("Consume{api}"));
            }
            for event in ["Granted", "Removed", "Reconciled", "Consumed"] {
                if !consume && event == "Consumed" {
                    continue;
                }
                let key = event.to_ascii_lowercase();
                item["awaitEvents"][&key] = json!(format!("Await{api}{event}Event"));
                item["callbackEvents"][&key] = json!(format!("Subscribe{api}{event}Event"));
            }
            item["callbackEvents"]["signature"] = json!(methods
                .get(format!("Subscribe{api}GrantedEvent").as_str())
                .ok_or("missing generated callback")?);
            let boundary = if consume { "Consumed" } else { "Granted" };
            push(
                &mut out["callbackExamples"],
                json!(format!(
                    "Subscription := Transactions.Subscribe{api}{boundary}Event(OnReward)"
                )),
            );
            let mut binding = bindings(
                &api,
                &[
                    "PurchaseTriggers",
                    "PurchaseButtons",
                    "SuccessTriggers",
                    "OwnershipConfirmedTriggers",
                ],
            );
            item["editableFields"] = binding.clone();
            binding["stableId"] = r["id"].clone();
            push(&mut out["editableFields"]["entitlementBindings"], binding);
        } else {
            item["purchaseHelper"] = json!(helper);
            item["signature"] = json!(signature);
            if kind == "alternate_offer" {
                item["parentStableId"] = p["id"].clone();
            } else {
                item["items"] = r["items"].clone();
            }
        }
        push(&mut out[group], item);
    }
    for r in list(&v["storefrontMembership"]["focused"]) {
        let api = stem(r, "apiStem");
        let mut binding = bindings(&api, &["OpenTriggers"]);
        push(
            &mut out["storefronts"],
            json!({"stableId":r["id"],"verseKey":r["verseKey"],"publicIdentity":identity(r,r,"storefront",&names),"objectType":"storefront","openHelper":format!("Open{api}"),"showHelper":format!("Show{api}Offers"),"titleSymbol":format!("{api}Title"),"editableFields":binding,"entries":r["entries"]}),
        );
        if binding["openTriggers"].is_string() {
            binding["stableId"] = r["id"].clone();
            push(&mut out["editableFields"]["storefrontBindings"], binding);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_managed_sources() -> Result<()> {
        for source in [
            include_str!("../../tests/static.fixture"),
            include_str!("../../tests/dynamic.fixture"),
            include_str!("../../tests/storefront.fixture"),
        ] {
            let v = crate::catalog::parse(source.as_bytes())?;
            let result = integration(&v, source.contains("AllOffersStore_OpenButtons :"))?;
            for row in list(&result["entitlements"])
                .chain(list(&result["alternateOffers"]))
                .chain(list(&result["bundles"]))
            {
                let helper = row.get("primaryPurchaseHelper").unwrap_or(row);
                let name = text(helper.get("name").unwrap_or(&row["purchaseHelper"]));
                assert!(source.contains(&format!("{name}<public>{}", text(&helper["signature"]))));
                for key in list(&row["runtimeOptionsFields"]) {
                    assert!(source.contains(&format!("        {}:", text(key))));
                }
            }
            if source.contains("LegacyPassRuntimeOptions") {
                assert_eq!(
                    result["entitlements"][0]["runtimeOptionsFields"],
                    json!(["PriceVBucks"])
                );
                assert_eq!(
                    result["alternateOffers"][0]["publicIdentity"]["paths"]["entitlement"],
                    result["entitlements"][0]["publicIdentity"]["paths"]["entitlement"]
                );
                assert!(list(&result["bundles"]).any(
                    |b| list(&b["runtimeOptionsFields"]).any(|k| text(k).ends_with("Quantity"))
                ));
            }
            if source.contains("OpenSpecials<public>") {
                assert_eq!(result["storefronts"][0]["openHelper"], "OpenSpecials");
            }
        }
        Ok(())
    }
}
