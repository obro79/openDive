//! Small, deliberately narrow model transports.
//!
//! This module returns text only.  A caller must validate and approve any
//! desktop action separately.  It never writes a token to disk or logs it.

use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, redirect::Policy, Url};
use serde_json::{json, Value};

const MAX_PROMPT: usize = 32 * 1024;
const MAX_INSTRUCTIONS: usize = 16 * 1024;
const MAX_IMAGE: usize = 6 * 1024 * 1024;
const MAX_REPLY: usize = 128 * 1024;
const MAX_RESPONSE: u64 = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(75);

pub struct Request {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub key: String,
    pub prompt: String,
    pub instructions: String,
    /// JPEG bytes captured by the caller.  This is only sent to the selected
    /// provider for this request.
    pub image: Option<Vec<u8>>,
}

pub fn ask(req: Request, cancelled: &AtomicBool) -> Result<String, String> {
    validate_request(&req, cancelled)?;
    match req.provider.as_str() {
        "compatible" => compatible(req, cancelled),
        "ollama" => ollama(req, cancelled),
        "codex" => codex(req, cancelled),
        _ => Err("Choose ChatGPT, an OpenAI-compatible API, or Ollama.".into()),
    }
}

fn validate_request(req: &Request, cancelled: &AtomicBool) -> Result<(), String> {
    cancelled_result(cancelled)?;
    if req.provider != "codex" && !valid_model(&req.model) {
        return Err("Choose a valid model name.".into());
    }
    if req.prompt.trim().is_empty() || req.prompt.len() > MAX_PROMPT {
        return Err("The request is empty or too long.".into());
    }
    if req.instructions.len() > MAX_INSTRUCTIONS {
        return Err("Instructions are too long.".into());
    }
    if req
        .image
        .as_ref()
        .is_some_and(|bytes| bytes.len() > MAX_IMAGE)
    {
        return Err("The screenshot is too large.".into());
    }
    Ok(())
}

pub(crate) fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 160
        && !model.contains("..")
        && model.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/' | b':')
        })
}

fn cancelled_result(cancelled: &AtomicBool) -> Result<(), String> {
    if cancelled.load(Ordering::Relaxed) {
        Err("Request cancelled.".into())
    } else {
        Ok(())
    }
}

fn safe_endpoint(raw: &str, suffix: &str, local_only: bool) -> Result<Url, String> {
    let mut url = Url::parse(raw.trim()).map_err(|_| "Enter a valid server URL.")?;
    if url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Server URLs cannot contain credentials, a query, or a fragment.".into());
    }
    let loopback = match url.host().ok_or("Server URL needs a host.")? {
        url::Host::Domain(name) => name.eq_ignore_ascii_case("localhost"),
        url::Host::Ipv4(ip) => ip.is_loopback(),
        url::Host::Ipv6(ip) => ip.is_loopback(),
    };
    if local_only && !loopback {
        return Err("Ollama must use a loopback address.".into());
    }
    if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
        return Err("Use HTTPS, or HTTP only with a loopback server.".into());
    }
    if !url.path().ends_with(suffix) {
        let path = format!(
            "{}/{}",
            url.path().trim_end_matches('/'),
            suffix.trim_start_matches('/')
        );
        url.set_path(&path);
    }
    Ok(url)
}

fn client() -> Result<Client, String> {
    client_with_timeout(TIMEOUT)
}

fn client_with_timeout(timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(12))
        .redirect(Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| "Could not create a secure network client.".into())
}

fn compatible(req: Request, cancelled: &AtomicBool) -> Result<String, String> {
    if req.key.trim().is_empty() || req.key.len() > 4096 {
        return Err("Enter an API key for this connection.".into());
    }
    let url = safe_endpoint(&req.endpoint, "/chat/completions", false)?;
    let content = user_content(&req);
    let request = client()?
        .post(url)
        .bearer_auth(req.key.trim())
        .header("Content-Type", "application/json")
        .json(&json!({
            "model": req.model,
            "messages": [
                {"role": "system", "content": req.instructions},
                {"role": "user", "content": content}
            ]
        }));
    cancelled_result(cancelled)?;
    let response = request.send().map_err(network_error)?;
    cancelled_result(cancelled)?;
    if !response.status().is_success() {
        return Err(format!("The API returned {}.", response.status().as_u16()));
    }
    let value = read_json(response, "The API")?;
    cancelled_result(cancelled)?;
    response_text(value.pointer("/choices/0/message/content"))
}

