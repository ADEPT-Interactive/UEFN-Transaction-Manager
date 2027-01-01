//! A test file carries explicit synthetic input and observations. Never serialize a
//! whole catalog, user identity, source path, proof, or editor capability into it.
use super::*;

pub const VERSION: &str = "utm.lab.checks.1";
pub const MAX_BYTES: usize = 512 * 1024;
pub const MAX_CASES: usize = 64;
const FIELDS_OUT: [&str; 15] = [
    "verseKey",
    "price",
    "pricing",
    "available",
    "reasons",
    "state",
    "buyOfferResult",
    "simulatedVBucks",
    "granted",
    "removed",
    "consumed",
    "inventory",
    "items",
    "comparison",
    "events",
];

pub fn empty() -> Value {
    json!({"format": VERSION, "checks":[]})
}

/// Only compare rows from the same set. A catalog with an existing problem
/// must not make a harmless preview look responsible for that problem.
pub fn transition(current: &Value, future: &Value) -> Result<Value> {
    let rows = |v: &Value| v["checks"].as_array().map(Vec::len);
    if rows(current).is_none() || rows(current) != rows(future) {
        return Err("Use the same checks before and after the edit.".into());
    }
    let mut transitions = Vec::new();
    let (mut affected, mut resolved) = (0, 0);
    for (index, (a, b)) in list(&current["checks"])
        .zip(list(&future["checks"]))
        .enumerate()
    {
        if a["index"] != index || ["index", "offerId", "label"].iter().any(|k| a[*k] != b[*k]) {
            return Err("These saved checks no longer align. Review again.".into());
        }
        let kind = match (a["status"] == "matched", b["status"] == "matched") {
            (true, true) => continue,
            (true, false) => {
                affected += 1;
                "introduced"
            }
            (false, true) => {
                resolved += 1;
                "resolved"
            }
            (false, false) if a == b => "existing",
            (false, false) => "revised",
        };
        // Keep the projection small. The report already includes each final
        // difference. Never echo player inputs, labels or full event histories.
        let mut fields = Vec::new();
        let mut values = Vec::new();
        for field in FIELDS_OUT {
            let before = list(&a["differences"]).find(|d| d["field"] == field);
            let after = list(&b["differences"]).find(|d| d["field"] == field);
            let Some(diff) = before.or(after) else {
                continue;
            };
            if let (Some(left), Some(right)) = (before, after) {
                if left["expected"] != right["expected"] {
                    return Err("The saved expectations changed. Review the proposal again.".into());
                }
            }
            if kind != "existing" && before == after && a["status"] == b["status"] {
                continue;
            }
            fields.push(field);
            if matches!(
                field,
                "price"
                    | "simulatedVBucks"
                    | "granted"
                    | "removed"
                    | "consumed"
                    | "available"
                    | "buyOfferResult"
            ) {
                let expected = &diff["expected"];
                let observed = |row: &Value, part: Option<&Value>| {
                    if row["status"] == "unavailable" {
                        Value::Null
                    } else {
                        part.map_or(expected, |v| &v["actual"]).clone()
                    }
                };
                values.push(json!({"field":field,"expected":expected,
                    "current":observed(a,before),"proposed":observed(b,after)}));
            }
        }
        transitions.push(
            json!({"index":index,"kind":kind,"from":a["status"],"to":b["status"],
            "fields":fields,"values":values}),
        );
    }
    Ok(
        json!({"newlyAffected":affected,"resolved":resolved,"transitions":transitions,
        "current":{"matched":current["matched"],"changed":current["changed"],"unavailable":current["unavailable"]}}),
    )
}

fn word(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
fn named(v: &Value) -> bool {
    v.as_str().is_some_and(word)
}
fn whole(v: &Value) -> bool {
    v.as_u64().is_some_and(|n| n <= LIMIT)
}
fn counts(v: &Value) -> bool {
    v.is_object() && obj(v).all(|(k, n)| word(k) && whole(n))
}
fn only(v: &Value, expected: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|o| o.len() == expected.len() && expected.iter().all(|k| o.contains_key(*k)))
}
fn event(v: &Value) -> bool {
    only(v, &["stage", "event", "id", "quantity"])
        && named(&v["stage"])
        && named(&v["event"])
        && named(&v["id"])
        && whole(&v["quantity"])
}
fn item(v: &Value) -> bool {
    only(
        v,
        &[
            "id",
            "verseKey",
            "quantity",
            "limit",
            "type",
            "autoConsume",
            "paidRandom",
            "odds",
        ],
    ) && named(&v["id"])
        && v["verseKey"].is_string()
        && whole(&v["quantity"])
        && whole(&v["limit"])
        && named(&v["type"])
        && v["autoConsume"].is_boolean()
        && v["paidRandom"].is_boolean()
        && v["odds"].is_string()
}
fn observation(v: &Value) -> bool {
    let comp = &v["comparison"];
    only(v, &FIELDS_OUT)
        && v["verseKey"].is_string()
        && (v["price"].is_null() || whole(&v["price"]))
        && named(&v["pricing"])
        && v["available"].is_boolean()
        && v["reasons"].is_array()
        && list(&v["reasons"]).all(named)
        && named(&v["state"])
        && (v["buyOfferResult"].is_null() || v["buyOfferResult"].is_boolean())
        && ["simulatedVBucks", "granted", "removed", "consumed"]
            .iter()
            .all(|k| whole(&v[*k]))
        && counts(&v["inventory"])
        && v["items"].is_array()
        && list(&v["items"]).all(item)
        && (comp.is_null()
            || (only(comp, &["standalone", "difference"])
                && whole(&comp["standalone"])
                && comp["difference"]
                    .as_i64()
                    .is_some_and(|n| n.unsigned_abs() <= LIMIT)))
        && v["events"].is_array()
        && list(&v["events"]).all(event)
}

