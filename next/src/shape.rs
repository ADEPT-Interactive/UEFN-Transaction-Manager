//! Structural checks at the editor boundary. Business rules and repairable values
//! belong to edit::validate. Never guess which record a duplicate ID refers to.
use crate::{catalog::Result, Value};
use std::collections::HashSet;

fn array<'a>(obj: &'a Value, field: &str, path: &str) -> Result<&'a [Value]> {
    match obj.get(field) {
        None => Ok(&[]),
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(format!("{path}.{field} must be a list.").into()),
    }
}

fn scalar_fields(obj: &Value, fields: &[&str], path: &str) -> Result<()> {
    for &key in fields {
        if matches!(obj.get(key), Some(Value::Object(_) | Value::Array(_))) {
            return Err(format!("{path}.{key} must be a single value.").into());
        }
    }
    Ok(())
}

fn references(obj: &Value, field: &str, path: &str) -> Result<()> {
    for (n, reference) in array(obj, field, path)?.iter().enumerate() {
        let name = format!("{path}.{field}[{n}]");
        if !reference.is_object() {
            return Err(format!("{name} must be a reference to an offer or bundle.").into());
        }
        for k in ["entitlementId", "offerVerseKey", "bundleId"] {
            if reference.get(k).is_some_and(|v| !v.is_string()) {
                return Err(format!("{name}.{k} must be text.").into());
            }
        }
        scalar_fields(reference, &["quantity", "quantityBehavior"], &name)?;
    }
    Ok(())
}

fn records<'a>(
    obj: &'a Value,
    field: &str,
    parent: &str,
    ids: &mut HashSet<&'a str>,
) -> Result<()> {
    for (i, row) in array(obj, field, parent)?.iter().enumerate() {
        let path = format!("{parent}.{field}[{i}]");
        if !row.is_object() {
            return Err(format!("{path} must be a record.").into());
        }
        let id=row["id"].as_str().filter(|s|!s.trim().is_empty()&&!s.chars().any(char::is_control))
            .ok_or_else(||format!("{path}.id must be a stable, non-empty text ID. Restore a backup or open a corrected copy."))?;
        if !ids.insert(id) {
            return Err(format!(
                "{path}.id is duplicated. Restore a backup or open a corrected copy."
            )
            .into());
        }
        for k in [
            "name",
            "verseKey",
            "description",
            "shortDescription",
            "iconTexture",
            "itemType",
        ] {
            if row.get(k).is_some_and(|v| !v.is_string()) {
                return Err(format!("{path}.{k} must be text.").into());
            }
        }
        scalar_fields(
            row,
            &[
                "durationDescription",
                "priceVBucks",
                "maxCount",
                "dynamicRemaining",
                "autoConsume",
            ],
            &path,
        )?;
        for k in [
            "publicIdentity",
            "restrictions",
            "offerRestrictions",
            "triggers",
            "flags",
            "dynamicOffer",
        ] {
            let Some(object) = row.get(k) else { continue };
            if !object.is_object() {
                return Err(format!("{path}.{k} must be a record.").into());
            }
            if matches!(k, "restrictions" | "offerRestrictions") {
                for key in ["blockedCountryCodes", "blockedPlatformFamilies"] {
                    if array(object, key, &format!("{path}.{k}"))?
                        .iter()
                        .any(|value| !value.is_string())
                    {
                        return Err(format!("{path}.{k}.{key} must contain text.").into());
                    }
                }
                scalar_fields(object, &["minimumPurchaseAge"], &format!("{path}.{k}"))?;
            } else if let Some((key, _)) = object
                .as_object()
                .and_then(|obj| obj.iter().find(|(_, v)| v.is_object() || v.is_array()))
            {
                return Err(format!("{path}.{k}.{key} must be a single value.").into());
            }
        }
        if field != "bundles" && row.get("items").is_some() {
            return Err(format!("{path}.items belongs on a bundle.").into());
        }
        if field != "entitlements" && row.get("alternateOffers").is_some() {
            return Err(format!("{path}.alternateOffers belongs on an entitlement.").into());
        }
        match field {
            "entitlements" => records(row, "alternateOffers", &path, ids)?,
            "bundles" => references(row, "items", &path)?,
            "focused" | "offerDisplayGroups" => references(row, "entries", &path)?,
            _ => (),
        }
    }
    Ok(())
}

pub fn check(v: &Value) -> Result<()> {
    if !v["entitlements"].is_array() {
        return Err("catalog.entitlements must be a list.".into());
    }
    let mut ids = HashSet::new();
    for key in ["entitlements", "bundles", "offerDisplayGroups"] {
        records(v, key, "catalog", &mut ids)?;
    }
    if let Some(m) = v.get("storefrontMembership") {
        if !m.is_object() {
            return Err("catalog.storefrontMembership must be a record.".into());
        }
        references(m, "allOffers", "catalog.storefrontMembership")?;
        records(m, "focused", "catalog.storefrontMembership", &mut ids)?;
    }
    if let Some(c) = v.get("generatedModuleConfiguration") {
        if !c.is_object() {
            return Err("catalog.generatedModuleConfiguration must be a record.".into());
        }
        scalar_fields(
            c,
            &crate::preset::MODULES,
            "catalog.generatedModuleConfiguration",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit, json};
    #[test]
    fn structural_damage_is_distinct_from_repairable_values() {
        let v: Value = serde_json::from_str(include_str!("../tests/catalog.json")).unwrap();
        for (pointer, value, field) in [
            ("/entitlements/0", Value::Null, "entitlements[0]"),
            (
                "/entitlements/0/alternateOffers",
                json!(1),
                "alternateOffers",
            ),
            ("/entitlements/0/alternateOffers/0/id", json!("box"), "id"),
            ("/entitlements/1/name", json!({}), "name"),
            ("/bundles/0/items/1", Value::Null, "items[1]"),
            (
                "/storefrontMembership/allOffers/1/offerVerseKey",
                json!(3),
                "offerVerseKey",
            ),
        ] {
            let mut broken = v.clone();
            *broken.pointer_mut(pointer).unwrap() = value;
            assert!(check(&broken).unwrap_err().to_string().contains(field));
            assert_eq!(edit::validate(&broken)["draftValid"], false);
        }
        let mut broken = v.clone();
        broken["entitlements"][0]["priceVBucks"] = json!(525);
        assert!(check(&broken).is_ok());
        assert_eq!(edit::validate(&broken)["draftValid"], false);
        assert!(check(&v).is_ok());
    }

    #[test]
    fn batch_cannot_reuse_ids_or_skip_identity_adoption() {
        let v: Value = serde_json::from_str(include_str!("../tests/catalog.json")).unwrap();
        let mut alternate = v["entitlements"][0]["alternateOffers"][0].clone();
        alternate["id"] = json!("kit");
        alternate["verseKey"] = json!("spare");
        let mut ops = json!([
            {"op":"set","group":"allOffers","value":[]},
            {"op":"delete","group":"bundles","id":"kit"},
            {"op":"create","group":"alternateOffers","parentId":"pass","value":alternate}
        ]);
        let result = edit::patch(v.clone(), &ops).unwrap();
        assert!(result.get("catalog").is_none());
        assert!(
            edit::list(&result["validation"]["issues"]).any(|r| r["rule"] == "retired_id_reuse")
        );
        ops[2]["value"]["id"] = json!("unique");
        ops[2]["value"]["publicIdentity"] = json!({"priceStem":"existing_price"});
        assert!(edit::patch(v, &ops).is_err());
    }
}
