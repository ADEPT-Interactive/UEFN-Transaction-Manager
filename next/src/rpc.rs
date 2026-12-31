//! Envelope checks shared by the two local MCP transports. Payload schemas
//! and permissions stay with the tool that owns the operation.
use crate::Value;

pub const MAX_REQUEST: usize = 8 * 1024 * 1024;

pub fn protocol(requested: &Value) -> &'static str {
    match requested.as_str() {
        Some("2025-11-25") => "2025-11-25",
        Some("2025-03-26") => "2025-03-26",
        _ => "2025-06-18",
    }
}

pub fn request(value: &Value) -> bool {
    value["jsonrpc"] == "2.0"
        && value["method"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s != "internal.close")
        && value.get("id").is_none_or(|v| v.is_string() || v.is_i64() || v.is_u64())
        && value.get("params").is_none_or(Value::is_object)
        && value.get("result").is_none()
        && value.get("error").is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    #[test]
    fn notifications_and_integral_or_text_ids() {
        let mut rpc = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        assert!(request(&rpc));
        rpc["method"] = json!("tools/list");
        for id in [json!(0), json!(-1), json!("agent:2")] {
            rpc["id"] = id;
            assert!(request(&rpc));
        }
        for id in [json!(false), json!(null), json!(1.5), json!({}), json!([])] {
            rpc["id"] = id;
            assert!(!request(&rpc));
        }
        for v in [
            json!({"jsonrpc":"2.0","method":"internal.close"}),
            json!({"jsonrpc":"2.0","method":"tools/call","params":[]}),
            json!({"jsonrpc":"2.0","method":"tools/call","result":{}}),
            json!({"jsonrpc":"2.0","method":"tools/call","error":null}),
            json!({"id":1,"method":"tools/call"}),
            json!([]),
        ] {
            assert!(!request(&v));
        }
    }
}