fn ollama(req: Request, cancelled: &AtomicBool) -> Result<String, String> {
    let url = safe_endpoint(&req.endpoint, "/api/chat", true)?;
    verify_ollama_model(&req.endpoint, &req.model, req.image.is_some(), cancelled)?;
    // Ollama's native API accepts image bytes in a sibling `images` array.
    // Keeping this separate from the OpenAI-compatible shape lets a local
    // server receive the screenshot without pretending to support data URLs.
    let user = match req.image.as_ref() {
        Some(image) => {
            json!({"role": "user", "content": req.prompt, "images": [STANDARD.encode(image)]})
        }
        None => json!({"role": "user", "content": req.prompt}),
    };
    let request = client_with_timeout(Duration::from_secs(63))?
        .post(url)
        .header("Content-Type", "application/json")
        .json(&json!({
            "model": req.model,
            "stream": false,
            "messages": [
                {"role": "system", "content": req.instructions},
                user
            ],
            "options": {"num_predict": 1024}
        }));
    cancelled_result(cancelled)?;
    let response = request.send().map_err(network_error)?;
    cancelled_result(cancelled)?;
    if !response.status().is_success() {
        return Err(format!("Ollama returned {}.", response.status().as_u16()));
    }
    let value = read_json(response, "Ollama")?;
    cancelled_result(cancelled)?;
    response_text(value.pointer("/message/content"))
}

fn verify_ollama_model(
    endpoint: &str,
    model: &str,
    require_vision: bool,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let url = safe_endpoint(endpoint, "/api/show", true)?;
    let request = client_with_timeout(Duration::from_secs(12))?
        .post(url)
        .header("Content-Type", "application/json")
        .json(&json!({"model": model}));
    cancelled_result(cancelled)?;
    let response = request.send().map_err(network_error)?;
    cancelled_result(cancelled)?;
    if !response.status().is_success() {
        return Err("Choose a model installed in Ollama on this Mac.".into());
    }
    let value = read_json(response, "Ollama")?;
    cancelled_result(cancelled)?;
    if value.get("remote_host").is_some() || value.get("remote_model").is_some() {
        return Err("Ollama cloud models are disabled for this local connection.".into());
    }
    if require_vision
        && value
            .get("capabilities")
            .and_then(Value::as_array)
            .is_some_and(|items| !items.iter().any(|item| item.as_str() == Some("vision")))
    {
        return Err("Choose an installed Ollama model with vision support.".into());
    }
    Ok(())
}

fn read_json(response: reqwest::blocking::Response, label: &str) -> Result<Value, String> {
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RESPONSE)
    {
        return Err(format!("{label} sent a response that is too large."));
    }
    let mut bytes = Vec::with_capacity(4096);
    response
        .take(MAX_RESPONSE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| format!("Could not read the {label} response."))?;
    if bytes.len() as u64 > MAX_RESPONSE {
        return Err(format!("{label} sent a response that is too large."));
    }
    serde_json::from_slice(&bytes).map_err(|_| format!("{label} sent an invalid response."))
}

fn user_content(req: &Request) -> Value {
    match req.image.as_ref() {
        Some(image) => json!([
            {"type": "text", "text": req.prompt},
            {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{}", STANDARD.encode(image))}}
        ]),
        None => Value::String(req.prompt.clone()),
    }
}

fn response_text(value: Option<&Value>) -> Result<String, String> {
    let text = value.and_then(Value::as_str).map(str::trim).unwrap_or("");
    if text.is_empty() || text.len() > MAX_REPLY {
        return Err("The model returned no usable text.".into());
    }
    Ok(text.to_owned())
}

fn network_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "The model request timed out.".into()
    } else {
        "Could not reach the selected model server.".into()
    }
}

