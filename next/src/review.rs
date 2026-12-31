//! Read-only change sets for operators and agents. All application goes through the normal draft transaction.
use crate::{
    catalog::Result,
    edit::{self, list, text},
    json, Value,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
type Entries = BTreeMap<(String, String), Value>;

fn inventory(v: &Value, binding: bool) -> Result<Entries> {
    let mut rows = Entries::new();
    let mut add = |group: &str, key: &str, row: Value| -> Result<()> {
        if key.is_empty() || rows.insert((group.into(), key.into()), row).is_some() {
            return Err(
                format!("Repair duplicate or empty {group} IDs before comparing drafts.").into(),
            );
        }
        Ok(())
    };
    for (item, parent) in edit::rows(v) {
        let mut row = item.clone();
        let group = if !std::ptr::eq(item, parent) {
            row["parentId"] = parent["id"].clone();
            "alternateOffers"
        } else if item.get("items").is_some() {
            "bundles"
        } else {
            "entitlements"
        };
        if let Some(o) = row.as_object_mut() {
            if let Some(children) = o.remove("alternateOffers") {
                if list(&children).next().is_some() {
                    row["alternateOfferOrder"] = json!(ids(&children));
                }
            }
        }
        add(group, text(&item["id"]), row)?;
    }
    for store in list(&v["storefrontMembership"]["focused"]) {
        add("focused", text(&store["id"]), store.clone())?;
    }
    let all = &v["storefrontMembership"]["allOffers"];
    add("allOffers", "all", json!({"entries":all}))?;
    let mut metadata = v.clone();
    let config = metadata.as_object_mut().ok_or("Expected a catalog.")?;
    for k in ["entitlements", "bundles", "storefrontMembership", "config"] {
        config.remove(k);
    }
    if list(&metadata["retiredVerseKeys"]).next().is_none() {
        metadata.as_object_mut().unwrap().remove("retiredVerseKeys");
    }
    metadata["generateStorefrontBinding"] = json!(binding);
    metadata["order"] = json!({"entitlements":ids(&v["entitlements"]),"bundles":ids(&v["bundles"]),"focused":ids(&v["storefrontMembership"]["focused"])});
    add("project", "configuration", metadata)?;
    Ok(rows)
}
fn ids(v: &Value) -> Vec<&Value> {
    list(v).map(|r| &r["id"]).collect()
}
fn fields(path: &str, a: Option<&Value>, b: Option<&Value>, output: &mut Vec<Value>) {
    if a == b {
        return;
    }
    if let (Some(Value::Object(before)), Some(Value::Object(after))) = (a, b) {
        for key in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
            let field = if path.is_empty() {
                key.to_owned()
            } else {
                format!("{path}.{key}")
            };
            fields(&field, before.get(key), after.get(key), output);
        }
    } else {
        output.push(json!({"field":path,"before":a,"after":b,"wasPresent":a.is_some(),"isPresent":b.is_some()}));
    }
}
/// Match by stored identity and kind, never by the order or a localized display name.
pub fn catalog(
    before: &Value,
    before_binding: bool,
    after: &Value,
    after_binding: bool,
) -> Result<Value> {
    let a = inventory(before, before_binding)?;
    let b = inventory(after, after_binding)?;
    let mut changes = vec![];
    let mut counts = [0usize; 3];
    for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        let (x, y) = (a.get(key), b.get(key));
        if x == y {
            continue;
        }
        let empty = json!({});
        let (old, new) = (x.unwrap_or(&empty), y.unwrap_or(&empty));
        let mut diff = Vec::new();
        fields("", Some(old), Some(new), &mut diff);
        // Creation/removal is already visible. Show order changes only when existing entries move.
        if key.0 == "project" {
            diff.retain(|change| {
                if !text(&change["field"]).starts_with("order.") {
                    return true;
                }
                let aa = ids_text(&change["before"]);
                let bb = ids_text(&change["after"]);
                let common = aa.iter().copied().collect::<HashSet<_>>();
                let other = bb.iter().copied().collect::<HashSet<_>>();
                aa.iter()
                    .filter(|key| other.contains(**key))
                    .ne(bb.iter().filter(|key| common.contains(**key)))
            });
        }
        if diff.is_empty() {
            continue;
        }
        let (action, n) = if x.is_none() {
            ("added", 0)
        } else if y.is_none() {
            ("removed", 1)
        } else {
            ("modified", 2)
        };
        counts[n] += 1;
        let name = match key.0.as_str() {
            "allOffers" => "All Offers",
            "project" => "Generator & catalog",
            _ => text(&y.or(x).unwrap()["name"]),
        };
        changes.push(json!({"action":action,"group":key.0,"id":key.1,"name":name,"changes":diff}));
    }
    Ok(
        json!({"format":"utm.review.1","changes":changes,"added":counts[0],"removed":counts[1],"modified":counts[2],"projectWrites":false}),
    )
}
fn ids_text(v: &Value) -> Vec<&str> {
    list(v).map(text).collect()
}

