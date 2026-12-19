//! 사용자 설정에 접근하지 않고 실제 stdio 서버의 초기화, 도구 계약, 기본 거부를 확인한다.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

#[test]
#[cfg(feature = "ace-flash")]
fn mcp_credit_is_available_without_a_session() -> anyhow::Result<()> {
    for flag in ["--help", "--version"] {
        let result = Command::new(env!("CARGO_BIN_EXE_amigo-mcp"))
            .arg(flag)
            .output()?;
        assert!(result.status.success());
        assert!(String::from_utf8(result.stdout)?.contains("ACE Music https://acemusic.ai"));
    }
    Ok(())
}

#[test]
fn mcp_stdio_contract() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_amigo-mcp"))
        .env("XDG_DATA_HOME", dir.path())
        .env("LOCALAPPDATA", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut tx = child.stdin.take().unwrap();
    let mut rx = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut send = |id: usize, method: &str, params: Value| -> anyhow::Result<Value> {
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if id > 0 {
            msg["id"] = json!(id);
        }
        writeln!(tx, "{msg}")?;
        if id == 0 {
            return Ok(Value::Null);
        }
        let res: Value = serde_json::from_str(&rx.next().expect("MCP response")?)?;
        assert_eq!(res["id"], id);
        assert!(res.get("error").is_none(), "{res}");
        Ok(res["result"].clone())
    };
    let info = send(
        1,
        "initialize",
        json!({"protocolVersion":"2025-11-25","clientInfo":{"name":"test","version":"1"},"capabilities":{}}),
    )?;
    assert_eq!(info["serverInfo"]["name"], "amigo-musician");
    send(0, "notifications/initialized", json!({}))?;
    let tools = send(2, "tools/list", json!({}))?;
    let tools = tools["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 10);
    let ace = tools.iter().find(|t| t["name"] == "compose_by_ai").unwrap();
    assert_eq!(
        ace["inputSchema"]["properties"]["prompt"]["maxLength"],
        1000
    );
    assert!(tools.iter().any(|t| t["name"] == "get_ai_status"));
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object"
        && t["inputSchema"]["additionalProperties"] == false));
    assert_eq!(
        send(3, "resources/list", json!({}))?["resources"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let disabled = send(
        4,
        "tools/call",
        json!({"name":"get_project","arguments":{}}),
    )?;
    assert_eq!(disabled["isError"], true);
    let result = send(
        5,
        "tools/call",
        json!({"name":"compose_by_ai","arguments":{"prompt":"test"}}),
    )?;
    assert_eq!(result["isError"], true);
    let status = send(
        6,
        "tools/call",
        json!({"name":"get_ai_status","arguments":{}}),
    )?;
    assert_ne!(status["isError"], true);
    for response in [result, status] {
        let body: Value = serde_json::from_str(response["content"][0]["text"].as_str().unwrap())?;
        assert_eq!(body["ready"], false);
        assert!(body["reason"].as_str().unwrap().contains("현재 곡 연결"));
    }
    drop(tx);
    assert!(child.wait()?.success());
    Ok(())
}
