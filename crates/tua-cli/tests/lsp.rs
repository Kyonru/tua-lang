use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

mod support;

use support::{tua, wait_for_child_output, TempDir};

#[test]
fn lsp_initializes_and_publishes_open_and_change_diagnostics() {
    let project = TempDir::new("native-lsp-process");
    let uri = tua_core::file_uri_from_path(&project.path().join("main.luau"));
    let mut server = tua()
        .arg("lsp")
        .current_dir(project.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run tua lsp");
    let stdout = server.stdout.take().expect("piped lsp stdout");
    let (sender, messages) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut stdout = BufReader::new(stdout);
        while let Ok(Some(message)) = read_message(&mut stdout) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });

    let result = exercise_server(&mut server, &messages, &uri);
    if result.is_err() {
        let _ = server.kill();
    }
    let output = wait_for_child_output(server, Duration::from_secs(5));
    reader.join().expect("join LSP output reader");
    assert!(
        result.is_ok() && output.status.success() && output.stderr.is_empty(),
        "LSP test failed: {result:?}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn exercise_server(
    server: &mut Child,
    messages: &Receiver<Value>,
    uri: &str,
) -> Result<(), String> {
    let stdin = server.stdin.as_mut().expect("piped lsp stdin");
    let send =
        |stdin: &mut _, message| write_message(stdin, &message).map_err(|error| error.to_string());
    send(
        stdin,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    )?;
    let capabilities = receive(messages, |message| message["id"] == 1)?;
    if capabilities["result"]["capabilities"]["textDocumentSync"]["openClose"] != true
        || capabilities["result"]["capabilities"]["textDocumentSync"]["change"] != 2
    {
        return Err(format!(
            "missing incremental document synchronization: {capabilities}"
        ));
    }

    send(
        stdin,
        json!({
            "jsonrpc":"2.0", "method":"textDocument/didOpen", "params":{"textDocument":{
                "uri":uri, "languageId":"tua", "version":1,
                "text":"local hp: number = \"full\"\nprint(hp)\n"
            }}
        }),
    )?;
    let publication = |message: &Value| {
        message["method"] == "textDocument/publishDiagnostics" && message["params"]["uri"] == uri
    };
    let opened = receive(messages, publication)?;
    let diagnostic = &opened["params"]["diagnostics"][0];
    if diagnostic["code"] != "TL1100"
        || !diagnostic["message"]
            .as_str()
            .is_some_and(|text| text.contains("string") && text.contains("number"))
    {
        return Err(format!("missing upstream assignment diagnostic: {opened}"));
    }

    send(
        stdin,
        json!({
            "jsonrpc":"2.0", "method":"textDocument/didChange", "params":{
                "textDocument":{"uri":uri,"version":2},
                "contentChanges":[{"text":"local hp: number = 10\nprint(hp)\n"}]
            }
        }),
    )?;
    let changed = receive(messages, publication)?;
    if changed["params"]["diagnostics"] != json!([]) {
        return Err(format!("diagnostics did not clear: {changed}"));
    }

    send(
        stdin,
        json!({
            "jsonrpc":"2.0", "id":2, "method":"textDocument/hover", "params":{
                "textDocument":{"uri":uri}, "position":{"line":1,"character":7}
            }
        }),
    )?;
    let hover = receive(messages, |message| message["id"] == 2)?;
    if !hover["result"]["contents"]["value"]
        .as_str()
        .is_some_and(|text| text.contains("number"))
    {
        return Err(format!("missing checked hover: {hover}"));
    }

    send(
        stdin,
        json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
    )?;
    let shutdown = receive(messages, |message| message["id"] == 3)?;
    if shutdown.get("result") != Some(&Value::Null) {
        return Err(format!("unexpected shutdown response: {shutdown}"));
    }
    send(stdin, json!({"jsonrpc":"2.0","method":"exit"}))
}

fn receive(messages: &Receiver<Value>, matches: impl Fn(&Value) -> bool) -> Result<Value, String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let message = messages
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|error| format!("LSP response was not received: {error}"))?;
        if matches(&message) {
            return Ok(message);
        }
    }
}

fn write_message(writer: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

fn read_message(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut header = String::new();
    let mut length = None;
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 {
            return Ok(None);
        }
        if header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("Content-Length:") {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let Some(length) = length else {
        return Err(io::Error::other("LSP response has no content length"));
    };
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(io::Error::other)
}
