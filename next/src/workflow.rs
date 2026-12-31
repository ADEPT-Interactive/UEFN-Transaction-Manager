//! Offline Workflow Server response reader. No editor discovery or connection.
use crate::catalog::Result;
use serde_json::{json, Value};

pub(crate) fn length(header: &[u8]) -> Result<usize> {
    let mut lengths = std::str::from_utf8(header)?
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let raw = lengths.next().ok_or("missing content length")?.1.trim();
    if !raw.bytes().all(|b| b.is_ascii_digit()) || lengths.next().is_some() {
        return Err("invalid content length".into());
    }
    let size = raw.parse()?;
    if !(1..=10 * 1024 * 1024).contains(&size) {
        return Err("frame exceeds Workflow limits".into());
    }
    Ok(size)
}
fn collect(v: &Value, messages: &mut Vec<Value>) {
    if messages.len() >= 100 {
        return;
    }
    if let Some(m) = v["message"].as_str() {
        let mut row = json!({"message":m.chars().take(4096).collect::<String>()});
        for (key, alt) in [
            ("file", "path"),
            ("line", "line"),
            ("column", "column"),
            ("severity", "level"),
            ("code", "code"),
        ] {
            let val = v.get(key).unwrap_or(&v[alt]);
            if val.is_string() || val.is_number() {
                row[key] = val.clone();
            }
        }
        if !messages.contains(&row) {
            messages.push(row)
        }
    }
    if let Some(obj) = v.as_object() {
        for x in obj.values() {
            collect(x, messages)
        }
    }
    if let Some(arr) = v.as_array() {
        for x in arr {
            collect(x, messages)
        }
    }
}
pub fn report(mut input: &[u8]) -> Result<Value> {
    let mut diagnostics = Vec::new();
    let mut notifications = 0;
    while !input.is_empty() {
        let end = input
            .windows(4)
            .take(8192)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("missing frame header")?;
        let size = length(&input[..end])?;
        input = &input[end + 4..];
        if size > input.len() {
            return Err("invalid frame length".into());
        }
        let frame: Value = serde_json::from_slice(&input[..size])?;
        collect(&frame, &mut diagnostics);
        input = &input[size..];
        if frame["type"] == 2 && frame["command"] == "compileProject" {
            let errors = frame["result"]["numErrors"]
                .as_u64()
                .ok_or("missing compile error count")?;
            return Ok(
                json!({"clean":errors==0,"errors":errors,"warnings":frame["result"]["numWarnings"].as_u64(),
                "diagnostics":diagnostics,"notifications":notifications,"next":if errors==0 && frame["result"]["numWarnings"]==0 {"Build complete."} else if errors==0 {"Review warnings before syncing."} else {"Open the Verse Build Message Log and fix the first reported error."}}),
            );
        }
        notifications += 1;
    }
    Err(
        "no final compileProject response; verify the active editor project and Workflow listener"
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
    }
    #[test]
    fn requires_final_count() {
        for bad in ["{}", r#"{"type":2,"command":"compileProject","result":{}}"#] {
            assert!(report(frame(bad).as_bytes()).is_err());
        }
        assert!(report(b"Content-Length: 99\r\n\r\n{}").is_err());
    }
    #[test]
    fn distinguishes_errors_and_notifications() {
        for count in [0, 2] {
            let data = frame("実".escape_debug().to_string().as_str());
            assert!(report(data.as_bytes()).is_err());
            let stream = frame(r#"{"message":"実"}"#)
                + &frame(
                    &json!({"type":2,"command":"compileProject","result":{"numErrors":count}})
                        .to_string(),
                );
            let result = report(stream.as_bytes()).unwrap();
            assert_eq!(result["clean"], count == 0);
            assert_eq!(result["notifications"], 1);
            assert_eq!(result["diagnostics"][0]["message"], "実");
        }
    }
}
