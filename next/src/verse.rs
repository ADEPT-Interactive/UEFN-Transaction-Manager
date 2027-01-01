//! Read-only preview of the four catalog modules. Never writes Verse.
use crate::{
    catalog::Result,
    edit::{ident, list, rows, text, validate},
};
use serde_json::{json, Value};
use std::collections::HashSet;

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\r' => (),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\\' | '"' | '{' | '}' => {
                out.push('\\');
                out.push(c)
            }
            '\0'..='\x1f' | '\x7f' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out
}
pub(crate) fn stem(r: &Value, field: &str) -> String {
    if let Some(s) = r["publicIdentity"][field].as_str() {
        return s.into();
    }
    let key = text(&r["verseKey"]);
    if !matches!(field, "metadataStem" | "apiStem") {
        return key.into();
    }
    if let Some(s) = r["publicIdentity"]["apiStem"].as_str() {
        return s.into();
    }
    crate::identity::api(key)
}
fn target<'a>(v: &'a Value, i: &Value) -> Result<&'a Value> {
    if let Some(id) = i["bundleId"].as_str() {
        return list(&v["bundles"])
            .find(|b| b["id"] == id)
            .ok_or("unknown bundle".into());
    }
    let e = list(&v["entitlements"])
        .find(|e| e["id"] == i["entitlementId"])
        .ok_or("unknown entitlement")?;
    if let Some(k) = i["offerVerseKey"].as_str() {
        return list(&e["alternateOffers"])
            .find(|a| text(&a["verseKey"]).eq_ignore_ascii_case(k))
            .ok_or("unknown offer".into());
    }
    Ok(e)
}
/// Build the player-visible text exactly once per referenced item. A shared
/// child reached through two nested bundles must contribute its disclosure once.
pub(crate) fn description(v: &Value, r: &Value, parent: &Value) -> Result<String> {
    fn collect(
        v: &Value,
        row: &Value,
        depth: usize,
        seen: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) -> Result<()> {
        if depth > 5 {
            return Err("bundle depth exceeds five".into());
        }
        if !seen.insert(text(&row["id"]).to_owned()) {
            return Ok(());
        }
        if row.get("items").is_none() {
            let o = text(&row["flags"]["paidRandomItemOdds"]).trim();
            if !o.is_empty() && row["flags"]["paidRandomItem"] == true {
                let line = if depth > 0 {
                    format!("{}: {o}", text(&row["name"]))
                } else {
                    o.to_owned()
                };
                if !out.contains(&line) {
                    out.push(line)
                }
            }
        } else {
            for item in list(&row["items"]) {
                let child = if let Some(id) = item["entitlementId"].as_str() {
                    list(&v["entitlements"])
                        .find(|e| e["id"] == id)
                        .ok_or("missing item")?
                } else {
                    target(v, item)?
                };
                collect(v, child, depth + 1, seen, out)?;
            }
        }
        Ok(())
    }
    let mut odds = vec![];
    collect(v, parent, 0, &mut HashSet::new(), &mut odds)?;
    let mut desc = text(&r["description"]).to_owned();
    let duration = text(&r["durationDescription"]);
    if !duration.trim().is_empty() {
        desc.push_str(&format!("\nDuration: {duration}"))
    }
    if !odds.is_empty() {
        desc.push_str(&format!("\nOdds: {}", odds.join("; ")))
    }
    Ok(desc)
}
fn choices(lo: u32, hi: u32) -> String {
    if lo == hi {
        return format!("PriceVBucks = {}.0", lo * 50);
    }
    let mid = (lo + hi) / 2;
    format!("({} or {})", choices(lo, mid), choices(mid + 1, hi))
}
fn priced(r: &Value) -> bool {
    r["dynamicOffer"]["priceBehavior"] == "runtime"
}
fn factory(v: &Value, r: &Value, module: &str) -> Result<String> {
    let api = stem(r, "apiStem");
    let offer = stem(r, "offerStem");
    let mut out = format!("    {api}RuntimeOptions<public> := struct:\n");
    let mut checks = String::new();
    let mut body = String::new();
    let mut args = vec![];
    if priced(r) {
        out += "        PriceVBucks:float\n";
        checks+="        if (IsValidRuntimePrice(Options.PriceVBucks) = false):\n            return false\n";
        args.push("Price := MakePriceVBucks(Options.PriceVBucks)");
    }
    if r["items"].is_array() {
        body += "        var RuntimeOffers:[]tuple(offer, int) = array{}\n";
        let mut fields = HashSet::new();
        for i in list(&r["items"]) {
            let reference = format!("{}_offer{{}}", stem(target(v, i)?, "offerStem"));
            if i["quantityBehavior"] == "runtime" {
                let owner = list(&v["entitlements"])
                    .find(|e| e["id"] == i["entitlementId"])
                    .ok_or("unknown runtime entitlement")?;
                let field = format!("{}Quantity", stem(owner, "apiStem"));
                if !fields.insert(field.to_ascii_lowercase()) {
                    return Err("duplicate runtime quantity field".into());
                }
                out += &format!("        {field}:int\n");
                checks+=&format!("        if (Options.{field} < 0 or Options.{field} > {}):\n            return false\n",owner["maxCount"]);
                body+=&format!("        if (Options.{field} > 0):\n            set RuntimeOffers += array{{({reference}, Options.{field})}}\n");
            } else {
                body += &format!(
                    "        set RuntimeOffers += array{{({reference}, {})}}\n",
                    i["quantity"]
                );
            }
        }
        body += "        if (RuntimeOffers.Length = 0):\n            return false\n";
        args.push("Offers := RuntimeOffers");
    }
    Ok(format!("{out}\n    Make{api}DynamicOffer<public>(Options:{api}RuntimeOptions)<transacts>:?offer =\n{checks}{body}        option{{{module}.{offer}_dynamic_offer{{{}}}}}\n\n",args.join(", ")))
}
fn purchase(v: &Value, r: &Value, primary: bool, fill: bool) -> Result<String> {
    let config = &v["generatedModuleConfiguration"];
    let module = text(&config["offersModuleName"]);
    let api = stem(r, "apiStem");
    let name = escape(text(&r["name"]));
    let bundle = r["items"].is_array();
    let options = if fill {
        String::new()
    } else {
        format!(", Options:{module}.{api}RuntimeOptions")
    };
    let args = if fill { "" } else { ", Options" };
    let mut code = format!("    Open{api}Purchase<public>(Player:player{options}):void =\n");
    if primary && !bundle {
        let key = text(&r["verseKey"]);
        for trace in ["P4 managed device received", "P5 key/product resolved"] {
            code += &format!(
                "        LogDebug(\"[UTM-PROMPT-TRACE] {trace} key={key} product={name}.\")\n"
            );
        }
    }
    code+=&format!("        Acquired := TryAcquireMarketplaceUI(Player)\n        if (Acquired?):\n            spawn{{ExecuteDynamicPurchase{api}(Player{args})}}\n\n    ExecuteDynamicPurchase{api}(Player:player{options})<suspends>:void =\n");
    if fill {
        let i = &r["items"][0];
        let item = list(&v["entitlements"])
            .find(|e| e["id"] == i["entitlementId"])
            .ok_or("missing fill entitlement")?;
        let ty = format!(
            "{}.{}_entitlement",
            text(&config["entitlementsModuleName"]),
            stem(item, "entitlementStem")
        );
        let child = stem(target(v, i)?, "offerStem");
        let key = stem(r, "offerStem");
        code+=&format!("        Purchases := GetPurchasedEntitlements(Player, {ty})\n        var OwnedCount:int = 0\n        if (Purchase := Purchases[0]):\n            set OwnedCount = Purchase(1)\n        MaxCount := {ty}{{}}.MaxCount\n        var RemainingCount:int = MaxCount - OwnedCount\n        if (RemainingCount < 0):\n            set RemainingCount = 0\n        if (RemainingCount > 0):\n            DynamicOffer := {module}.{key}_dynamic_offer{{Offers := array{{({module}.{child}_offer{{}}, RemainingCount)}}}}\n            ExecutePurchase(Player, DynamicOffer, \"{name}\")\n        else:\n            LogDebug(\"{name} has no remaining quantity.\")\n");
    } else {
        let reason = if bundle { "values were" } else { "price was" };
        code+=&format!("        if (DynamicOffer := {module}.Make{api}DynamicOffer(Options)?):\n            ExecutePurchase(Player, DynamicOffer, \"{name}\")\n        else:\n            LogWarning(\"{name} was not opened because its runtime {reason} invalid.\")\n");
    }
    code += "            ReleaseMarketplaceUI(Player)\n";
    Ok(code)
}
pub fn preview(v: &Value) -> Result<Value> {
    let report = validate(v);
    // Empty catalogs can reproduce the protected, zero-asset device
    // scaffold for first-file creation and rollback. Project validation
    // still reports entitlements_min until an item is added.
    if report["draftValid"] != true {
        return Ok(json!({"validation":report}));
    }
    let config = &v["generatedModuleConfiguration"];
    let mut names = HashSet::new();
    let mut module = |field: &str| -> Result<String> {
        let name = text(&config[field]);
        if !ident(name) || !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("invalid or missing {field}").into());
        }
        Ok(name.into())
    };
    let info = module("infoModuleName")?;
    let ent = module("entitlementsModuleName")?;
    let price = module("pricesModuleName")?;
    let offer = module("offersModuleName")?;
    let mut meta = format!("{info}<public> := module:\n");
    let mut types=format!("{ent}<public> := module:\n    using {{ {info} }}\n\n    basic_entitlement<public> := class<abstract><castable>(entitlement){{}}\n\n");
    let mut prices = format!("{price}<public> := module:\n");
    let mut offers=format!("{offer}<public> := module:\n    using {{ {info} }}\n    using {{ {ent} }}\n    using {{ {price} }}\n\n");
    let mut symbols = HashSet::new();
    let mut direct = String::new();
    let mut bundles = String::new();
    let mut factories = String::new();
    let mut dynamic = false;
    let mut purchases = vec![];
    if rows(v).iter().any(|(r, _)| priced(r)) {
        offers+=&format!("    IsValidRuntimePrice<public>(PriceVBucks:float)<transacts>:logic =\n        if ({}):\n            return true\n        false\n\n",choices(1,100));
    }
    for (r, p) in rows(v) {
        let primary = std::ptr::eq(r, p);
        let bundle = p.get("items").is_some();
        let fill = bundle
            && (r["dynamicRemaining"] == true
                || list(&r["items"]).any(|i| i["quantityBehavior"] == "fill-to-max"));
        let runtime =
            priced(r) || (bundle && list(&r["items"]).any(|i| i["quantityBehavior"] == "runtime"));
        dynamic |= runtime || fill;
        let m = stem(r, "metadataStem");
        let pr = stem(r, "priceStem");
        let o = stem(r, "offerStem");
        let e = stem(p, "entitlementStem");
        for (kind, s) in [
            ("metadata", &m),
            ("price", &pr),
            ("offer", &o),
            ("entitlement", &e),
        ] {
            if !ident(s)
                || ((kind != "entitlement" || (primary && !bundle))
                    && !symbols.insert((kind, s.to_ascii_lowercase())))
            {
                return Err(format!("invalid or duplicate {kind} stem").into());
            }
        }
        let name = escape(text(&r["name"]));
        let short = escape(text(&r["shortDescription"]));
        let desc = description(v, r, p)?;
        if desc.chars().count() > 500 {
            return Err("generated description exceeds 500 characters".into());
        }
        let desc = escape(&desc);
        meta+=&format!("    {m}<public> := module:\n        Name<public><localizes>:message = \"{name}\"\n        Description<public><localizes>:message = \"{desc}\"\n        ShortDescription<public><localizes>:message = \"{short}\"\n\n");
        let common = |prefix: &str| {
            format!("        var Name<override>:message = {prefix}{m}.Name\n        var Description<override>:message = {prefix}{m}.Description\n        var ShortDescription<override>:message = {prefix}{m}.ShortDescription\n        var Icon<override>:texture = {}\n",text(&r["iconTexture"]))
        };
        if primary && !bundle {
            types += &format!(
                "    {e}_entitlement<public> := class<concrete>(basic_entitlement):\n{}",
                common("")
            );
            for (label, field) in [
                ("PaidRandomItem", "paidRandomItem"),
                ("PaidArea", "paidArea"),
                ("Consumable", ""),
                ("ConsequentialToGameplay", "consequentialToGameplay"),
            ] {
                let flag = if field.is_empty() {
                    r["itemType"] == "consumable"
                } else {
                    r["flags"][field]
                        .as_bool()
                        .ok_or("missing entitlement flag")?
                };
                types += &format!("        {label}<override>:logic = {flag}\n");
                if field.is_empty() {
                    types += &format!("        MaxCount<override>:int = {}\n", r["maxCount"])
                }
            }
            types.push('\n');
        }
        prices += &format!("    {pr}_price<public>:float = {}.0\n", r["priceVBucks"]);
        let kind = if bundle { "bundle" } else { "entitlement" };
        let mut class = format!(
            "    {o}_offer<public> := class({kind}_offer):\n{}",
            common(&format!("{info}."))
        );
        if bundle {
            let mut parts = vec![];
            for i in list(&r["items"]) {
                parts.push(format!(
                    "({}_offer{{}}, {})",
                    stem(target(v, i)?, "offerStem"),
                    i["quantity"]
                ))
            }
            class += &format!(
                "        Offers<override>:[]tuple(offer, int) = array{{{}}}\n",
                parts.join(", ")
            );
        } else {
            class+=&format!("        EntitlementType<override>:concrete_subtype(entitlement) = {e}_entitlement\n")
        }
        class += &format!(
            "        Price<override>:price_dimension = MakePriceVBucks({price}.{pr}_price)\n"
        );
        let restrictions = &r[if primary && !bundle {
            "offerRestrictions"
        } else {
            "restrictions"
        }];
        let mut lines = String::new();
        for (field, param) in [
            ("blockedCountryCodes", "CountryCode"),
            ("blockedPlatformFamilies", "PlatformFamily"),
        ] {
            let mut seen = HashSet::new();
            for x in list(&restrictions[field]) {
                let s = x.as_str().ok_or("invalid restriction")?;
                if seen.insert(s) {
                    lines += &format!("            {param} <> \"{}\"\n", escape(s))
                }
            }
        }
        if !lines.is_empty() || restrictions.get("minimumPurchaseAge").is_some() {
            class+=&format!("        GetMinPurchaseAge<override>(CountryCode:string, SubdivisionCode:string, PlatformFamily:string)<decides><computes>:int =\n{lines}            return {}\n\n",restrictions["minimumPurchaseAge"].as_u64().unwrap_or(0))
        }
        let dest = if bundle { &mut bundles } else { &mut offers };
        if !bundle || !runtime {
            dest.push_str(&class)
        }
        if fill || runtime {
            purchases.push(purchase(v, r, primary, fill)?);
            let mut variant = class.replacen("_offer<public>", "_dynamic_offer<public>", 1);
            if bundle {
                let start = variant.find(" = array{").ok_or("missing offer contents")? + 9;
                let end = start
                    + variant[start..]
                        .find('\n')
                        .ok_or("missing contents boundary")?;
                variant.replace_range(start..end, "}");
            }
            dest.push_str(&variant);
        }
        if runtime {
            if !symbols.insert(("runtime", stem(r, "apiStem").to_ascii_lowercase())) {
                return Err("duplicate runtime factory".into());
            }
            let code = factory(v, r, &offer)?;
            if bundle {
                factories += &code
            } else {
                direct += &code
            }
        }
    }
    Ok(
        json!({"scope":if dynamic{"dynamic-modules"}else{"static-modules"},"verse":format!("{meta}{types}{prices}\n{offers}{direct}{bundles}{factories}"),"dynamicPurchaseMethods":purchases,"validation":report}),
    )
}
mod integration;
pub use integration::{integration, integration_for};
mod managed;
pub use managed::{generate, generate_for};
pub const DEFAULT_FILE: &str = "managed_transactions.verse";
/// 4.6.1 accepts a Verse basename. Refuse reserved device names on every host.
pub fn validate_filename(name: &str) -> Result<&str> {
    let valid = name.rsplit_once('.').is_some_and(|(stem, ext)| {
        let base = stem.to_ascii_uppercase();
        ext.eq_ignore_ascii_case("verse")
            && name.len() <= 255
            && stem.as_bytes().first().is_some_and(|c| !c.is_ascii_digit())
            && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            && !["COM", "LPT"].iter().any(|p| {
                base.strip_prefix(p)
                    .is_some_and(|n| n.len() == 1 && ("123456789".contains(n)))
            })
    });
    if valid {
        Ok(name)
    } else {
        Err("Choose a Verse basename such as managed_transactions.verse.".into())
    }
}
pub fn source_options(bytes: &[u8]) -> Result<(&str, bool)> {
    let s = std::str::from_utf8(bytes)?
        .trim_start_matches('\u{feff}')
        .trim_start();
    if s.starts_with('{') {
        return Ok((DEFAULT_FILE, false));
    }
    let name = s
        .lines()
        .next()
        .and_then(|s| s.strip_prefix("# "))
        .unwrap_or(DEFAULT_FILE);
    let binding = s
        .lines()
        .any(|line| line.trim() == "AllOffersStore_OpenButtons : []button_device = array{}");
    Ok((validate_filename(name)?, binding))
}
#[cfg(test)]
#[test]
fn portable_managed_file_names() {
    for name in [
        "managed_transactions.verse",
        "_Custom8.VERSE",
        "IslandShop.verse",
    ] {
        assert_eq!(validate_filename(name).unwrap(), name);
    }
    for name in [
        "",
        "file",
        "test.verse.verse",
        "X/V.verse",
        "..\\X.verse",
        "C:x.verse",
        "/X.verse",
        "V.verse\n",
        "123.verse",
        "CON.verse",
        "COM1.verse",
        "nul.verse",
        "a.verse:x",
        "ß.verse",
    ] {
        assert!(validate_filename(name).is_err(), "{name}");
    }
}