// Validate the file independently of today's catalog. A retired listing, reduced
// capacity or missing storefront is a test that cannot run, not an invalid file.
fn input(s: &Value) -> bool {
    named(&s["offerId"])
        && obj(s).all(|(k, v)| match k.as_str() {
            "offerId" => named(v),
            "storefront" => v == "" || named(v),
            "delivery" => matches!(text(v), "store" | "direct"),
            "outcome" => matrix::OUTCOMES.contains(&text(v)),
            "inventory" => counts(v),
            "prices" => v.is_object() && obj(v).all(|(id, n)| word(id) && valid_price(n)),
            "quantities" => v.is_object() && obj(v).all(|(id, n)| word(id) && counts(n)),
            "country" => edit::COUNTRIES
                .split_ascii_whitespace()
                .any(|c| text(v) == c),
            "platform" => edit::PLATFORMS.contains(&text(v)),
            "age" => matches!(v.as_u64(), Some(0..=130)),
            _ => false,
        })
}
pub fn validate(suite: &Value, allow_empty: bool) -> Result<()> {
    if !only(suite, &["format", "checks"]) || suite["format"] != VERSION {
        return Err("Choose a UTM saved checks file.".into());
    }
    let entries = suite["checks"]
        .as_array()
        .ok_or("Expected an array of saved checks.")?;
    if entries.is_empty() && !allow_empty {
        return Err("Save a scenario before running checks.".into());
    }
    if entries.len() > MAX_CASES || serde_json::to_vec(suite)?.len() > MAX_BYTES {
        return Err("Use at most 64 checks and 512 KiB per test file.".into());
    }
    let mut seen = HashSet::new();
    for (i, case) in entries.iter().enumerate() {
        if !only(case, &["label", "scenario", "expected"])
            || !named(&case["label"])
            || !input(&case["scenario"])
            || !observation(&case["expected"])
        {
            return Err(format!(
                "Check {} has invalid fields, inputs or expectations.",
                i + 1
            )
            .into());
        }
        if !seen.insert(case["scenario"].to_string()) {
            return Err(format!("Check {} repeats an existing scenario. Use the existing check or change the inputs.",i+1).into());
        }
    }
    Ok(())
}
pub fn parse(file: &Value) -> Result<&Value> {
    // Accept the direct CLI/agent result as well as a standalone tests document.
    let suite = if file["format"] == FORMAT
        && file["environment"] == "local-simulation"
        && file["realTransactions"] == false
        && file["projectWrites"] == false
    {
        &file["suite"]
    } else {
        file
    };
    validate(suite, false)?;
    Ok(suite)
}