/// Derive a standard patch from one explicit batch selection. No implicit clamping or rounding.
pub fn price_patch(v: &Value, request: &Value) -> Result<Value> {
    if !request.as_object().is_some_and(|o| o.len() == 3) {
        return Err("Expected ids, action and amount.".into());
    }
    let selected = request["ids"]
        .as_array()
        .filter(|v| (1..=256).contains(&v.len()))
        .ok_or("Select 1–256 listings.")?;
    let amount = request["amount"]
        .as_i64()
        .filter(|n| (-5000..=5000).contains(n) && n % 50 == 0)
        .ok_or("Use a multiple of 50 within ±5,000.")?;
    let index = edit::rows(v);
    let mut unique = HashSet::new();
    let mut ops = Vec::new();
    for key in selected {
        let key = key.as_str().ok_or("Expected a stable offer ID.")?;
        if !unique.insert(key) {
            return Err("Each listing can only be selected once.".into());
        }
        let mut matches = index.iter().copied().filter(|(r, _)| r["id"] == key);
        let (row, parent) = matches
            .next()
            .ok_or("Selection contains an unknown listing.")?;
        if matches.next().is_some() {
            return Err("Ambiguous selection.".into());
        }
        let old = row["priceVBucks"]
            .as_i64()
            .ok_or("Fix invalid prices first.")?;
        let price = match text(&request["action"]) {
            "set" => amount,
            "adjust" => old.checked_add(amount).ok_or("Price overflow.")?,
            _ => return Err("Choose set or adjust.".into()),
        };
        if !(50..=5000).contains(&price) || price % 50 != 0 {
            return Err(format!(
                "{} would cost {price} V-Bucks. Keep every price within 50–5,000.",
                text(&row["name"])
            )
            .into());
        }
        if old == price {
            continue;
        }
        let group = if !std::ptr::eq(row, parent) {
            "alternateOffers"
        } else if row["items"].is_array() {
            "bundles"
        } else {
            "entitlements"
        };
        let mut op = json!({"op":"update","group":group,"id":key,"value":{"priceVBucks":price}});
        if group == "alternateOffers" {
            op["parentId"] = parent["id"].clone();
        }
        ops.push(op);
    }
    if ops.is_empty() {
        return Err("No prices would change.".into());
    }
    Ok(Value::Array(ops))
}
/// CLI and stdio must return the same review, including for a dry run with no export enabled.
pub fn patch(v: &Value, ops: &Value) -> Result<Value> {
    let mut result = edit::patch(v.clone(), ops)?;
    if result["catalog"].is_object() {
        result["review"] = catalog(v, false, &result["catalog"], false)?;
    }
    Ok(result)
}

/// Both Studio and CLI accept the operations produced by 'utm batch'. Ignore
/// the previous report and compute the actual effect against today's input.
pub fn operations(bytes: &[u8]) -> Result<Value> {
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("Split the proposed changes into smaller files.".into());
    }
    let mut doc = crate::parse_fields(std::str::from_utf8(
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes),
    )?)?;
    if doc.is_array() {
        return Ok(doc);
    }
    if doc["operations"].is_array()
        && (doc["format"] == "utm.review.1" || doc.as_object().is_some_and(|o| o.len() == 1))
    {
        return Ok(doc["operations"].take());
    }
    Err("Expected an array of patch operations or a UTM review with operations.".into())
}