/// Uses the locally installed Codex app-server and its existing ChatGPT
/// account.  Provider keys are never passed to the subprocess.
fn codex(req: Request, cancelled: &AtomicBool) -> Result<String, String> {
    let program = codex_binary()
        .ok_or("Install Codex and sign in with `codex login`, then reopen openDive.")?;
    let mut command = Command::new(program);
    command
        .args([
            "app-server",
            "--stdio",
            "-c",
            "model_provider=\"openai\"",
            "-c",
            "web_search=\"disabled\"",
            "-c",
            "mcp_servers={}",
            "-c",
            "notify=[]",
            "-c",
            "analytics.enabled=false",
        ])
        .current_dir(env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Retain the Codex login without forwarding unrelated credentials or
    // provider URL overrides from the launching shell.
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    for name in ["HOME", "CODEX_HOME", "TMPDIR", "USER", "LANG"] {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    for feature in [
        "shell_tool",
        "unified_exec",
        "apps",
        "plugins",
        "hooks",
        "memories",
        "multi_agent",
        "browser_use",
        "computer_use",
        "image_generation",
        "view_image",
        "skill_mcp_dependency_install",
    ] {
        command.arg("-c").arg(format!("features.{feature}=false"));
    }
    cancelled_result(cancelled)?;
    let mut child = command
        .spawn()
        .map_err(|_| "Could not start Codex. Update or reinstall the Codex CLI.")?;
    let result = codex_session(&mut child, req, cancelled);
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn codex_binary() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/codex"),
        PathBuf::from("/usr/local/bin/codex"),
        PathBuf::from("/Applications/Codex.app/Contents/Resources/codex"),
    ];
    if let Some(home) = env::var_os("HOME") {
        candidates.push(Path::new(&home).join(".local/bin/codex"));
        candidates.push(Path::new(&home).join(".codex/packages/standalone/current/bin/codex"));
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn codex_session(
    child: &mut Child,
    req: Request,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let stdin = child.stdin.take().ok_or("Could not connect to Codex.")?;
    let stdout = child.stdout.take().ok_or("Could not read Codex output.")?;
    let lines = read_lines(stdout);
    let mut stdin = stdin;
    let deadline = Instant::now() + TIMEOUT;
    rpc(
        &mut stdin,
        &lines,
        1,
        "initialize",
        json!({
            "clientInfo": {"name": "opendive", "title": "openDive", "version": "0.1.0"},
            "capabilities": {"experimentalApi": true}
        }),
        cancelled,
        deadline,
    )?;
    notify(&mut stdin, "initialized", json!({}))?;
    let account = rpc(
        &mut stdin,
        &lines,
        2,
        "account/read",
        json!({"refreshToken": false}),
        cancelled,
        deadline,
    )?;
    if account.pointer("/account/type").and_then(Value::as_str) != Some("chatgpt") {
        return Err("Sign in to ChatGPT with `codex login`, then reopen openDive.".into());
    }
    let input = match req.image.as_ref() {
        Some(image) => json!([
            {"type": "image", "url": format!("data:image/jpeg;base64,{}", STANDARD.encode(image))},
            {"type": "text", "text": req.prompt.clone(), "text_elements": []}
        ]),
        None => json!([{ "type": "text", "text": req.prompt.clone(), "text_elements": [] }]),
    };
    let mut thread_params = json!({
        "model": req.model,
        "modelProvider": "openai",
        "ephemeral": true,
        "selectedCapabilityRoots": [],
        "cwd": env::temp_dir(),
        "sandbox": "read-only",
        "approvalPolicy": "never",
        "environments": [],
        "baseInstructions": format!("{} Do not use tools, shell, filesystem, apps, or agents. Respond with text only.", req.instructions),
        "dynamicTools": []
    });
    if req.model.is_empty() {
        thread_params
            .as_object_mut()
            .expect("object")
            .remove("model");
    }
    let thread = rpc(
        &mut stdin,
        &lines,
        3,
        "thread/start",
        thread_params,
        cancelled,
        deadline,
    )?;
    // Check the effective policy before handing Codex any text or pixels.
    if thread["modelProvider"] != "openai"
        || thread["approvalPolicy"] != "never"
        || thread["sandbox"]["type"] != "readOnly"
        || thread["sandbox"]
            .get("networkAccess")
            .is_some_and(|v| v.as_bool() != Some(false))
    {
        return Err("Codex could not confirm read-only ChatGPT access. Nothing was sent.".into());
    }
    let thread_id = thread
        .pointer("/thread/id")
        .and_then(Value::as_str)
        .ok_or("Codex did not create a chat thread.")?;
    let turn = rpc(
        &mut stdin,
        &lines,
        4,
        "turn/start",
        json!({
            "threadId": thread_id, "input": input, "environments": [], "effort": "low"
        }),
        cancelled,
        deadline,
    )?;
    let turn_id = turn
        .pointer("/turn/id")
        .and_then(Value::as_str)
        .ok_or("Codex did not start a turn.")?
        .to_owned();
    let mut answer = String::new();
    loop {
        cancelled_result(cancelled)?;
        let message = receive_until(
            &lines,
            cancelled,
            deadline,
            "Codex timed out while responding.",
        )?;
        let parsed: Value =
            serde_json::from_str(&message).map_err(|_| "Codex returned an invalid response.")?;
        let params = &parsed["params"];
        if params["turnId"].as_str().is_some_and(|id| id != turn_id) {
            continue;
        }
        if parsed["method"].as_str() == Some("item/tool/call") {
            if let Some(id) = parsed["id"].as_u64() {
                writeln!(
                    stdin,
                    "{}",
                    json!({"id": id, "result": {"success": false, "contentItems": []}})
                )
                .map_err(|_| "Lost the Codex connection.")?;
                stdin.flush().map_err(|_| "Lost the Codex connection.")?;
                continue;
            }
            return Err("ChatGPT requested an unavailable tool.".into());
        }
        if parsed["id"].is_number() && parsed["method"].is_string() {
            writeln!(
                stdin,
                "{}",
                json!({"id": parsed["id"], "error": {"code": -32601, "message": "Unsupported request"}})
            )
            .map_err(|_| "Lost the Codex connection.")?;
            stdin.flush().map_err(|_| "Lost the Codex connection.")?;
            continue;
        }
        match parsed["method"].as_str() {
            Some("item/agentMessage/delta") => {
                if let Some(delta) = params["delta"].as_str() {
                    answer.push_str(delta);
                }
            }
            Some("item/completed") => {
                if params["item"]["type"].as_str() == Some("agentMessage") {
                    if let Some(text) = params["item"]["text"].as_str() {
                        answer = text.to_owned();
                    }
                }
            }
            Some("turn/completed") => {
                if params["turn"]["status"].as_str() != Some("completed") {
                    return Err("ChatGPT request was interrupted.".into());
                }
                return response_text(Some(&Value::String(answer)));
            }
            _ => {}
        }
        if answer.len() > MAX_REPLY {
            return Err("ChatGPT returned too much text.".into());
        }
    }
}

// Codex can echo the base64 screenshot in a user-message event. Leave room
// for that payload plus the escaped text and JSON envelope.
const MAX_CODEX_LINE: u64 = (MAX_IMAGE as u64).div_ceil(3) * 4 + MAX_RESPONSE;
type CodexLines = Receiver<Result<String, &'static str>>;

fn read_lines(stdout: impl Read + Send + 'static) -> CodexLines {
    // Apply backpressure even when a subprocess floods us with small events.
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match reader
                .by_ref()
                .take(MAX_CODEX_LINE + 1)
                .read_line(&mut line)
            {
                Ok(0) => break,
                Ok(n) if n as u64 > MAX_CODEX_LINE => {
                    let _ = sender.send(Err("Codex sent a response that is too large."));
                    break;
                }
                Err(_) => {
                    let _ = sender.send(Err("Could not read the Codex response."));
                    break;
                }
                Ok(_) => {
                    if sender.send(Ok(line)).is_err() {
                        break;
                    }
                }
            }
        }
    });
    receiver
}

