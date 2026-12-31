use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
fn dynamic(r: &Value) -> bool {
    priced(r)
        || r["dynamicRemaining"] == true
        || list(&r["items"]).any(|i| i.get("quantityBehavior").is_some())
}
fn references(v: &Value, entries: &Value, module: &str) -> Result<String> {
    let mut refs = vec![];
    for i in list(entries) {
        let r = target(v, i)?;
        if i.get("bundleId").is_some() && dynamic(r) {
            continue;
        }
        refs.push(format!("{module}.{}_offer{{}}", stem(r, "offerStem")))
    }
    Ok(refs.join(", "))
}

fn bindings(v: &Value, store: bool) -> Result<(String, String)> {
    let mut meta=String::from("# Generated editable metadata for the UEFN Details panel.\nUEM_DebugCategory<localizes>:message = \"DEBUG\"\nUEM_EnableDebugLogging_ToolTip<localizes>:message = \"Enable additional Transaction Manager runtime diagnostics in the Verse log.\"\n");
    let mut fields=String::from("    # Runtime Diagnostics\n    @editable:\n        ToolTip := UEM_EnableDebugLogging_ToolTip\n        Categories := array{UEM_DebugCategory}\n    EnableDebugLogging:logic = false\n\n");
    let mut seen = HashSet::new();
    let mut add = |symbol: String, label: &str| {
        if seen.insert(symbol.clone()) {
            meta += &format!("{symbol}<localizes>:message = \"{}\"\n", escape(label));
        }
    };
    let mut section = "";
    let mut field = |api: &str, name: &str, role: &str, label: &str, tip: String| {
        let root = if role.starts_with("Open") {
            "Storefronts"
        } else {
            "Entitlements"
        };
        if section != root {
            section = root;
            fields += if root == "Storefronts" {
                "    # Storefront Bindings\n"
            } else {
                "    # Entitlement Purchase Bindings\n"
            };
        }
        let key = stem(&json!({"verseKey":api}), "apiStem");
        let name_key = format!("UEM_{key}_Category");
        let role_key = format!("UEM_{role}Category");
        let root_key = format!("UEM_{root}Category");
        let help = format!(
            "UEM_{key}_{}{}ToolTip",
            role[..1].to_lowercase(),
            &role[1..]
        );
        add(root_key.clone(), &root.to_uppercase());
        add(name_key.clone(), name);
        add(role_key.clone(), label);
        add(help.clone(), &tip);
        let class = if role.ends_with("Buttons") {
            "button"
        } else {
            "trigger"
        };
        fields+=&format!("    @editable:\n        ToolTip := {help}\n        Categories := array{{{root_key}, {name_key}, {role_key}}}\n    {api}_{role} : []{class}_device = array{{}}\n\n");
    };
    for r in list(&v["entitlements"]) {
        let api = stem(r, "apiStem");
        let n = text(&r["name"]);
        let t = &r["triggers"];
        if t["generateTriggerBinding"] == true {
            field(&api,n,"PurchaseTriggers","Purchase Triggers",format!("Activating an assigned Trigger device opens Epic's purchase interface for {n}. Use it only with a deliberate player purchase interaction."))
        }
        if t["generateButtonBinding"] == true {
            field(&api,n,"PurchaseButtons","Purchase Buttons",format!("Interacting with an assigned Button device opens Epic's purchase interface for {n}."))
        }
        if t["generateSuccessTriggerBinding"] == true {
            let event = if r["itemType"] == "consumable" && r["autoConsume"] == true {
                "Consumed"
            } else {
                "Granted"
            };
            field(&api,n,"SuccessTriggers","Success Triggers",format!("Activating an assigned Trigger device fires once after an authoritative successful {event} event for {n}. The event quantity is available through the awaitable Verse API."))
        }
        if r["itemType"] == "durable" && t["generateOwnershipConfirmedTriggerBinding"] == true {
            field(&api,n,"OwnershipConfirmedTriggers","Ownership Confirmed",format!("Activating an assigned Trigger device fires once when reconciliation confirms that {n} is owned on player join. It is intended for durable access effects and does not represent a new purchase."))
        }
    }
    if store {
        field(
            "AllOffersStore",
            "All Offers",
            "OpenButtons",
            "Open Buttons",
            "Interacting with an assigned Button device opens the all-offers storefront.".into(),
        )
    }
    for group in list(&v["storefrontMembership"]["focused"]) {
        if group["generateTriggerBinding"] == true {
            let n = text(&group["name"]);
            field(&stem(group,"apiStem"),n,"OpenTriggers","Open Triggers",format!("Activating an assigned Trigger device opens the {n} storefront. Use it with a deliberate player interaction."))
        }
    }
    meta.push('\n');
    Ok((meta, fields))
}

pub fn generate(v: &Value, store: bool) -> Result<Value> {
    generate_for(v, store, super::DEFAULT_FILE)
}
pub fn generate_for(v: &Value, store: bool, target: &str) -> Result<Value> {
    super::validate_filename(target)?;
    let result = preview(v)?;
    let modules = result["verse"]
        .as_str()
        .ok_or("validate catalog before generation")?;
    if v["schemaVersion"] != 4
        || !v["storefrontMembership"].is_object()
        || v.get("offerDisplayGroups").is_some()
    {
        return Err("requires canonical schema 4 storefront membership".into());
    }
    let cfg = &v["generatedModuleConfiguration"];
    let asset = text(&cfg["assetFolderName"]);
    let mut symbols = HashSet::new();
    for k in [
        "assetFolderName",
        "deviceClassName",
        "infoModuleName",
        "entitlementsModuleName",
        "pricesModuleName",
        "offersModuleName",
    ] {
        let s = text(&cfg[k]);
        if !ident(s) || !symbols.insert(s.to_ascii_lowercase()) {
            return Err("unsafe or duplicate module name".into());
        }
    }
    let mut api = HashSet::new();
    for r in rows(v)
        .into_iter()
        .map(|x| x.0)
        .chain(list(&v["storefrontMembership"]["focused"]))
    {
        let key = stem(r, "apiStem");
        if !ident(&key) || !api.insert(key.to_ascii_lowercase()) {
            return Err("unsafe or duplicate public stem".into());
        }
    }
    let mut file=format!("# {target}\n# Generated and managed by ADEPT Interactive UEFN Transaction Manager. Do not edit manually.\n# Configure through Transaction Manager and integrate from your own Verse using the generated public API; regeneration may replace this file.\n\n# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN\n");
    for chunk in STANDARD
        .encode(serde_json::to_vec(v)?)
        .as_bytes()
        .chunks(100)
    {
        file += "# UEM_DATA ";
        file += std::str::from_utf8(chunk)?;
        file.push('\n');
    }
    file+=&format!("# UEFN_ENTITLEMENT_MANAGER_DATA_END\n\n\nusing {{ /Fortnite.com/Devices }}\nusing {{ /UnrealEngine.com/Marketplace }}\nusing {{ /Fortnite.com/Playspaces }}\nusing {{ /UnrealEngine.com/Temporary/Diagnostics }}\nusing {{ /Verse.org/Assets }}\nusing {{ /Verse.org/Concurrency }}\nusing {{ /Verse.org/Simulation }}\n\nUEMLogChannel := class(log_channel){{}}\n\n{asset}<public> := module {{}}\n\n");
    file += modules;
    file += &device::device(v, store)?;
    Ok(json!({"verse":file,"scope":"managed-device","compiled":false,"storefrontBinding":store}))
}
#[path = "device.rs"]
mod device;
