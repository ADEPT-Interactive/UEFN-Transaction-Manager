//! Opt-in starter offers. The five definitions use the 4.6.1 defaults except for
//! project-owned identity, the placeholder path and disclosures supplied by a creator.
use crate::{
    catalog::Result,
    edit::{list, text},
    identity, json, mutation, review, Value,
};

pub const DEFINITIONS: &str = include_str!("templates.json");

pub fn definitions() -> Result<Value> {
    Ok(serde_json::from_str(DEFINITIONS)?)
}
pub fn tool() -> Value {
    json!({"name":"utm_templates","description":"List starter offers with {} or preview one using template and name. Supply durationDescription for timed access or paidRandomItemOdds for random items. No mutation or store membership. Use agentOperation with authorized apply_catalog_patch in Studio, operations with offline utm_patch_preview.","inputSchema":{
        "type":"object","properties":{
            "template":{"type":"string","enum":["durable","consumable","timed","random","access"]},
            "name":{"type":"string","minLength":1,"maxLength":50},
            "priceVBucks":{"type":"integer","minimum":50,"maximum":5000,"multipleOf":50},
            "iconTexture":{"type":"string"},
            "durationDescription":{"type":"string"},
            "paidRandomItemOdds":{"type":"string"}
        },"additionalProperties":false
    },"annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}})
}

fn required<'a>(request: &'a Value, key: &str, message: &str) -> Result<&'a str> {
    let v = text(&request[key]).trim();
    if v.is_empty() || v.chars().count() > 500 {
        return Err(message.into());
    }
    Ok(v)
}

pub fn create(catalog: &Value, request: &Value) -> Result<(Value, Value)> {
    let key = text(&request["template"]);
    let defs = definitions()?;
    let mut offer = list(&defs)
        .find(|v| v["key"] == key)
        .ok_or("Choose an existing offer template.")?["offer"]
        .clone();
    let name = required(request, "name", "Enter an offer name.")?;
    if name.chars().count() > 50 {
        return Err("Offer names can have up to 50 characters.".into());
    }
    if !request.as_object().is_some_and(|o| {
        o.keys().all(|k| match k.as_str() {
            "template" | "name" | "iconTexture" | "priceVBucks" => true,
            "durationDescription" => key == "timed",
            "paidRandomItemOdds" => key == "random",
            _ => false,
        })
    }) {
        return Err("Unexpected template option.".into());
    }
    offer["name"] = json!(name);
    if let Some(price) = request.get("priceVBucks") {
        if !price
            .as_u64()
            .is_some_and(|p| (50..=5000).contains(&p) && p % 50 == 0)
        {
            return Err("Use 50 to 5,000 V-Bucks in steps of 50.".into());
        }
        offer["priceVBucks"] = price.clone();
    }
    match key {
        "timed" => {
            offer["durationDescription"] = json!(required(
                request,
                "durationDescription",
                "Describe how long access lasts."
            )?)
        }
        "random" => {
            offer["flags"]["paidRandomItemOdds"] = json!(required(
                request,
                "paidRandomItemOdds",
                "Provide the actual odds for each outcome."
            )?)
        }
        _ => {}
    }
    let folder = text(&catalog["generatedModuleConfiguration"]["assetFolderName"]);
    let icon = match request.get("iconTexture") {
        Some(v) => v.as_str().ok_or("Use a texture reference.")?.trim(),
        None => "",
    };
    offer["iconTexture"] = if icon.is_empty() {
        json!(format!("{folder}.UTM_PlaceholderIcon"))
    } else {
        json!(icon)
    };
    let agent = json!({"type":"create_entitlement","data":offer});
    let mut ids = identity::identities(catalog);
    let ops = mutation::translate(catalog, "create_entitlement", &agent, || {
        Ok(identity::allocate(&mut ids, name))
    })?;
    Ok((ops, agent))
}
pub fn call(catalog: &Value, binding: bool, request: &Value) -> Result<Value> {
    if request.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(
            json!({"templates":definitions()?,"defaultIcon":format!("{}.UTM_PlaceholderIcon",text(&catalog["generatedModuleConfiguration"]["assetFolderName"])),"dryRun":true}),
        );
    }
    let (ops, agent) = create(catalog, request)?;
    let mut plan = review::preview(catalog, binding, &ops)?;
    plan["agentOperation"] = agent;
    plan["dryRun"] = json!(true);
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> Value {
        serde_json::from_str(include_str!("../tests/catalog.json")).unwrap()
    }
    #[test]
    fn all_five_templates_match_tagged_defaults_and_reserve_identities() -> Result<()> {
        let fixtures: Value = serde_json::from_str(include_str!("../tests/generated-cases.json"))?;
        let orig = &fixtures["inputs"]["presets"]["entitlements"];
        let defs = definitions()?;
        assert_eq!(list(orig).count(), 5);
        assert_eq!(list(&defs).count(), 5);
        let mut data = input();
        data["retiredVerseKeys"] = json!(["pine_pass"]);
        let before = data.clone();
        for (definition, r) in list(&defs).zip(list(orig)) {
            let mut stripped = r.clone();
            for name in ["id", "iconTexture", "verseKey"] {
                stripped.as_object_mut().unwrap().remove(name);
            }
            assert_eq!(definition["offer"], stripped);
            let mut request = json!({"template":definition["key"],"name":"Pine Pass"});
            match text(&definition["key"]) {
                "timed" => request["durationDescription"] = json!("30 days after purchase."),
                "random" => request["paidRandomItemOdds"] = json!("Pearl 60%, quartz 40%."),
                _ => {}
            }
            let result = call(&data, false, &request)?;
            let row = &result["operations"][0]["value"];
            assert_eq!(row["verseKey"], "pine_pass_2");
            assert_eq!(row["iconTexture"], "Icons.UTM_PlaceholderIcon");
            assert_eq!(row["priceVBucks"], 100);
            assert_eq!(row["triggers"], r["triggers"]);
            assert!(result["agentOperation"]["data"].get("verseKey").is_none());
            assert_eq!(result["validation"]["valid"], true);
        }
        assert_eq!(data, before);
        Ok(())
    }
    #[test]
    fn refuses_identity_injection_and_missing_or_inapplicable_disclosures() {
        for args in [
            json!({"template":"random","name":"Pearl"}),
            json!({"template":"timed","name":"Month","durationDescription":" "}),
            json!({"template":"durable","name":"Peak","verseKey":"pass"}),
            json!({"template":"access","name":"Peak","priceVBucks":75}),
            json!({"template":"durable","name":"Peak","paidRandomItemOdds":"100%"}),
            json!({"template":"unknown","name":"Peak"}),
        ] {
            assert!(call(&input(), false, &args).is_err(), "{args}");
        }
    }
}
