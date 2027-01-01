//! Local, project-specific regression checks. No project writes or agent filesystem access.
//! The previous set can be restored once. A changed on-disk head invalidates UI actions.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use utm_desktop::utm::{self, catalog::Result, edit::text, json, lab::saved, Value};
const LIMIT: usize = 2 * saved::MAX_BYTES + 4096;

struct MatrixReview {
    token: String,
    head: String,
    revision: String,
    suite: Value,
}

#[derive(Default)]
pub struct Bench {
    key: String,
    file: Option<PathBuf>,
    session: Option<Value>,
    pending: Option<(PathBuf, String, String, String)>,
    matrix: Option<MatrixReview>,
    sequence: u64,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn head(state: &Value) -> String {
    digest(state.to_string().as_bytes())
}
fn safe_dir(dir: &Path) -> Result<()> {
    if !dir.symlink_metadata()?.is_dir()
        || dir.canonicalize()?.ancestors().any(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("Content"))
        })
    {
        return Err("Use a folder outside project Content for saved checks.".into());
    }
    Ok(())
}
fn regular(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let m = path.symlink_metadata()?;
    if !m.is_file() || m.len() > limit as u64 {
        return Err("Use a regular, size-limited saved checks file.".into());
    }
    let bytes = utm::catalog::read(path)?;
    if bytes.len() > limit {
        return Err("This checks file is too large.".into());
    }
    Ok(bytes)
}
fn fresh(path: &Path, data: &[u8]) -> Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    let result = f.write_all(data).and_then(|()| f.sync_all());
    drop(f);
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}
fn json_path(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
    {
        return Err("Choose a JSON file for these checks.".into());
    }
    Ok(())
}
fn index(msg: &Value, len: usize) -> Result<usize> {
    let n = msg["index"]
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .filter(|n| *n < len);
    n.ok_or_else(|| "Select a current saved check.".into())
}
fn import(path: &Path, base: &Value) -> Result<(String, Value)> {
    json_path(path)?;
    let bytes = regular(path, saved::MAX_BYTES + 4096)?;
    let raw: Value =
        utm::parse_fields(std::str::from_utf8(&bytes)?.trim_start_matches('\u{feff}'))?;
    let checks = saved::parse(&raw)?;
    let mut merged = base.clone();
    merged["checks"]
        .as_array_mut()
        .ok_or("Missing current checks.")?
        .extend(utm::edit::list(&checks["checks"]).cloned());
    saved::validate(&merged, false)?;
    Ok((digest(&bytes), merged))
}
fn report(catalog: &Value, suite: &Value) -> Result<Value> {
    if suite["checks"].as_array().is_some_and(Vec::is_empty) {
        return Ok(
            json!({"ok":true,"total":0,"matched":0,"changed":0,"unavailable":0,"checks":[]}),
        );
    }
    utm::lab::run("check", catalog, suite)
}
impl Bench {
    pub fn open(root: &Path, source: Option<&Path>, target: &str, mode: &str) -> Self {
        let key = match source {
            Some(p) if mode != "snapshot" => {
                let mut b = p.as_os_str().as_encoded_bytes().to_vec();
                b.push(0);
                b.extend_from_slice(target.as_bytes());
                digest(&b)
            }
            None if mode == "example" => digest(b"utm-example-1"),
            _ => return Self::default(),
        };
        let file = Some(root.join("Checks").join(format!("{key}.json")));
        Self {
            key,
            file,
            ..Self::default()
        }
    }
    fn read(&self) -> Result<Value> {
        let blank = || json!({"format":"utm.local-checks.1","scope":self.key,"sequence":0,"suite":saved::empty(),"previous":null});
        let Some(path) = &self.file else {
            return Ok(self.session.clone().unwrap_or_else(blank));
        };
        let folder = path.parent().ok_or("Missing checks folder.")?;
        if !folder.try_exists()? {
            return Ok(blank());
        }
        safe_dir(folder)?;
        if !path.try_exists()? {
            if path.symlink_metadata().is_ok() {
                return Err("Check storage contains an unexpected link.".into());
            }
            return Ok(blank());
        }
        let s: Value = utm::parse_fields(std::str::from_utf8(&regular(path, LIMIT)?)?)?;
        if s["format"] != "utm.local-checks.1"
            || s["scope"] != self.key
            || !s
                .as_object()
                .is_some_and(|o| o.len() == 5 && o.contains_key("previous"))
            || s["sequence"].as_u64().is_none_or(|v| v == 0)
        {
            return Err(
                "The saved checks belong to another project or format. The file was preserved."
                    .into(),
            );
        }
        saved::validate(&s["suite"], true)?;
        if !s["previous"].is_null() {
            saved::validate(&s["previous"], true)?;
        }
        Ok(s)
    }
    fn write(&mut self, base: &Value, next: Value) -> Result<()> {
        let Some(file) = &self.file else {
            self.session = Some(next);
            return Ok(());
        };
        let folder = file.parent().ok_or("Missing checks folder.")?;
        if !folder.try_exists()? {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(folder)?;
            }
            #[cfg(not(unix))]
            fs::create_dir(folder)?;
        }
        safe_dir(folder)?;
        let lock = file.with_extension("lock");
        if lock.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err("Unexpected saved checks lock.".into());
        }
        let guard = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        guard
            .try_lock()
            .map_err(|_| "Another window is updating saved checks. Try again.")?;
        if self.read()? != *base {
            return Err("Saved checks changed. Refresh and review again.".into());
        }
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        let bytes = next.to_string().into_bytes();
        if bytes.len() > LIMIT {
            return Err("Split the saved checks into smaller files.".into());
        }
        fresh(&tmp, &bytes)?;
        if let Err(e) = fs::rename(&tmp, file) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }
    fn view(&self, state: &Value, result: Value) -> Value {
        json!({"head":head(state),"suite":state["suite"],"report":result,
            "canUndo":!state["previous"].is_null(),"sessionOnly":self.file.is_none()})
    }
    /// A compact advisory belongs to one reviewed pair of catalog + checks.
    /// Keep player inputs and expected event data out of change reports.
    fn summary(state: &Value, catalog: &Value, proposal: Option<&Value>) -> Result<Value> {
        let suite = &state["suite"];
        if suite["checks"].as_array().is_some_and(Vec::is_empty) {
            return Ok(Value::Null);
        }
        let current = report(catalog, suite)?;
        let future = proposal.map(|v| report(v, suite)).transpose()?;
        let result = future.as_ref().unwrap_or(&current);
        let mut summary = json!({"matched":result["matched"],"changed":result["changed"],
            "unavailable":result["unavailable"],"total":result["total"]});
        if future.is_some() {
            summary["projection"] = saved::transition(&current, result)?;
        }
        let mut failures = utm::edit::list(&result["checks"])
            .enumerate()
            .filter(|(i, r)| r["status"] != "matched"
                    || (future.is_some() && current["checks"][*i]["status"] != "matched"))
            .map(|(i, r)| {
                let fields: Vec<_> = utm::edit::list(&r["differences"])
                    .filter_map(|v| v["field"].as_str())
                    .collect();
                let price = utm::edit::list(&r["differences"])
                    .find(|d| d["field"]=="price" && d["expected"].is_u64() && d["actual"].is_u64())
                    .map(|d| json!([d["expected"], d["actual"]]));
                json!({"index":i,"label":r["label"],"fields":fields,"status":r["status"],"price":price,
                    "reason":r.get("reason"),"new":future.is_some()&&current["checks"][i]["status"]=="matched"})
            })
            .collect::<Vec<_>>();
        failures.sort_by_key(|x| x["new"] != true);
        // A preview is the only place to inspect the proposed edits. Keep
        // all affected and restored rows (at most MAX_CASES), even when the
        // first four changes are unrelated to the check a creator cares about.
        if future.is_none() {
            failures.truncate(4);
        }
        summary["examples"] = Value::Array(failures);
        Ok(summary)
    }
    pub fn annotate(
        &self,
        view: &mut Value,
        catalog: &Value,
        proposal: Option<&Value>,
    ) -> Option<String> {
        let unavailable = || json!({"incomplete":true});
        let state = match self.read() {
            Ok(state) => state,
            Err(_) => {
                view["checkImpact"] = unavailable();
                return None;
            }
        };
        let summary = Self::summary(&state, catalog, proposal).unwrap_or_else(|_| unavailable());
        if !summary.is_null() {
            view["checkImpact"] = summary;
        }
        Some(head(&state))
    }
    pub fn require_current(&self, reviewed: Option<&str>) -> Result<()> {
        if let Some(hash) = reviewed {
            if head(&self.read()?) != hash {
                return Err("Saved checks changed while this preview was open. Review the proposed changes again.".into());
            }
        }
        Ok(())
    }
    // A close or Back action retires only its own review. A delayed dismissal
    // must never cancel a newer proposal or trigger a disk read.
    pub fn dismiss_matrix(&mut self, token: &str) {
        if self.matrix.as_ref().is_some_and(|p| p.token == token) {
            self.matrix = None;
        }
    }
    /// Resolve coordinates again in Rust. Retain the exact proposed suite privately
    /// so an approval message cannot replace its expectations or selection.
    fn review_matrix(
        &mut self,
        catalog: &Value,
        revision: &str,
        current: String,
        suite: &Value,
        selection: &Value,
    ) -> Result<Value> {
        self.pending = None;
        self.matrix = None;
        let recorded = utm::lab::run("record_matrix", catalog, selection)?;
        let mut next = suite.clone();
        let items = next["checks"]
            .as_array_mut()
            .ok_or("Missing saved checks.")?;
        let before = items.len();
        let mut kept = 0;
        let mut additions = vec![];
        for check in utm::edit::list(&recorded["suite"]["checks"]) {
            // Existing entries remain intact, even if the latest draft would
            // change their expected price, inventory or event order.
            if items
                .iter()
                .any(|item| item["scenario"] == check["scenario"])
            {
                kept += 1;
                continue;
            }
            additions.push(check.clone());
            items.push(check.clone());
        }
        let total = items.len();
        if total > saved::MAX_CASES {
            return Err(format!("These {} new checks would bring the set to {total}. Choose up to {} new checks or remove older ones first.", additions.len(), saved::MAX_CASES-before).into());
        }
        saved::validate(&next, false)?;
        let mut result = json!({"review":null,"before":before,"total":total,"kept":kept,
            "additions":additions,"sessionOnly":self.file.is_none()});
        if !additions.is_empty() {
            // Verify the combined suite is also small enough to replay.
            report(catalog, &next)?;
            self.sequence = self
                .sequence
                .checked_add(1)
                .ok_or("Restart to review a new set of checks.")?;
            let token = head(&json!([self.sequence, revision, current, head(&next)]));
            result["review"] = json!(token);
            self.matrix = Some(MatrixReview {
                token,
                head: current,
                revision: revision.to_owned(),
                suite: next,
            });
        }
        Ok(result)
    }
    pub fn command(
        &mut self,
        catalog: &Value,
        revision: &str,
        msg: &Value,
        file: Option<&Path>,
    ) -> Result<Value> {
        let state = self.read()?;
        let suite = &state["suite"];
        let op = text(&msg["op"]);
        if op == "benchList" {
            return Ok(self.view(&state, report(catalog, suite)?));
        }
        let current = head(&state);
        if msg["head"] != current {
            self.matrix = None;
            return Err("Saved checks changed. Refresh and review again.".into());
        }
        if op == "benchExport" {
            saved::validate(suite, false)?;
            let p = file.ok_or("Choose an export location.")?;
            json_path(p)?;
            safe_dir(p.parent().ok_or("Missing export folder.")?)?;
            fresh(p, suite.to_string().as_bytes())?;
            return Ok(json!({"exported":true}));
        }
        if op == "benchMatrix" {
            return self.review_matrix(catalog, revision, current, suite, &msg["selection"]);
        }
        if op == "benchOpen" {
            self.matrix = None;
            self.pending = None;
            let p = file.ok_or("Choose a saved checks file.")?;
            let (sha, merged) = import(p, suite)?;
            let result = report(catalog, &merged)?;
            self.pending = Some((p.to_owned(), sha.clone(), current, revision.to_owned()));
            return Ok(
                json!({"review":sha,"report":result,"added":utm::edit::list(&merged["checks"]).count()-utm::edit::list(&suite["checks"]).count()}),
            );
        }
        if op != "benchChange" {
            return Err("Unknown checks action.".into());
        }
        let action = text(&msg["change"]);
        let mut next = suite.clone();
        let items = next["checks"]
            .as_array_mut()
            .ok_or("Missing saved checks.")?;
        match action {
            "add" | "accept" => {
                let replace = if action == "accept" {
                    Some(index(msg, items.len())?)
                } else {
                    None
                };
                let scenario = replace.map_or(&msg["scenario"], |i| &items[i]["scenario"]);
                let mut check =
                    utm::lab::run("record", catalog, scenario)?["suite"]["checks"][0].take();
                if let Some(i) = replace {
                    check["label"] = items[i]["label"].clone();
                    items[i] = check;
                } else {
                    check["label"] = json!(text(&msg["label"]).trim());
                    items.push(check);
                }
            }
            "remove" => {
                items.remove(index(msg, items.len())?);
            }
            "undo" if !state["previous"].is_null() => next = state["previous"].clone(),
            "matrix" => {
                let plan = self
                    .matrix
                    .take()
                    .ok_or("Review the selected cases first.")?;
                if msg["review"] != plan.token || plan.head != current || plan.revision != revision
                {
                    return Err(
                        "This review expired. Select cases again from the current matrix.".into(),
                    );
                }
                next = plan.suite;
            }
            "merge" => {
                let (path, expected, old, rev) =
                    self.pending.take().ok_or("Review a checks file first.")?;
                let (actual, new) = import(&path, suite)?;
                if rev != revision
                    || old != current
                    || expected != actual
                    || msg["review"] != expected
                {
                    return Err("The file or draft changed. Review the checks file again.".into());
                }
                next = new;
            }
            _ => return Err("Choose an available checks action.".into()),
        }
        saved::validate(&next, true)?;
        if next == *suite {
            return Err("No saved results changed.".into());
        }
        let mut updated = state.clone();
        updated["sequence"] = json!(state["sequence"]
            .as_u64()
            .and_then(|n| n.checked_add(1))
            .ok_or("Checks history limit reached.")?);
        updated["suite"] = next;
        updated["previous"] = if action == "undo" {
            Value::Null
        } else {
            suite.clone()
        };
        let result = report(catalog, &updated["suite"])?;
        let view = self.view(&updated, result);
        self.write(&state, updated)?;
        self.pending = None;
        self.matrix = None;
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temporary(PathBuf);
    impl Temporary {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "utm-checks-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn data() -> Value {
        utm::parse_fields(include_str!("../../tests/catalog.json")).unwrap()
    }
    fn list(b: &mut Bench, v: &Value) -> Value {
        b.command(v, "a", &json!({"op":"benchList"}), None).unwrap()
    }
    fn add(v: &Value) -> Value {
        json!({"op":"benchChange","head":v["head"],"change":"add","scenario":{"offerId":"pass","outcome":"cancel","delivery":"direct"},"label":"Ticket canceled"})
    }
    fn selection(book: &Value) -> Value {
        json!({"op":"benchMatrix","head":book["head"],"selection":{"scenario":{"age":18,"country":"CA","platform":"Windows"},
            "cases":[{"offerId":"pass","case":"cancel"},{"offerId":"box","case":"success"}]}})
    }
    fn accept_matrix(book: &Value, plan: &Value) -> Value {
        json!({"op":"benchChange","change":"matrix","head":book["head"],"review":plan["review"]})
    }
    #[test]
    fn matrix_review_binds_atomic_add_to_session_revision_and_book() -> Result<()> {
        let root = Temporary::new();
        let path = root.0.join("catalog.json");
        let catalog = data();
        fs::write(&path, catalog.to_string())?;
        let open = || Bench::open(&root.0, Some(&path), "Shop.verse", "catalog");
        let mut b = open();
        let old = list(&mut b, &catalog);
        let plan = selection(&old);
        let preview = b.command(&catalog, "a", &plan, None)?;
        assert_eq!(preview["total"], 2);
        assert_eq!(preview["kept"], 0);
        assert_eq!(preview["sessionOnly"], false);
        assert_eq!(preview["additions"][0]["expected"]["simulatedVBucks"], 0);
        assert!(!b.file.as_ref().unwrap().exists());
        let approve = accept_matrix(&old, &preview);
        assert!(open().command(&catalog, "a", &approve, None).is_err());
        assert!(b.command(&catalog, "b", &approve, None).is_err());
        assert!(b.command(&catalog, "a", &approve, None).is_err());
        let newer = b.command(&catalog, "a", &plan, None)?;
        assert_ne!(preview["review"], newer["review"]);
        assert!(b.command(&catalog, "a", &approve, None).is_err());
        let preview = b.command(&catalog, "a", &plan, None)?;
        let mut approve = accept_matrix(&old, &preview);
        approve["selection"] = json!({"cases":[]});
        approve["expected"] = json!({"price":777});
        let actual = b.command(&catalog, "a", &approve, None)?;
        assert_eq!(actual["report"]["matched"], 2);
        assert_ne!(actual["suite"]["checks"][1]["expected"]["price"], 777);
        assert_eq!(list(&mut open(), &catalog), actual);
        assert!(b.command(&catalog, "a", &approve, None).is_err());
        let mut other = open();
        let mut new_selection = selection(&actual);
        new_selection["selection"]["cases"][0]["case"] = json!("restore");
        let more = other.command(&catalog, "a", &new_selection, None)?;
        let undo = json!({"op":"benchChange","head":actual["head"],"change":"undo"});
        assert_eq!(
            b.command(&catalog, "a", &undo, None)?["suite"],
            old["suite"]
        );
        assert!(other
            .command(&catalog, "a", &accept_matrix(&actual, &more), None)
            .is_err());
        assert_eq!(list(&mut open(), &catalog)["report"]["total"], 0);
        assert_eq!(fs::read_to_string(&path)?, catalog.to_string());
        Ok(())
    }
    #[test]
    fn matrix_back_and_cancel_only_retire_the_visible_review() -> Result<()> {
        let mut b = Bench::default();
        let catalog = data();
        let before = list(&mut b, &catalog);
        let msg = selection(&before);
        let earlier = b.command(&catalog, "a", &msg, None)?;
        b.dismiss_matrix(text(&earlier["review"]));
        assert!(b
            .command(&catalog, "a", &accept_matrix(&before, &earlier), None)
            .is_err());
        assert_eq!(list(&mut b, &catalog), before);
        let later = b.command(&catalog, "a", &msg, None)?;
        b.dismiss_matrix(text(&earlier["review"]));
        let result = b.command(&catalog, "a", &accept_matrix(&before, &later), None)?;
        assert_eq!(result["report"]["matched"], 2);
        Ok(())
    }
    #[test]
    fn adding_matrix_cases_does_not_accept_a_price_regression() -> Result<()> {
        let mut catalog = data();
        let mut b = Bench::default();
        let old = list(&mut b, &catalog);
        let plan = b.command(&catalog, "a", &selection(&old), None)?;
        assert_eq!(plan["sessionOnly"], true);
        let saved = b.command(&catalog, "a", &accept_matrix(&old, &plan), None)?;
        catalog["entitlements"][1]["priceVBucks"] = json!(450);
        let duplicate = b.command(&catalog, "b", &selection(&saved), None)?;
        assert_eq!(duplicate["kept"], 2);
        assert!(duplicate["review"].is_null());
        assert!(b
            .command(&catalog, "b", &accept_matrix(&saved, &duplicate), None)
            .is_err());
        let mut expanded = selection(&saved);
        expanded["selection"]["cases"][0]["case"] = json!("restore");
        let preview = b.command(&catalog, "b", &expanded, None)?;
        assert_eq!(preview["kept"], 1);
        assert_eq!(preview["total"], 3);
        let after = b.command(&catalog, "b", &accept_matrix(&saved, &preview), None)?;
        assert_eq!(after["report"]["changed"], 1);
        assert_eq!(after["suite"]["checks"][1], saved["suite"]["checks"][1]);
        let back = b.command(
            &catalog,
            "b",
            &json!({"op":"benchChange","head":after["head"],"change":"undo"}),
            None,
        )?;
        assert_eq!(back["suite"], saved["suite"]);
        assert_eq!(back["report"]["changed"], 1);
        Ok(())
    }
    #[test]
    fn preview_lists_every_issue_and_restored_check_before_apply() -> Result<()> {
        let catalog = data();
        let mut checks = Vec::new();
        for age in 18..18 + saved::MAX_CASES {
            let s = json!({"offerId":"pass","outcome":"cancel","delivery":"direct","age":age});
            let mut case = utm::lab::run("record", &catalog, &s)?["suite"]["checks"][0].take();
            case["label"] = json!(format!("Variant {}", age - 17));
            if age == 18 {
                case["expected"]["price"] = json!(700);
            }
            checks.push(case);
        }
        let state = json!({"suite":{"format":saved::VERSION,"checks":checks}});
        let mut next = catalog.clone();
        next["entitlements"][0]["priceVBucks"] = json!(700);
        let result = Bench::summary(&state, &catalog, Some(&next))?;
        let rows = result["examples"].as_array().unwrap();
        assert_eq!(rows.len(), saved::MAX_CASES);
        assert_eq!(rows[0]["index"], 1);
        assert_eq!(rows[62]["label"], "Variant 64");
        assert_eq!(rows[63]["index"], 0);
        assert_eq!(result["projection"]["resolved"], 1);
        assert_eq!(result["projection"]["newlyAffected"], 63);
        assert_eq!(result["projection"]["transitions"][0]["kind"], "resolved");
        assert_eq!(
            result["projection"]["transitions"][63]["kind"],
            "introduced"
        );
        for key in ["age", "scenario", "inventory", "events", "player"] {
            assert!(!result.to_string().contains(&format!("\"{key}\":")));
        }
        assert_eq!(catalog, data());
        assert_eq!(
            Bench::summary(&state, &next, None)?["examples"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        Ok(())
    }
    #[test]
    fn cases_survive_restart_without_crossing_project_boundaries() -> Result<()> {
        let root = Temporary::new();
        let path = root.0.join("shop.json");
        let mut catalog = data();
        let original = catalog.to_string().into_bytes();
        fs::write(&path, &original)?;
        let open = || Bench::open(&root.0, Some(&path), "Main.verse", "catalog");
        let mut first = open();
        let mut other = open();
        let old = list(&mut first, &catalog);
        let msg = add(&old);
        let created = first.command(&catalog, "a", &msg, None)?;
        assert_eq!(created["report"]["matched"], 1);
        assert!(other.command(&catalog, "a", &msg, None).is_err());
        drop(first);
        let mut reopened = open();
        assert_eq!(list(&mut reopened, &catalog), created);
        let mut isolated = Bench::open(&root.0, Some(&path), "Another.verse", "catalog");
        assert_eq!(list(&mut isolated, &catalog)["report"]["total"], 0);
        catalog["entitlements"][0]["priceVBucks"] = json!(750);
        let r = list(&mut reopened, &catalog);
        assert_eq!(r["report"]["changed"], 1);
        let accept = json!({"op":"benchChange","head":r["head"],"change":"accept","index":0});
        let next = reopened.command(&catalog, "b", &accept, None)?;
        assert_eq!(next["report"]["matched"], 1);
        let undo = json!({"op":"benchChange","head":next["head"],"change":"undo"});
        let reverted = reopened.command(&catalog, "b", &undo, None)?;
        assert_eq!(reverted["report"]["changed"], 1);
        assert_eq!(reverted["canUndo"], false);
        assert_ne!(reverted["head"], r["head"]);
        assert!(other.command(&catalog, "b", &accept, None).is_err());
        assert_eq!(fs::read(path)?, original);
        Ok(())
    }
    #[test]
    fn import_requires_the_reviewed_file_and_revision_and_preserves_damaged_data() -> Result<()> {
        let root = Temporary::new();
        let catalog = data();
        let mut scratch = Bench::default();
        let original = list(&mut scratch, &catalog);
        assert_eq!(original["sessionOnly"], true);
        let r = scratch.command(&catalog, "1", &add(&original), None)?;
        let export = json!({"op":"benchExport","head":r["head"]});
        let target = root.0.join("cases.json");
        scratch.command(&catalog, "1", &export, Some(&target))?;
        assert!(scratch
            .command(&catalog, "1", &export, Some(&target))
            .is_err());
        let bytes = fs::read(&target)?;
        assert_eq!(utm::parse_fields(std::str::from_utf8(&bytes)?)?, r["suite"]);
        let content = root.0.join("Content");
        fs::create_dir(&content)?;
        assert!(scratch
            .command(&catalog, "1", &export, Some(&content.join("test.json")))
            .is_err());
        let mut b = Bench::open(&root.0, None, "", "example");
        let original = list(&mut b, &catalog);
        let review = json!({"op":"benchOpen","head":original["head"]});
        let plan = b.command(&catalog, "1", &review, Some(&target))?;
        let merge = json!({"op":"benchChange","change":"merge","head":original["head"],"review":plan["review"]});
        assert_eq!(original, list(&mut b, &catalog));
        fs::write(&target, [bytes.as_slice(), b" "].concat())?;
        assert!(b.command(&catalog, "1", &merge, None).is_err());
        fs::write(&target, &bytes)?;
        b.command(&catalog, "1", &review, Some(&target))?;
        assert!(b.command(&catalog, "2", &merge, None).is_err());
        assert_eq!(original, list(&mut b, &catalog));
        b.command(&catalog, "1", &review, Some(&target))?;
        let added = b.command(&catalog, "1", &merge, None)?;
        assert_eq!(added["report"]["matched"], 1);
        assert!(b.command(&catalog, "1", &merge, None).is_err());
        let removed = b.command(
            &catalog,
            "1",
            &json!({"op":"benchChange","change":"remove","index":0,"head":added["head"]}),
            None,
        )?;
        assert_eq!(removed["report"]["total"], 0);
        let store = b.file.clone().unwrap();
        fs::write(&store, b"not a checks file")?;
        assert!(b.command(&catalog, "1", &add(&removed), None).is_err());
        assert_eq!(fs::read(store)?, b"not a checks file");
        assert_eq!(fs::read(target)?, bytes);
        Ok(())
    }
}