fn rpc(
    stdin: &mut ChildStdin,
    lines: &CodexLines,
    id: u64,
    method: &str,
    params: Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Value, String> {
    // Check after serialization so a stop during image encoding prevents dispatch.
    let mut line = json!({"id": id, "method": method, "params": params}).to_string();
    line.push('\n');
    cancelled_result(cancelled)?;
    stdin
        .write_all(line.as_bytes())
        .map_err(|_| "Lost the Codex connection.")?;
    stdin.flush().map_err(|_| "Lost the Codex connection.")?;
    loop {
        cancelled_result(cancelled)?;
        let line = receive_until(
            lines,
            cancelled,
            deadline,
            &format!("Codex timed out during {method}."),
        )?;
        let value: Value =
            serde_json::from_str(&line).map_err(|_| "Codex returned an invalid response.")?;
        if value["id"].as_u64() != Some(id) {
            continue;
        }
        if value.get("error").is_some() {
            return Err(
                "Codex could not complete the request. Run `codex login` and try again.".into(),
            );
        }
        return Ok(value["result"].clone());
    }
}

fn receive_until(
    lines: &CodexLines,
    cancelled: &AtomicBool,
    deadline: Instant,
    timeout: &str,
) -> Result<String, String> {
    loop {
        cancelled_result(cancelled)?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(timeout.into());
        }
        match lines.recv_timeout(remaining.min(Duration::from_millis(250))) {
            Ok(line) => return line.map_err(String::from),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("Lost the Codex connection.".into())
            }
        }
    }
}