impl Index<'_> {
    fn observe(&self, scenario: &Value) -> Result<Value> {
        self.validate_actor(scenario)?;
        let t = self.simulate(scenario)?;
        let offer = &t["offer"];
        let key = |k: &str| text(&self.by_id[k].0["verseKey"]);
        // Ignore display copy. A changed public ID, grant, capacity, disclosure,
        // price, eligibility rule outcome or event order affects this comparison.
        let items: Vec<_> = list(&offer["items"])
            .map(|row| {
                json!({"id":row["id"],"verseKey":key(id(row)),"quantity":row["quantity"],
                   "limit":row["limit"],"type":row["type"],"autoConsume":row["autoConsume"],
                   "paidRandom":row["paidRandom"],"odds":text(&row["odds"])})
            })
            .collect();
        let result = json!({"verseKey":key(id(&t)),"price":offer["price"],"pricing":offer["pricing"],
            "available":offer["available"],"reasons":offer["reasons"],"comparison":offer["comparison"],
            "state":t["state"],"buyOfferResult":t["buyOfferResult"],"simulatedVBucks":t["simulatedVBucks"],
            "granted":t["granted"],"removed":t["removed"],"consumed":t["consumed"],
            "inventory":t["after"],"items":items,"events":t["events"]});
        if !observation(&result) {
            return Err("Repair invalid catalog fields before saving a test.".into());
        }
        Ok(result)
    }
    pub(super) fn record(&self, scenario: &Value) -> Result<Value> {
        let expected = self.observe(scenario)?;
        let name = text(&self.by_id[text(&scenario["offerId"])].0["name"]);
        let outcome = scenario
            .get("outcome")
            .and_then(Value::as_str)
            .unwrap_or("success");
        let mut suite = empty();
        suite["checks"] = json!([{"label":format!("{} · {outcome}",name.chars().take(50).collect::<String>()),
            "scenario":scenario,"expected":expected}]);
        validate(&suite, false)?;
        Ok(json!({"suite":suite}))
    }
    /// Build a portable suite from the current catalog and selected matrix
    /// coordinates. No expected values or traces come from the renderer.
    pub(super) fn record_matrix(&self, request: &Value) -> Result<Value> {
        if !request.is_object()
            || obj(request).any(|(k, _)| !matches!(k.as_str(), "scenario" | "cases"))
        {
            return Err("Choose matrix cases using offerId and case only.".into());
        }
        let cases = request["cases"]
            .as_array()
            .filter(|v| (1..=MAX_CASES).contains(&v.len()))
            .ok_or("Select between 1 and 64 matrix cases.")?;
        let blank = json!({});
        let player = request.get("scenario").unwrap_or(&blank);
        self.validate_actor(player)?;
        if ["storefront", "delivery", "outcome"]
            .iter()
            .any(|k| player.get(*k).is_some())
        {
            return Err(
                "The matrix exercises direct helpers. Omit storefront, delivery and outcome."
                    .into(),
            );
        }
        let mut seen = HashSet::new();
        for entry in cases {
            let id = text(&entry["offerId"]);
            let mode = text(&entry["case"]);
            if !only(entry, &["offerId", "case"])
                || !word(id)
                || !word(mode)
                || !seen.insert((id, mode))
            {
                return Err("Choose distinct matrix cells by offerId and case.".into());
            }
        }
        let matrix = self.matrix(player)?;
        let entries: std::collections::HashMap<_, _> = list(&matrix["cases"])
            .map(|r| ((text(&r["offerId"]), text(&r["case"])), r))
            .collect();
        let mut checks = Vec::with_capacity(cases.len());
        let mut bytes = 0usize;
        for (i, key) in cases.iter().enumerate() {
            let id = text(&key["offerId"]);
            let mode = text(&key["case"]);
            let cell = entries.get(&(id, mode)).ok_or_else(|| {
                format!(
                    "Case {} is not in this matrix. Run the matrix again.",
                    i + 1
                )
            })?;
            if cell["exercised"] != true || cell["passed"] != true {
                return Err(format!(
                    "Case {} did not pass. Review blocked or failed cases individually.",
                    i + 1
                )
                .into());
            }
            let mut recorded = self.record(&cell["scenario"])?["suite"]["checks"][0].take();
            let name = text(&self.by_id[id].0["name"]);
            let title = match mode {
                "success" => "Successful purchase",
                "cancel" => "Cancel prompt",
                "duplicate" => "Concurrent prompt",
                "restore" => "Restore ownership",
                "error" => "Request error",
                "missing_delta" => "Missing inventory change",
                "delta_first" => "Inventory changes first",
                "removed" => "External removal",
                "consume_failed" => "Consumption fails",
                "capacity" => "Inventory at capacity",
                _ => return Err("Unknown matrix case.".into()),
            };
            recorded["label"] = json!(format!(
                "{} · {title}",
                name.chars().take(50).collect::<String>()
            ));
            bytes += serde_json::to_vec(&recorded)?.len();
            if bytes > MAX_BYTES {
                return Err("Select a smaller group of cases. The limit is 512 KiB.".into());
            }
            checks.push(recorded);
        }
        let suite = json!({"format":VERSION,"checks":checks});
        validate(&suite, false)?;
        Ok(json!({"suite":suite,"recorded":cases.len()}))
    }
    pub(super) fn replay(&self, document: &Value) -> Result<Value> {
        let suite = parse(document)?;
        let mut checks = vec![];
        let (mut same, mut changed, mut unavailable) = (0, 0, 0);
        let mut total_bytes = 0usize;
        for (i, case) in list(&suite["checks"]).enumerate() {
            let s = &case["scenario"];
            let before = &case["expected"];
            let mut row =
                json!({"index":i,"label":case["label"],"offerId":s["offerId"],"differences":[]});
            match self.observe(s) {
                Err(e) => {
                    row["status"] = json!("unavailable");
                    row["reason"] = json!(e.to_string());
                    unavailable += 1;
                }
                Ok(actual) => {
                    let fields: Vec<_> = FIELDS_OUT
                        .iter()
                        .filter_map(|&key| {
                            let after = &actual[key];
                            (&before[key] != after)
                                .then(|| json!({"field":key,"expected":before[key],"actual":after}))
                        })
                        .collect();
                    row["status"] = if fields.is_empty() {
                        same += 1;
                        json!("matched")
                    } else {
                        changed += 1;
                        json!("changed")
                    };
                    row["differences"] = Value::Array(fields);
                }
            }
            total_bytes += serde_json::to_vec(&row)?.len();
            if total_bytes > 2 * 1024 * 1024 {
                return Err("Split the checks into smaller files to review all changes.".into());
            }
            checks.push(row)
        }
        Ok(
            json!({"ok":changed==0 && unavailable==0,"total":checks.len(),"matched":same,
            "changed":changed,"unavailable":unavailable,"checks":checks}),
        )
    }
}
