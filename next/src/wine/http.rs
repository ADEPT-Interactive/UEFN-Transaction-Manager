//! Focus-free Epic MCP requests for Wine. libcurl handles HTTP framing and
//! session header extraction. No shell, redirects, proxies, user curl config,
//! temp request files, or content in the command line.
use crate::{catalog::Result, json, Value};
use std::{
    io::{Read, Write},
    net::SocketAddrV4,
    process::{Command, Stdio},
};

const MAX_RESPONSE: u64 = 2 * 1024 * 1024;
const PROTOCOL: &str = "2025-11-25";

struct Local {
    addr: SocketAddrV4,
    session: String,
}
impl Local {
    fn post(&mut self, id: u32, method: &str, params: Value) -> Result<Value> {
        if !self.addr.ip().is_loopback() {
            return Err("Unexpected editor endpoint".into());
        }
        let mut req = json!({"jsonrpc":"2.0","method":method,"params":params});
        if id != 0 {
            req["id"] = json!(id)
        }
        let body = req.to_string();
        if body.len() > 1024 * 1024 {
            return Err("Epic request exceeds 1 MiB. Verify a smaller set of textures.".into());
        }
        // -K - is curl's stdin-only config. JSON string quoting escapes all user
        // quotes, newlines and backslashes inside one data-binary argument.
        let mut config = format!("data-binary = {}\n", json!(body));
        if !self.session.is_empty() {
            config += &format!(
                "header = {}\n",
                json!(format!("Mcp-Session-Id: {}", self.session))
            );
        }
        #[cfg(target_os = "linux")]
        let curl = std::path::PathBuf::from("/usr/bin/curl");
        #[cfg(all(windows, test))]
        let curl =
            std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?)
                .join("System32/curl.exe");
        let mut cmd = Command::new(curl);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        #[cfg(target_os = "linux")]
        cmd.env_clear().env("LC_ALL", "C");
        let mut child = cmd
            .args([
                "--disable",
                "--silent",
                "--fail",
                "--proto",
                "=http",
                "--noproxy",
                "*",
                "--http1.1",
                "--max-redirs",
                "0",
                "--connect-timeout",
                "2",
                "--max-time",
                "18",
                "--max-filesize",
                "2097152",
                "--header",
                "Content-Type: application/json",
                "--header",
                "Accept: application/json, text/event-stream",
                "--header",
                &format!("MCP-Protocol-Version: {PROTOCOL}"),
                "--write-out",
                "\n%{response_code}:%header{mcp-session-id}",
                "--url",
                &format!("http://{}/mcp", self.addr),
                "--config",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| {
                "Cannot start system curl. Wine texture checks require /usr/bin/curl 7.84 or later."
            })?;
        let mut output = Vec::new();
        let stream = (|| -> Result<()> {
            child
                .stdin
                .take()
                .ok_or("Missing request input")?
                .write_all(config.as_bytes())?;
            child
                .stdout
                .take()
                .ok_or("Missing response")?
                .take(MAX_RESPONSE + 1)
                .read_to_end(&mut output)?;
            if output.len() as u64 > MAX_RESPONSE {
                return Err("Editor response too large".into());
            }
            Ok(())
        })();
        if stream.is_err() {
            let _ = child.kill();
        }
        let status = child.wait()?;
        stream?;
        if !status.success() {
            return Err(
                "Epic MCP request failed. Check editor state and Content before retrying.".into(),
            );
        }
        self.decode(&output, id)
    }
    fn decode(&mut self, output: &[u8], id: u32) -> Result<Value> {
        let (body, footer) = std::str::from_utf8(output)?
            .rsplit_once('\n')
            .ok_or("Missing HTTP status")?;
        let (status, session) = footer.split_once(':').ok_or("Missing response metadata")?;
        if !matches!(status, "200" | "202" | "204") || (id != 0 && status != "200") {
            return Err("Epic MCP did not accept the request.".into());
        }
        if !session.is_empty() {
            if session.len() > 512
                || !session.bytes().all(|b| b.is_ascii_graphic())
                || (id != 1 && session != self.session)
            {
                return Err("Unexpected Epic MCP session".into());
            }
            self.session = session.into();
        }
        if id == 0 {
            return Ok(Value::Null);
        }
        let msg: Value =
            serde_json::from_str(body).map_err(|_| "Expected a JSON response from Epic MCP.")?;
        if msg["jsonrpc"] != "2.0"
            || msg["id"] != id
            || msg.get("error").is_some()
            || !msg["result"].is_object()
            || msg["result"]["isError"] == true
        {
            return Err(
                "Epic MCP rejected the request. Confirm Python scripting and editor permissions."
                    .into(),
            );
        }
        Ok(msg["result"].clone())
    }
}
fn script(job: &Value) -> Value {
    let source = format!(
        "import json\njob=json.loads({})\n{}",
        json!(job.to_string()),
        include_str!("../texture.py")
    );
    json!({"name":"call_tool","arguments":{"toolset_name":"editor_toolset.toolsets.python_scripting.PythonScriptingTools",
        "tool_name":"execute_python","arguments":{"script":{"language":"Python","content": source}}}})
}