fn notify(stdin: &mut ChildStdin, method: &str, params: Value) -> Result<(), String> {
    writeln!(stdin, "{}", json!({"method": method, "params": params}))
        .map_err(|_| "Lost the Codex connection.")?;
    stdin
        .flush()
        .map_err(|_| "Lost the Codex connection.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        process::{Command, Stdio},
        sync::{atomic::AtomicBool, mpsc},
        time::Instant,
    };

    #[test]
    fn codex_reader_rejects_oversized_events_without_waiting_for_a_newline() {
        let lines = read_lines(std::io::repeat(b'x').take(MAX_CODEX_LINE + 1));
        let result = receive_until(
            &lines,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(5),
            "timed out",
        );
        assert_eq!(
            result.unwrap_err(),
            "Codex sent a response that is too large."
        );
        assert!(lines.recv().is_err());
    }

    fn fake_codex(account: &str) -> Child {
        let mut child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "models::tests::codex_fixture",
                "--ignored",
                "--nocapture",
            ])
            .env("OPENDIVE_TEST_ACCOUNT", account)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();

        // Drain libtest's banner. The fixture sends no JSON until we send initialize.
        let mut output = BufReader::new(child.stdout.as_mut().unwrap());
        let mut banner = Vec::new();
        output.read_until(0x1e, &mut banner).unwrap();
        assert_eq!(banner.last(), Some(&0x1e), "fixture failed to start");
        child
    }

    #[test]
    #[ignore = "subprocess for Codex transport tests"]
    fn codex_fixture() {
        let Ok(account) = env::var("OPENDIVE_TEST_ACCOUNT") else {
            return;
        };
        let mut output = std::io::stdout().lock();
        output.write_all(&[0x1e]).unwrap();
        output.flush().unwrap();
        let mut input = std::io::stdin().lock().lines();
        while let Some(line) = input.next() {
            let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let method = message["method"].as_str().unwrap();
            let result = match method {
                "initialize" => json!({}),
                "initialized" => continue,
                "account/read" => json!({"account": {"type": account}}),
                "thread/start" => json!({
                    "thread": {"id": "thread-1"},
                    "modelProvider": "openai", "approvalPolicy": "never",
                    "sandbox": {"type": "readOnly", "networkAccess": false}
                }),
                "turn/start" => json!({"turn": {"id": "turn-1"}}),
                _ => panic!("unexpected method {method}"),
            };
            writeln!(output, "{}", json!({"id": message["id"], "result": result})).unwrap();
            if method == "turn/start" {
                writeln!(
                    output,
                    "{}",
                    json!({
                        "id": 77, "method": "item/tool/call",
                        "params": {"threadId": "thread-1", "turnId": "turn-1", "tool": "shell"}
                    })
                )
                .unwrap();
                let denial: Value = serde_json::from_str(&input.next().unwrap().unwrap()).unwrap();
                assert_eq!(denial["id"], 77);
                assert_eq!(denial["result"]["success"], false);
                thread::sleep(Duration::from_millis(310));
                writeln!(
                    output,
                    "{}",
                    json!({
                        "method": "item/completed",
                        "params": {"threadId": "thread-1", "turnId": "turn-1",
                            "item": {"type": "agentMessage", "text": "subscription reply"}}
                    })
                )
                .unwrap();
                writeln!(
                    output,
                    "{}",
                    json!({
                        "method": "turn/completed",
                        "params": {"threadId": "thread-1", "turnId": "turn-1",
                            "turn": {"status": "completed"}}
                    })
                )
                .unwrap();
            }
        }
    }

    fn request() -> Request {
        Request {
            provider: "codex".into(),
            model: String::new(),
            endpoint: String::new(),
            key: String::new(),
            prompt: "hello".into(),
            instructions: "text only".into(),
            image: None,
        }
    }

    fn read_http_request(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 1024];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0);
            bytes.extend_from_slice(&buffer[..count]);
            let Some(headers_end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8_lossy(&bytes[..headers_end + 4]);
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap_or("0")
                .parse::<usize>()
                .unwrap();
            if bytes.len() >= headers_end + 4 + length {
                return String::from_utf8(bytes).unwrap();
            }
        }
    }

    #[test]
    fn accepts_only_safe_model_names() {
        assert!(valid_model("gpt-5.2-mini"));
        assert!(valid_model("qwen3-vl:8b"));
        assert!(!valid_model("model with space"));
        assert!(!valid_model("../model"));
    }

    #[test]
    fn endpoint_rules_block_remote_http_and_non_loopback_ollama() {
        assert!(safe_endpoint("https://api.example.test/v1", "/chat/completions", false).is_ok());
        assert!(safe_endpoint("http://api.example.test", "/chat/completions", false).is_err());
        assert!(safe_endpoint("http://127.0.0.1:11434", "/api/chat", true).is_ok());
        assert!(safe_endpoint("https://example.test", "/api/chat", true).is_err());
    }

    #[test]
    fn never_executes_a_cancelled_request() {
        let cancelled = AtomicBool::new(true);
        let request = Request {
            provider: "ollama".into(),
            model: "qwen3-vl".into(),
            endpoint: "http://127.0.0.1:11434".into(),
            key: String::new(),
            prompt: "hello".into(),
            instructions: String::new(),
            image: None,
        };
        assert_eq!(ask(request, &cancelled).unwrap_err(), "Request cancelled.");
    }

    #[test]
    fn compatible_transport_parses_an_offline_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 4096];
            let _ = stream.read(&mut request).unwrap();
            let body = r#"{"choices":[{"message":{"content":"safe reply"}}]}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
        });
        let request = Request {
            provider: "compatible".into(),
            model: "test-model".into(),
            endpoint: format!("http://{address}/v1"),
            key: "test-key".into(),
            prompt: "hello".into(),
            instructions: "answer plainly".into(),
            image: None,
        };
        assert_eq!(ask(request, &AtomicBool::new(false)).unwrap(), "safe reply");
        server.join().unwrap();
    }

    #[test]
    fn codex_transport_waits_for_completion_and_rejects_unavailable_tools() {
        let mut child = fake_codex("chatgpt");
        let started = Instant::now();
        let reply = codex_session(&mut child, request(), &AtomicBool::new(false)).unwrap();
        assert_eq!(reply, "subscription reply");
        assert!(started.elapsed() >= Duration::from_millis(300));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn codex_transport_refuses_non_chatgpt_accounts() {
        let mut child = fake_codex("api");
        let error = codex_session(&mut child, request(), &AtomicBool::new(false)).unwrap_err();
        assert!(error.contains("codex login"));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn ollama_transport_sends_raw_jpeg_to_loopback_only() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (requests, received) = mpsc::channel();
        let server = thread::spawn(move || {
            for body in [
                r#"{"capabilities":["vision"]}"#,
                r#"{"message":{"content":"local reply"}}"#,
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                requests.send(read_http_request(&mut stream)).unwrap();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            }
        });
        let local = Request {
            provider: "ollama".into(),
            model: "qwen3-vl:8b".into(),
            endpoint: format!("http://{address}"),
            key: String::new(),
            prompt: "what is visible?".into(),
            instructions: "answer plainly".into(),
            image: Some(vec![0xff, 0xd8, 0xff]),
        };
        assert_eq!(ask(local, &AtomicBool::new(false)).unwrap(), "local reply");
        let first = received.recv().unwrap();
        let second = received.recv().unwrap();
        assert!(first.starts_with("POST /api/show "));
        assert!(second.starts_with("POST /api/chat "));
        assert!(second.contains("\"images\":[\"/9j/\"]"));
        server.join().unwrap();
    }
}
