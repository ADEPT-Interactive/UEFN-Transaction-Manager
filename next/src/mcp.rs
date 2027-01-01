use crate::catalog::{inspect, read, Result};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
};

#[derive(Default)]
struct Session<'a> {
    output: Option<&'a Path>,
    proposal: Option<(Vec<u8>, Value, u64)>,
    counter: u64,
}
impl Session<'_> {
    fn save(&mut self, path: &Path, proposal: u64) -> Result<Value> {
        let dest = self
            .output
            .ok_or("start with --export NEW.json to enable draft export")?;
        let (original, catalog, id) = self
            .proposal
            .as_ref()
            .ok_or("preview a valid patch first")?;
        if *id != proposal || &read(path)? != original {
            return Err("stale proposal or changed catalog, preview again".into());
        }
        let bytes = serde_json::to_vec(catalog)?;
        if bytes.len() as u64 > crate::catalog::LIMIT {
            return Err("export exceeds catalog limit".into());
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(dest)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        if read(dest)? != bytes {
            return Err("export verification failed".into());
        }
        self.proposal = None;
        Ok(json!({"saved":true,"sourceModified":false,"bytes":bytes.len()}))
    }
}
fn dispatch(request: &Value, path: &Path, session: &mut Session) -> Value {
    let id = &request["id"];
    let error = |code: i32, message: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
    let result = match request["method"].as_str() {
        Some("initialize") => json!({"protocolVersion":utm::rpc::protocol(&request["params"]["protocolVersion"]),"capabilities":{"tools":{}},
            "serverInfo":{"name":"utm-offline","version":env!("CARGO_PKG_VERSION")}}),
        Some("ping") => json!({}),
        Some("tools/list") => {
            let mut tools = json!({"tools":[
                {"name":"utm_context","description":"Inspect source format, capabilities and local validation status.","inputSchema":{"type":"object","additionalProperties":false}},
                {"name":"describe_integration_contract","description":"Read generated Verse symbols, signatures and callbacks.","inputSchema":{"type":"object","properties":{"storefrontBinding":{"type":"boolean"}},"additionalProperties":false}},
                {"name":"utm_generate","description":"Generate managed Verse. Inherits the selected source's storefront binding unless explicitly overridden.","inputSchema":{"type":"object","properties":{"storefrontBinding":{"type":"boolean"}},"additionalProperties":false}},
                {"name":"utm_validate","description":"Validate catalog fields and references","inputSchema":{"type":"object","additionalProperties":false}},
                {"name":"utm_verse_preview","description":"Preview catalog Verse modules only","inputSchema":{"type":"object","additionalProperties":false}},
                {"name":"utm_patch_preview","description":"Preview atomic create, update, delete or set operations. Does not save.","inputSchema":{"type":"object","required":["operations"],"properties":{"operations":{"type":"array","minItems":1,"maxItems":256,"items":{"type":"object","required":["op","group"],"properties":{"op":{"enum":["create","update","delete","set"]},"group":{"enum":["entitlements","alternateOffers","bundles","focused","allOffers"]},"parentId":{"type":"string"},"id":{"type":"string"},"value":{}}}}},"additionalProperties":false}},
                {"name":"utm_inspect","description":"Screen catalog identities in the selected file","inputSchema":{"type":"object","additionalProperties":false}},
                {"name":"utm_snapshot","description":"Read the selected managed manifest","inputSchema":{"type":"object","additionalProperties":false}}
            ]});
            tools["tools"]
                .as_array_mut()
                .unwrap()
                .push(utm::lab::tool());
            tools["tools"].as_array_mut().unwrap().push(utm::templates::tool());
            tools["tools"]
                .as_array_mut()
                .unwrap()
                .push(utm::doctor::tool());
            if session.output.is_some() {
                tools["tools"].as_array_mut().unwrap().push(json!({"name":"utm_export_proposal","description":"Write the last preview once to the operator-selected new JSON file. Reject changed source.","inputSchema":{"type":"object","additionalProperties":false,"required":["proposal"],"properties":{"proposal":{"type":"integer","minimum":1}}}}));
            }
            tools
        }
        Some("tools/call") => {
            let params = &request["params"];
            let name = params["name"].as_str().unwrap_or("");
            let empty = json!({});
            let args = params.get("arguments").unwrap_or(&empty);
            if name == "utm_export_proposal" && session.output.is_some() {
                if !args.as_object().is_some_and(|v| {
                    v.len() == 1 && args["proposal"].as_u64().is_some_and(|p| p > 0)
                }) {
                    return error(-32602, "Expected proposal");
                }
            } else if matches!(name, "utm_generate" | "describe_integration_contract")
                && args.get("storefrontBinding").is_some()
            {
                if !args["storefrontBinding"].is_boolean() || args.as_object().unwrap().len() != 1 {
                    return error(-32602, "Expected boolean storefrontBinding");
                }
            } else if name=="utm_templates" {
                if !args.is_object(){return error(-32602,"Expected template options");}
            } else if name == "utm_lab" {
                if !args.is_object() {
                    return error(-32602, "Expected action and optional scenario");
                }
            } else if name == "utm_patch_preview" {
                session.proposal = None;
                if !args
                    .as_object()
                    .is_some_and(|a| a.len() == 1 && a.contains_key("operations"))
                {
                    return error(-32602, "Expected operations");
                }
            } else if params
                .get("arguments")
                .is_some_and(|a| !a.as_object().is_some_and(|o| o.is_empty()))
            {
                return error(-32602, "No arguments accepted");
            }
            if !matches!(
                name,
                "utm_snapshot"
                    | "utm_context"
                    | "utm_lab"
                    | "utm_templates"
                    | "utm_diagnostics"
                    | "utm_export_proposal"
                    | "utm_inspect"
                    | "describe_integration_contract"
                    | "utm_generate"
                    | "utm_validate"
                    | "utm_verse_preview"
                    | "utm_patch_preview"
            ) {
                return error(-32602, "Unknown tool");
            }
            let output = if name == "utm_export_proposal" {
                session.save(path, args["proposal"].as_u64().unwrap_or(0))
            } else {
                read(path)
                .and_then(|data| {let doc=match name{
                    "utm_templates"|"utm_generate"|"describe_integration_contract"|"utm_verse_preview"=>utm::preset::authoring(&data)?,
                    _=>utm::preset::input(&data)?
                };let v=doc.data;match name {
                    "utm_context"=>Ok(json!({"schemaVersion":v["schemaVersion"],"connected":false,"targetVerseFileName":doc.target,"storefrontBinding":doc.binding,"projectWrites":false,"draftExport":session.output.is_some(),"validation":crate::edit::validate(&v)})),
                    "utm_snapshot" => Ok(v),
                    "utm_lab" => utm::lab::call_with_binding(&v,doc.binding,args),
                    "utm_templates" => utm::templates::call(&v,doc.binding,args),
                    "utm_diagnostics"=>Ok(utm::doctor::report(Some(&v))),
                    "utm_inspect" => Ok(inspect(&v)),
                    "describe_integration_contract"|"utm_generate"=>{
                        let (target,existing)=(doc.target.as_str(),doc.binding);
                        let binding=args["storefrontBinding"].as_bool().unwrap_or(existing);
                        if name=="utm_generate"{crate::verse::generate_for(&v,binding,target)}else{crate::verse::integration_for(&v,binding,target)}
                    },
                    "utm_validate" => Ok(crate::edit::validate(&v)),
                    "utm_verse_preview" => crate::verse::preview(&v),
                    _ => {let mut result=utm::review::patch(&v, &args["operations"])?;
                    if session.output.is_some()&&result["catalog"].is_object(){
                        session.counter+=1;
                        let mut export=result["catalog"].clone();
                        if doc.portable.is_object()||doc.binding||doc.target!=utm::verse::DEFAULT_FILE{
                            let mut cfg=export["generatedModuleConfiguration"].clone();
                            cfg["targetVerseFileName"]=json!(doc.target);
                            cfg["generateStorefrontBinding"]=json!(doc.binding);
                            for k in ["autoBackup","enableVerseWorkflowServer"]{
                                if let Some(v)=doc.portable["config"][k].as_bool(){cfg[k]=json!(v)}
                            }
                            export["config"]=cfg;
                        }
                        session.proposal=Some((data,export,session.counter));
                        result["proposal"]=json!(session.counter);
                    }
                    Ok(result)},
                }})
            };
            let failed = output.is_err();
            let value = output.unwrap_or_else(|e| json!({"error":e.to_string()}));
            json!({"structuredContent":value,"content":[{"type":"text","text":value.to_string()}],"isError":failed})
        }
        _ => return error(-32601, "Method not found"),
    };
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

pub fn serve(path: &Path, output: Option<&Path>) -> Result<()> {
    if let Some(dest) = output {
        if dest.try_exists()?
            || !dest
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        {
            return Err("choose a new JSON file".into());
        }
    }
    let mut session = Session {
        output,
        ..Session::default()
    };
    let path = path.canonicalize()?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    while let Some(frame) = read_frame(&mut input, utm::rpc::MAX_REQUEST)? {
        let reply = match frame {
            Frame::TooLarge => invalid(-32600, "Request exceeds 8 MiB"),
            Frame::Data(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Err(_) => invalid(-32700, "Parse error"),
                Ok(req) if !utm::rpc::request(&req) => invalid(-32600, "Invalid Request"),
                Ok(req) if req.get("id").is_none() => continue,
                Ok(req) => dispatch(&req, &path, &mut session),
            },
        };
        writeln!(output, "{reply}")?;
        output.flush()?;
    }
    Ok(())
}

fn invalid(code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":null,"error":{"code":code,"message":message}})
}

#[derive(Debug, PartialEq)]
enum Frame {
    TooLarge,
    Data(Vec<u8>),
}

// Limit the allocation before parsing and drain precisely one bad frame. Keep
// the next request intact even when the reader already buffered its bytes.
fn read_frame(reader: &mut impl BufRead, limit: usize) -> io::Result<Option<Frame>> {
    let mut data = Vec::new();
    if reader.by_ref().take(limit as u64 + 2).read_until(b'\n', &mut data)? == 0 {
        return Ok(None);
    }
    if data.last() == Some(&b'\n') {
        data.pop();
        if data.last() == Some(&b'\r') {
            data.pop();
        }
    } else if data.len() > limit {
        reader.skip_until(b'\n')?;
    }
    Ok(Some(if data.len() > limit { Frame::TooLarge } else { Frame::Data(data) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_limit_includes_payload_only_and_resumes_at_next_request() -> io::Result<()> {
        let mut stream = io::BufReader::with_capacity(2, &b"1234\n5678\r\nabcde\nabcdefg\r\nlast"[..]);
        for expected in [
            Frame::Data(b"1234".to_vec()),
            Frame::Data(b"5678".to_vec()),
            Frame::TooLarge,
            Frame::TooLarge,
            Frame::Data(b"last".to_vec()),
        ] {
            assert_eq!(read_frame(&mut stream, 4)?, Some(expected));
        }
        assert_eq!(read_frame(&mut stream, 4)?, None);
        Ok(())
    }
}