/// The Linux PID must own both listeners. A read-only script then identifies
/// the Windows PID inside Wine. Both identities and the exact project are
/// required before the actual texture request on the same MCP session.
pub(super) fn exchange(
    addr: SocketAddrV4,
    mut job: Value,
    mut observe: impl FnMut() -> Result<()>,
) -> Result<()> {
    let mut client = Local {
        addr,
        session: String::new(),
    };
    observe()?;
    let init=client.post(1,"initialize",json!({"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"utm","version":"5"}}))?;
    if init["protocolVersion"] != PROTOCOL {
        return Err("Unexpected Epic MCP protocol version.".into());
    }
    observe()?;
    client.post(0, "notifications/initialized", json!({}))?;
    observe()?;
    let probe = json!({"mount":job["mount"],"project":job["project"],"check":[],"wineProbe":true});
    let resp = client.post(2, "tools/call", script(&probe))?;
    let windows_pid = crate::edit::text(&resp["structuredContent"]["returnValue"])
        .trim()
        .strip_prefix("VERIFIED:")
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|p| *p > 0)
        .ok_or("EDITOR_PROJECT_MISMATCH")?;
    observe()?;
    job["pid"] = json!(windows_pid);
    let answer = client.post(3, "tools/call", script(&job))?;
    observe().map_err(|_| "Editor changed during the request. Check Content before retrying.")?;
    crate::native::texture_result(
        &job,
        crate::edit::text(&answer["structuredContent"]["returnValue"]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::{Ipv4Addr, TcpListener},
        time::Duration,
    };
    fn serve(port: TcpListener, count: usize, mismatch: bool) {
        port.set_nonblocking(true).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        for index in 0..count {
            let mut socket = loop {
                if let Ok((socket, _)) = port.accept() {
                    break socket;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "missing request {index}"
                );
                std::thread::sleep(Duration::from_millis(5));
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut header = String::new();
            while !header.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut header).unwrap(), 0)
            }
            assert!(header.starts_with("POST /mcp HTTP/1.1"));
            assert_eq!(header.contains("Mcp-Session-Id: test-session"), index > 0);
            let n = header
                .lines()
                .find_map(|s| s.strip_prefix("Content-Length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let mut body = vec![0; n];
            reader.read_exact(&mut body).unwrap();
            let msg: Value = serde_json::from_slice(&body).unwrap();
            let (status, text) = match index {
                0 => {
                    assert_eq!(msg["method"], "initialize");
                    (
                        "200 OK",
                        json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":PROTOCOL}})
                            .to_string(),
                    )
                }
                1 => {
                    assert_eq!(msg["method"], "notifications/initialized");
                    assert!(msg.get("id").is_none());
                    ("202 Accepted", String::new())
                }
                _ => {
                    let tool = &msg["params"]["arguments"];
                    assert_eq!(tool["tool_name"], "execute_python");
                    let script = crate::edit::text(&tool["arguments"]["script"]["content"]);
                    let line = script.lines().nth(1).unwrap();
                    let raw: String = serde_json::from_str(
                        line.strip_prefix("job=json.loads(")
                            .unwrap()
                            .strip_suffix(')')
                            .unwrap(),
                    )
                    .unwrap();
                    let parsed: Value = serde_json::from_str(&raw).unwrap();
                    assert_eq!(parsed["project"], "C:\\Workspace\\Tést Island.uefnproject");
                    let code = if index == 2 {
                        assert!(parsed["target"].is_null() && parsed["wineProbe"] == true);
                        if mismatch {
                            "EDITOR_PROJECT_MISMATCH"
                        } else {
                            "VERIFIED:395"
                        }
                    } else {
                        assert_eq!(parsed["pid"], 395);
                        assert_eq!(parsed["target"], "/Island/Icon.Icon");
                        "IMPORTED"
                    };
                    ("200 OK",json!({"jsonrpc":"2.0","id":index,"result":{"structuredContent":{"returnValue":code}}}).to_string())
                }
            };
            let session = if index == 0 {
                "Mcp-Session-Id: test-session\r\n"
            } else {
                ""
            };
            write!(socket,"HTTP/1.1 {status}\r\n{session}Content-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}",text.len()).unwrap();
        }
    }
    #[test]
    fn isolated_system_http_and_session_guards() -> Result<()> {
        for (mismatch, fail_at, expected) in
            [(false, 0, 4), (true, 0, 3), (false, 4, 3), (false, 5, 4)]
        {
            let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, server.local_addr()?.port());
            let worker = std::thread::spawn(move || serve(server, expected, mismatch));
            let mut calls = 0;
            let job = json!({"mount":"/Island","project":"C:\\Workspace\\Tést Island.uefnproject","target":"/Island/Icon.Icon","source":"/Island/Original.Original","check":[]});
            let result = exchange(addr, job, || {
                calls += 1;
                if calls == fail_at {
                    return Err("Process changed".into());
                }
                Ok(())
            });
            worker.join().unwrap();
            assert_eq!(result.is_ok(), !mismatch && fail_at == 0, "{result:?}");
        }
        Ok(())
    }
    #[test]
    fn wrong_session_redirect_or_id_fails() {
        let mut client = Local {
            addr: "127.0.0.1:1".parse().unwrap(),
            session: "one".into(),
        };
        for trailer in ["200:two", "302:one", "200:one bad", "200:one\rInjected"] {
            assert!(client
                .decode(
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{{}}}}\n{trailer}")
                        .as_bytes(),
                    3
                )
                .is_err());
        }
        assert!(client
            .decode(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{}}\n200:one", 3)
            .is_err());
    }
}
