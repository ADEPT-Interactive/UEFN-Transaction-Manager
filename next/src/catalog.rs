use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, io::Read, path::Path};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const LIMIT: u64 = 64 << 20;

pub use crate::shape::check as editable_shape;

pub fn read(path: &Path) -> Result<Vec<u8>> {
    if !path.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    let f = fs::File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    let mut data = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut data)?;
    if data.len() as u64 > LIMIT {
        return Err("input exceeds 64 MiB".into());
    }
    Ok(data)
}

pub fn parse(data: &[u8]) -> Result<Value> {
    Ok(decode(data, true)?.data)
}

/// Decode only an original catalog. A recovery copy must never wrap another
/// archive, including one written by a BOM-emitting JSON editor.
pub fn snapshot_input(data: &[u8]) -> Result<Value> {
    Ok(decode(data, false)?.data)
}

/// Migration review may only acknowledge the exact saved program. Catalog
/// identity alone does not cover manual additions outside the metadata block.
pub fn verify_snapshot_source(archive: &[u8], generated: &[u8]) -> Result<()> {
    let original = decode(archive, true)?.original.ok_or("Expected a recovery snapshot.")?;
    if original != generated {
        return Err("Generated Verse differs from the saved source. Keep reviewing in 4.x.".into());
    }
    Ok(())
}

pub(crate) struct Decoded {
    pub data: Value,
    pub original: Option<Vec<u8>>,
    pub preferences: Value,
}

pub(crate) fn decode(data: &[u8], allow_snapshot: bool) -> Result<Decoded> {
    let text = std::str::from_utf8(data)?
        .trim_start_matches('\u{feff}')
        .trim();
    let mut value: Value = if text.starts_with('{') {
        serde_json::from_str(text)?
    } else {
        let mut state = 0;
        let mut encoded = String::new();
        for line in text.lines().map(str::trim) {
            match line {
                "# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN" if state == 0 => state = 1,
                "# UEFN_ENTITLEMENT_MANAGER_DATA_END" if state == 1 => state = 2,
                "# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN" | "# UEFN_ENTITLEMENT_MANAGER_DATA_END" => {
                    return Err("ambiguous managed manifest".into())
                }
                _ if state == 1 => encoded.push_str(
                    line.strip_prefix("# UEM_DATA ")
                        .ok_or("unexpected manifest line")?,
                ),
                _ => (),
            }
        }
        if state != 2 {
            return Err("no complete managed manifest".into());
        }
        serde_json::from_slice(
            &STANDARD
                .decode(encoded)
                .map_err(|_| "invalid manifest encoding")?,
        )?
    };
    if value["format"] == "utm5.snapshot.1" {
        if !allow_snapshot {
            return Err("already a snapshot".into());
        }
        let original = STANDARD
            .decode(value["originalBase64"].as_str().ok_or("missing backup")?)
            .map_err(|_| "invalid backup encoding")?;
        let catalog = decode(&original, false)?;
        if catalog.data != value["catalog"] {
            return Err("snapshot and backup disagree".into());
        }
        return Ok(Decoded {
            data: catalog.data,
            original: Some(original),
            preferences: value["preferences"].take(),
        });
    }
    if !matches!(value["schemaVersion"].as_u64(), Some(2..=4)) || !value["entitlements"].is_array()
    {
        return Err("expected UTM schema 2–4 with entitlements".into());
    }
    for key in ["bundles", "retiredVerseKeys", "offerDisplayGroups"] {
        if value.get(key).is_some_and(|v| !v.is_array()) {
            return Err(format!("invalid {key}").into());
        }
    }
    if let Some(s) = value.get("storefrontMembership") {
        if !s["focused"].is_array() || !s["allOffers"].is_array() {
            return Err("invalid storefront membership".into());
        }
    }
    Ok(Decoded {
        data: value,
        original: None,
        preferences: Value::Null,
    })
}

pub fn inspect(v: &Value) -> Value {
    let mut seen = HashSet::new();
    let mut ids = HashSet::new();
    let mut issues = vec![];
    for key in v["retiredVerseKeys"].as_array().into_iter().flatten() {
        if let Some(k) = key.as_str() {
            seen.insert(k.to_ascii_lowercase());
        } else {
            issues.push("invalid retired key".to_string());
        }
    }
    let mut rows = vec![];
    for group in ["entitlements", "bundles"] {
        for item in v[group].as_array().into_iter().flatten() {
            rows.push(item);
            rows.extend(item["alternateOffers"].as_array().into_iter().flatten());
        }
    }
    for (i, row) in rows.iter().enumerate() {
        let key = row["verseKey"].as_str().unwrap_or("");
        if key.is_empty() || !seen.insert(key.to_ascii_lowercase()) {
            issues.push(format!(
                "record {i}: missing, duplicate or retired verseKey"
            ));
        }
        let id = row["id"].as_str().unwrap_or("");
        if id.is_empty() || !ids.insert(id) {
            issues.push(format!("record {i}: missing or duplicate id"));
        }
    }
    json!({"schema":v["schemaVersion"],"records":rows.len(),"issues":issues,"scope":"identity screening only"})
}

pub fn rename(mut v: Value, id: &str, name: &str) -> Result<Value> {
    if name.trim().is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err("expected 1–120 printable characters".into());
    }
    if inspect(&v)["issues"] != json!([]) {
        return Err("resolve identity issues in 4.x first".into());
    }
    for group in ["entitlements", "bundles"] {
        for item in v[group].as_array_mut().into_iter().flatten() {
            if item["id"] == id {
                item["name"] = json!(name);
                return Ok(v);
            }
            for alt in item["alternateOffers"].as_array_mut().into_iter().flatten() {
                if alt["id"] == id {
                    alt["name"] = json!(name);
                    return Ok(v);
                }
            }
        }
    }
    Err("unknown record id".into())
}