pub fn preview(v: &Value, binding: bool, ops: &Value) -> Result<Value> {
    preview_with_catalog(v, binding, ops).map(|(review, _)| review)
}

/// Keep the exact validated projection alongside its diff for local tests.
/// The projected catalog is never written or returned to an agent by default.
pub fn preview_with_catalog(v: &Value, binding: bool, ops: &Value) -> Result<(Value, Value)> {
    let mut next = edit::patch(v.clone(), ops)?;
    if next["catalog"].is_null() {
        return Err(format!(
            "Resolve these issues before applying: {}",
            next["validation"]["issues"]
        )
        .into());
    }
    let after = &next["catalog"];
    crate::verse::generate(after, binding)?;
    let mut review = catalog(v, binding, after, binding)?;
    review["operations"] = ops.clone();
    review["validation"] = next["validation"].clone();
    Ok((review, next["catalog"].take()))
}

fn strip_manifest(source: &str) -> (Vec<&str>, Vec<&str>) {
    let mut lines = vec![];
    let mut meta = vec![];
    let mut manifest = false;
    for line in source.lines() {
        if line.trim() == "# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN" {
            manifest = true;
        }
        if manifest && line.trim_start().starts_with("# UEM_DATA ") {
            meta.push(line);
            continue;
        }
        if line.trim() == "# UEFN_ENTITLEMENT_MANAGER_DATA_END" {
            manifest = false;
        }
        lines.push(line);
    }
    (lines, meta)
}
/// Unique-line anchors in the longest increasing sequence. Repeated lines between
/// anchors are compared directly. Time and space stay bounded for generated Verse.
fn anchors<'a>(before: &[&'a str], after: &[&'a str]) -> Vec<(usize, usize)> {
    fn positions<'a>(seq: &[&'a str]) -> HashMap<&'a str, usize> {
        let mut map = HashMap::with_capacity(seq.len());
        for (i, &line) in seq.iter().enumerate() {
            map.entry(line).and_modify(|p| *p = usize::MAX).or_insert(i);
        }
        map
    }
    let a = positions(before);
    let b = positions(after);
    let mut parents = vec![];
    let mut ends: Vec<(usize, usize)> = vec![];
    for (i, &line) in before.iter().enumerate() {
        if a.get(line) != Some(&i) {
            continue;
        }
        let Some(&j) = b.get(line).filter(|&&n| n != usize::MAX) else {
            continue;
        };
        let pos = ends.partition_point(|&(k, _)| k < j);
        let prev = pos.checked_sub(1).map(|idx| ends[idx].1);
        let point = (j, parents.len());
        parents.push(((i, j), prev));
        if pos == ends.len() {
            ends.push(point);
        } else {
            ends[pos] = point;
        }
    }
    let mut next = ends.last().map(|e| e.1);
    let mut anchors = vec![];
    while let Some(i) = next {
        let (pair, prev) = parents[i];
        anchors.push(pair);
        next = prev;
    }
    anchors.reverse();
    anchors.push((before.len(), after.len()));
    anchors
}
pub fn verse(before: &str, after: &str) -> Result<Value> {
    if before.len().max(after.len()) > 16 << 20 {
        return Err("Use an external diff for Verse above 16 MiB.".into());
    }
    let (a, old_meta) = strip_manifest(before);
    let (b, new_meta) = strip_manifest(after);
    if a.len().max(b.len()) > 150_000 {
        return Err("File exceeds the local diff limit of 150,000 lines.".into());
    }
    let (mut x, mut y) = (0usize, 0usize);
    let mut groups = vec![];
    let (mut added, mut removed, mut shown) = (0usize, 0usize, 0usize);
    let mut bytes = 0usize;
    for (i, j) in anchors(&a, &b) {
        while x < i && y < j && a[x] == b[y] {
            x += 1;
            y += 1;
        }
        let (mut ax, mut by) = (i, j);
        while x < ax && y < by && a[ax - 1] == b[by - 1] {
            ax -= 1;
            by -= 1;
        }
        if ax > x || by > y {
            let mut lines = vec![];
            removed += ax - x;
            added += by - y;
            for (kind, start, end, s) in [("-", x, ax, &a), ("+", y, by, &b)] {
                for (line_no, line) in s.iter().enumerate().take(end).skip(start) {
                    if shown >= 1800 || bytes + line.len() > 768 * 1024 {
                        break;
                    }
                    bytes += line.len();
                    shown += 1;
                    lines.push(json!({"kind":kind,"line":line_no+1,"text":line}));
                }
            }
            if !lines.is_empty() {
                groups.push(json!({"old":x+1,"new":y+1,"lines":lines}));
            }
        }
        x = i + 1;
        y = j + 1;
    }
    Ok(
        json!({"added":added,"removed":removed,"truncated":added+removed>shown,"metadataChanged":old_meta!=new_meta,
        "lineEndingsChanged":before.contains("\r\n")!=after.contains("\r\n")||before.ends_with('\n')!=after.ends_with('\n'),
        "lineNumbers":"manifest-folded","hunks":groups}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> Value {
        serde_json::from_slice(include_bytes!("../tests/catalog.json")).unwrap()
    }
    #[test]
    fn review_by_id_and_nested_field() -> Result<()> {
        let before = data();
        let mut after = before.clone();
        after["entitlements"][0]["flags"]["paidArea"] = json!(false);
        after["entitlements"][0]["alternateOffers"][0]["name"] = json!("Different");
        after["entitlements"].as_array_mut().unwrap().reverse();
        let report = catalog(&before, false, &after, true)?;
        assert_eq!(report["modified"], 3);
        assert_eq!(report["changes"][0]["id"], "alt");
        assert_eq!(
            report["changes"][1]["changes"][0]["field"],
            "flags.paidArea"
        );
        assert_eq!(
            report["changes"][2]["changes"][1]["field"],
            "order.entitlements"
        );
        assert_eq!(catalog(&before, true, &before, true)?["changes"], json!([]));
        Ok(())
    }
    #[test]
    fn batch_is_atomic_with_alternates_and_no_silent_clamps() -> Result<()> {
        let v = data();
        let request = |ids, n| price_patch(&v, &json!({"ids":ids,"action":"adjust","amount":n}));
        let ops = request(json!(["alt", "kit", "pass"]), -100)?;
        let preview = preview(&v, false, &ops)?;
        assert_eq!(preview["modified"], 3);
        assert_eq!(preview["changes"][0]["changes"][0]["after"], 300);
        assert_eq!(preview["operations"][0]["parentId"], "pass");
        for invalid in [
            json!(["pass", "pass"]),
            json!(["pass", "missing"]),
            json!([]),
        ] {
            assert!(request(invalid, -50).is_err());
        }
        assert!(request(json!(["pass", "alt"]), -400).is_err());
        assert!(request(json!(["kit"]), 1).is_err());
        assert_eq!(v, data());
        Ok(())
    }
    #[test]
    fn diff_shows_code_and_flags_folded_metadata() -> Result<()> {
        let a="a\nb\nc\nx\ny\nz\n# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN\n# UEM_DATA A\n# UEFN_ENTITLEMENT_MANAGER_DATA_END";
        let b = a
            .replace("b\n", "b\nb2\n")
            .replace("y\n", "")
            .replace("DATA A", "DATA B");
        let delta = verse(a, &b)?;
        assert_eq!(delta["metadataChanged"], true);
        assert_eq!(delta["added"], 1);
        assert_eq!(delta["removed"], 1);
        assert_eq!(delta["hunks"][0]["lines"][0]["text"], "b2");
        assert_eq!(delta["hunks"][1]["lines"][0]["kind"], "-");
        assert_eq!(verse(a, a)?["hunks"], json!([]));
        let big = verse("", &"Repeat\n".repeat(2000))?;
        assert_eq!(big["added"], 2000);
        assert_eq!(big["truncated"], true);
        Ok(())
    }
}
