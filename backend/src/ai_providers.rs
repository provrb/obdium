//! The AI services that can explain a trouble code.
//!
//! Two kinds:
//! - **APIs** (Claude, OpenAI, Gemini), called over HTTPS with the user's own
//!   key. Each enforces [`explanation_schema`] with its structured output
//!   feature.
//! - **Agent apps** the user already has installed and signed in to
//!   (Claude Code, Codex). OBDium runs them headless, in an empty temporary
//!   folder, with their tools switched off (Claude Code) or in their
//!   read-only sandbox (Codex), so they can't touch the user's files.
//!
//! All of them get the same instructions and context (see `crate::explain`),
//! and every reply is checked with [`AiExplanation::validated`].

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use serde::Serialize;
use serde_json::{json, Value};

use crate::explain::{explanation_schema, AiExplanation, ExplanationRequest, INSTRUCTIONS};

/// How long an explanation may take before OBDium gives up.
const TIMEOUT: Duration = Duration::from_secs(240);

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    Claude,
    Openai,
    Gemini,
    ClaudeCode,
    Codex,
}

impl Provider {
    pub const ALL: [Provider; 5] = [
        Provider::Claude,
        Provider::Openai,
        Provider::Gemini,
        Provider::ClaudeCode,
        Provider::Codex,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Openai => "openai",
            Provider::Gemini => "gemini",
            Provider::ClaudeCode => "claude-code",
            Provider::Codex => "codex",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Shown in the app, e.g. in "Explained by Claude Code".
    pub fn name(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Openai => "OpenAI",
            Provider::Gemini => "Gemini",
            Provider::ClaudeCode => "Claude Code",
            Provider::Codex => "Codex",
        }
    }

    /// The model used for API providers. Agent apps use whatever model the
    /// user has chosen in that app.
    pub fn model(self) -> Option<&'static str> {
        match self {
            Provider::Claude => Some("claude-opus-5-5"),
            Provider::Openai => Some("gpt-6.2-astra"),
            Provider::Gemini => Some("gemini-4-hydrogen"),
            Provider::ClaudeCode | Provider::Codex => None,
        }
    }

    /// API providers need a key; agent apps use the app's own sign-in.
    pub fn uses_key(self) -> bool {
        self.program().is_none()
    }

    /// The command an agent app is run with.
    pub fn program(self) -> Option<&'static str> {
        match self {
            Provider::ClaudeCode => Some("claude"),
            Provider::Codex => Some("codex"),
            _ => None,
        }
    }

    /// Where to create an API key.
    pub fn key_url(self) -> Option<&'static str> {
        match self {
            Provider::Claude => Some("https://console.anthropic.com/settings/keys"),
            Provider::Openai => Some("https://platform.openai.com/api-keys"),
            Provider::Gemini => Some("https://aistudio.google.com/apikey"),
            _ => None,
        }
    }

    /// A quick sanity check on a pasted key, so an obvious mix-up (an
    /// OpenAI key in the Claude field) is caught before it is saved.
    pub fn check_key(self, key: &str) -> Result<(), String> {
        let ok = match self {
            Provider::Claude => key.starts_with("sk-ant-"),
            Provider::Openai => key.starts_with("sk-") && !key.starts_with("sk-ant-"),
            Provider::Gemini => key.len() >= 20 && !key.starts_with("sk-"),
            _ => true,
        };
        if ok {
            Ok(())
        } else {
            Err(format!("That doesn't look like a {} API key.", self.name()))
        }
    }

    /// Who an explanation is credited to, e.g. "Claude (claude-opus-5-5)".
    pub fn credit(self) -> String {
        match self.model() {
            Some(model) => format!("{} ({model})", self.name()),
            None => self.name().to_string(),
        }
    }
}

// ---------------------------------------------------------------- parsing

/// Parses the JSON an AI wrote. Agent apps sometimes wrap it in a code
/// fence or a sentence, so only the outermost `{...}` is read.
pub fn parse_explanation_json(text: &str) -> Result<AiExplanation, String> {
    let start = text.find('{');
    let end = text.rfind('}');
    let json = match (start, end) {
        (Some(start), Some(end)) if end > start => &text[start..=end],
        _ => return Err("The reply didn't contain an explanation.".into()),
    };
    serde_json::from_str::<AiExplanation>(json)
        .map_err(|err| format!("The explanation was not in the expected format: {err}"))?
        .validated()
}

/// Anthropic Messages API reply.
pub fn parse_claude_reply(reply: &Value) -> Result<AiExplanation, String> {
    match reply["stop_reason"].as_str() {
        Some("refusal") => return Err("Claude declined to explain this code.".into()),
        Some("max_tokens") => return Err("The explanation was cut off. Try again.".into()),
        _ => {}
    }
    let text: String = reply["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    parse_explanation_json(&text)
}

/// OpenAI Responses API reply.
pub fn parse_openai_reply(reply: &Value) -> Result<AiExplanation, String> {
    if reply["status"] == "incomplete" {
        let reason = reply["incomplete_details"]["reason"].as_str().unwrap_or("unknown");
        return Err(if reason == "max_output_tokens" {
            "The explanation was cut off. Try again.".into()
        } else {
            format!("OpenAI stopped the explanation early ({reason}).")
        });
    }

    let mut text = String::new();
    for item in reply["output"].as_array().into_iter().flatten() {
        if item["type"] != "message" {
            continue;
        }
        for part in item["content"].as_array().into_iter().flatten() {
            match part["type"].as_str() {
                Some("refusal") => return Err("OpenAI declined to explain this code.".into()),
                Some("output_text") => text.push_str(part["text"].as_str().unwrap_or("")),
                _ => {}
            }
        }
    }
    parse_explanation_json(&text)
}

/// Gemini Interactions API reply: the text is in the last `model_output`
/// step.
pub fn parse_gemini_reply(reply: &Value) -> Result<AiExplanation, String> {
    match reply["status"].as_str() {
        Some("failed") => {
            let message = reply["errors"][0]["message"].as_str().unwrap_or("unknown error");
            return Err(format!("Gemini couldn't explain this code: {message}"));
        }
        Some("incomplete") => return Err("The explanation was cut off. Try again.".into()),
        _ => {}
    }

    let text: String = reply["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|step| step["type"] == "model_output")
        .last()
        .map(|step| {
            step["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|part| part["type"] == "text")
                .filter_map(|part| part["text"].as_str())
                .collect()
        })
        .or_else(|| reply["output_text"].as_str().map(str::to_string))
        .unwrap_or_default();
    parse_explanation_json(&text)
}

/// Claude Code `--output-format json` result.
pub fn parse_claude_code_output(stdout: &str) -> Result<AiExplanation, String> {
    let result: Value = serde_json::from_str(stdout.trim())
        .map_err(|_| "Claude Code didn't return a result.".to_string())?;
    if result["is_error"] == true {
        let message = result["result"].as_str().unwrap_or("unknown error");
        // The command line app keeps its own sign-in, separate from the
        // Claude desktop app, and it can expire.
        let lower = message.to_lowercase();
        if ["authenticate", "oauth", "logged in", "/login", "api key"]
            .iter()
            .any(|hint| lower.contains(hint))
        {
            return Err(NOT_SIGNED_IN.into());
        }
        return Err(format!("Claude Code couldn't explain this code: {message}"));
    }
    if result["structured_output"].is_object() {
        return serde_json::from_value::<AiExplanation>(result["structured_output"].clone())
            .map_err(|err| format!("The explanation was not in the expected format: {err}"))?
            .validated();
    }
    parse_explanation_json(result["result"].as_str().unwrap_or(""))
}

// ------------------------------------------------------------------- APIs

/// The user message for agent apps, which can't take a separate system
/// prompt: the instructions, the facts, and the answer format.
fn app_prompt(request: &ExplanationRequest) -> String {
    format!(
        "{INSTRUCTIONS}\n\n{}\n\nReply with only a JSON object that matches this JSON schema, \
         with no other text:\n{}",
        request.context(),
        explanation_schema()
    )
}

fn http_error(provider: Provider, status: u16, reply: &Value) -> String {
    let message = reply["error"]["message"]
        .as_str()
        .or_else(|| reply["message"].as_str())
        .unwrap_or("unknown error");
    let name = provider.name();
    match status {
        401 | 403 => format!("{name} rejected the API key. Check it in Settings. ({message})"),
        429 => format!("{name} says you're rate limited or out of credit: {message}"),
        500..=599 => format!("{name} is having problems right now. Try again shortly."),
        _ => format!("{name} error {status}: {message}"),
    }
}

/// Explains a code with an API provider and the user's key.
///
/// Claude and OpenAI stream their answer: `on_partial` is called a few
/// times a second with the explanation written so far (see
/// [`explain_with_app`]). Gemini answers in one piece.
pub async fn explain_with_key(
    provider: Provider,
    key: &str,
    request: &ExplanationRequest,
    on_partial: &(dyn Fn(Value) + Send + Sync),
) -> Result<AiExplanation, String> {
    let model = provider
        .model()
        .ok_or_else(|| format!("{} doesn't use an API key.", provider.name()))?;
    let schema = explanation_schema();
    let context = request.context();

    // reqwest is built without a bundled crypto provider; use ring. This
    // only fails if one is already installed, which is fine.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::new();

    let builder = match provider {
        // Anthropic Messages API: structured output, plus server-side
        // fallback so a rare safety decline is retried, not failed.
        Provider::Claude => client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", key)
            .header("anthropic-version", "2026-10-21")
            .header("anthropic-beta", "server-side-fallback-2026-07-01")
            .json(&json!({
                "model": model,
                "max_tokens": 16000,
                "stream": true,
                "system": INSTRUCTIONS,
                "messages": [{ "role": "user", "content": context }],
                "output_config": {
                    // Low effort: the user is waiting, and one code is a
                    // small question.
                    "effort": "low",
                    "format": { "type": "json_schema", "schema": schema }
                },
                "fallbacks": "default"
            })),

        // OpenAI Responses API with a strict JSON schema.
        Provider::Openai => client
            .post("https://api.openai.com/v1/responses")
            .bearer_auth(key)
            .json(&json!({
                "model": model,
                "instructions": INSTRUCTIONS,
                "input": context,
                "max_output_tokens": 16000,
                "stream": true,
                "text": {
                    "format": {
                        "type": "json_schema",
                        "name": "code_explanation",
                        "schema": schema,
                        "strict": true
                    }
                }
            })),

        // Gemini Interactions API with a JSON response format. `store:
        // false` asks Google not to keep the interaction.
        Provider::Gemini => client
            .post("https://generativelanguage.googleapis.com/v1beta/interactions")
            .header("x-goog-api-key", key)
            .header("Api-Revision", "2026-05-20")
            .json(&json!({
                "model": model,
                "system_instruction": INSTRUCTIONS,
                "input": context,
                "store": false,
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json",
                    "schema": schema
                }
            })),

        Provider::ClaudeCode | Provider::Codex => unreachable!("model() is None for apps"),
    };

    let response = builder
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|err| format!("Could not reach {}: {err}", provider.name()))?;
    let status = response.status().as_u16();
    let streaming = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("text/event-stream"));

    // A streamed answer: server-sent events, each a `data: {json}` line.
    if streaming && (200..300).contains(&status) {
        let mut response = response;
        let mut stream = ApiStream::new(provider);
        let mut pending: Vec<u8> = Vec::new();
        let mut last_partial: Option<std::time::Instant> = None;

        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|err| format!("Lost the connection to {}: {err}", provider.name()))?
        {
            pending.extend_from_slice(&chunk);
            while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = pending.drain(..=end).collect();
                let line = String::from_utf8_lossy(&line);
                let Some(data) = line.trim().strip_prefix("data:") else {
                    continue;
                };
                let Ok(event) = serde_json::from_str::<Value>(data.trim()) else {
                    continue; // e.g. OpenAI's closing "[DONE]"
                };
                let grew = stream.feed(&event);
                if !grew || last_partial.is_some_and(|t| t.elapsed() < PARTIAL_EVERY) {
                    continue;
                }
                if let Some(partial) = complete_partial_json(&stream.text) {
                    on_partial(partial);
                    last_partial = Some(std::time::Instant::now());
                }
            }
        }
        return stream.finish();
    }

    let reply: Value = response
        .json()
        .await
        .map_err(|err| format!("Unreadable reply from {}: {err}", provider.name()))?;

    if !(200..300).contains(&status) {
        return Err(http_error(provider, status, &reply));
    }

    match provider {
        Provider::Claude => parse_claude_reply(&reply),
        Provider::Openai => parse_openai_reply(&reply),
        Provider::Gemini => parse_gemini_reply(&reply),
        _ => unreachable!(),
    }
}

/// A streamed API answer being put together from its events.
///
/// - Claude (Messages API): `content_block_delta` events carry the text;
///   `message_delta` carries the stop reason.
/// - OpenAI (Responses API): `response.output_text.delta` events carry the
///   text; `response.completed` carries the whole reply.
pub struct ApiStream {
    provider: Provider,
    /// The answer's JSON text so far.
    pub text: String,
    /// Set once the reply says how it ended, if that settles the result.
    outcome: Option<Result<AiExplanation, String>>,
}

impl ApiStream {
    pub fn new(provider: Provider) -> Self {
        Self { provider, text: String::new(), outcome: None }
    }

    /// Takes one event. Returns true when the answer's text grew.
    pub fn feed(&mut self, event: &Value) -> bool {
        let name = self.provider.name();
        let kind = event["type"].as_str().unwrap_or_default();
        let error = |event: &Value| {
            let message = event["error"]["message"]
                .as_str()
                .or_else(|| event["message"].as_str())
                .unwrap_or("unknown error");
            format!("{name} couldn't explain this code: {message}")
        };

        match (self.provider, kind) {
            // A retry on another model starts the answer again.
            (Provider::Claude, "message_start") => self.text.clear(),
            (Provider::Claude, "content_block_delta") => {
                if let Some(piece) = event["delta"]["text"].as_str() {
                    if event["delta"]["type"] == "text_delta" {
                        self.text.push_str(piece);
                        return true;
                    }
                }
            }
            (Provider::Claude, "message_delta") => match event["delta"]["stop_reason"].as_str() {
                Some("refusal") => {
                    self.outcome = Some(Err("Claude declined to explain this code.".into()))
                }
                Some("max_tokens") => {
                    self.outcome = Some(Err("The explanation was cut off. Try again.".into()))
                }
                _ => {}
            },
            (Provider::Openai, "response.output_text.delta") => {
                if let Some(piece) = event["delta"].as_str() {
                    self.text.push_str(piece);
                    return true;
                }
            }
            (Provider::Openai, "response.completed" | "response.incomplete") => {
                self.outcome = Some(parse_openai_reply(&event["response"]));
            }
            (Provider::Openai, "response.failed") => {
                self.outcome = Some(Err(error(&event["response"])));
            }
            (_, "error") => self.outcome = Some(Err(error(event))),
            _ => {}
        }
        false
    }

    /// The explanation, once the stream has ended.
    pub fn finish(self) -> Result<AiExplanation, String> {
        match self.outcome {
            Some(outcome) => outcome,
            None => parse_explanation_json(&self.text),
        }
    }
}

// ------------------------------------------------------------- agent apps

/// The error for an agent app whose sign-in is missing or has expired. The
/// app offers its SIGN IN button when it sees this.
pub const NOT_SIGNED_IN: &str = "Claude Code isn't signed in.";

/// How long the user gets to finish signing in in their browser.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

/// Keeps a console window from flashing up on Windows.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Reads `claude auth status` (JSON with a `loggedIn` flag). `None` when
/// the output isn't understood, e.g. an older Claude Code.
pub fn parse_auth_status(stdout: &str) -> Option<bool> {
    serde_json::from_str::<Value>(stdout.trim()).ok()?["loggedIn"].as_bool()
}

/// Whether an installed agent app is signed in. `None` when that can't be
/// told (only Claude Code can be asked), in which case explaining is simply
/// tried.
pub fn app_signed_in(provider: Provider, program: &Path, path: Option<&OsString>) -> Option<bool> {
    if provider != Provider::ClaudeCode {
        return None;
    }
    let mut command = std::process::Command::new(program);
    command.args(["auth", "status"]).stdin(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    parse_auth_status(&String::from_utf8_lossy(&output.stdout))
}

/// Signs in to an agent app: runs its own sign-in, which opens the user's
/// browser, and waits for them to finish there. OBDium never sees the
/// account or its credentials; the app stores its own sign-in.
pub async fn sign_in_app(
    provider: Provider,
    program: &Path,
    path: Option<OsString>,
) -> Result<(), String> {
    let name = provider.name();
    if provider != Provider::ClaudeCode {
        return Err(format!("Sign in to {name} from its own app."));
    }

    let mut command = tokio::process::Command::new(program);
    command
        .args(["auth", "login"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let child = command
        .spawn()
        .map_err(|err| format!("Could not start {name}: {err}"))?;
    let output = tokio::time::timeout(SIGN_IN_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "Sign-in wasn't finished in time. Try again.".to_string())?
        .map_err(|err| format!("{name} failed: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim().lines().last().unwrap_or("no details");
        Err(format!("{name} sign-in didn't finish: {detail}"))
    }
}

/// An empty folder for one run, removed afterwards, so the agent app has
/// no project files or instructions to pick up.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Result<Self, String> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("obdium-explain-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|err| format!("Could not create a temp folder: {err}"))?;
        Ok(Self(dir))
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Explains a code by running an installed agent app headless.
///
/// `program` is the app's executable and `path` the PATH to run it with
/// (some need `node`), both found by the caller.
///
/// Claude Code streams its answer: `on_partial` is called a few times a
/// second with the explanation written so far (the same shape as the final
/// one, with later fields still missing), so the app can show it growing.
pub async fn explain_with_app(
    provider: Provider,
    program: &Path,
    path: Option<OsString>,
    request: &ExplanationRequest,
    on_partial: &(dyn Fn(Value) + Send + Sync),
) -> Result<AiExplanation, String> {
    let dir = ScratchDir::new()?;
    let prompt = app_prompt(request);
    let name = provider.name();

    let mut command = tokio::process::Command::new(program);
    command
        .current_dir(&dir.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    match provider {
        // Print mode with a JSON schema, every built-in and MCP tool
        // switched off, and none of the user's MCP servers loaded.
        //
        // Tuned for speed, since the user is waiting: low effort (about
        // half the time of the default, measured), OBDium's short
        // instructions in place of Claude Code's long coding prompt, and
        // no skills or saved session to load or write.
        Provider::ClaudeCode => {
            command
                .arg("-p")
                .arg(request.context())
                .args(["--system-prompt", INSTRUCTIONS])
                .args(["--effort", "low"])
                .arg("--disable-slash-commands")
                .arg("--no-session-persistence")
                // One JSON event per line, including the answer as it
                // is being written.
                .args(["--output-format", "stream-json"])
                .arg("--verbose")
                .arg("--include-partial-messages")
                .arg("--json-schema")
                .arg(explanation_schema().to_string())
                .args(["--tools", ""])
                .args(["--disallowedTools", "mcp__*"])
                .arg("--strict-mcp-config")
                .args(["--max-turns", "5"])
                .stdin(Stdio::null());
        }
        // Non-interactive mode in the read-only sandbox, with the answer
        // held to the schema. The prompt goes in on stdin.
        Provider::Codex => {
            let schema_file = dir.0.join("schema.json");
            std::fs::write(&schema_file, explanation_schema().to_string())
                .map_err(|err| format!("Could not write the schema file: {err}"))?;
            command
                .arg("exec")
                .args(["--sandbox", "read-only"])
                .arg("--skip-git-repo-check")
                .arg("--output-schema")
                .arg(&schema_file)
                .arg("-")
                .stdin(Stdio::piped());
        }
        _ => return Err(format!("{name} is not an installed app.")),
    }

    let mut child = command
        .spawn()
        .map_err(|err| format!("Could not start {name}: {err}"))?;

    if provider == Provider::Codex {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(prompt.as_bytes())
                .await
                .map_err(|err| format!("Could not send the prompt to {name}: {err}"))?;
        }
    }

    if provider == Provider::ClaudeCode {
        return tokio::time::timeout(TIMEOUT, read_claude_code_stream(&mut child, on_partial))
            .await
            .map_err(|_| format!("{name} took too long to answer."))?;
    }

    let output = tokio::time::timeout(TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| format!("{name} took too long to answer."))?
        .map_err(|err| format!("{name} failed: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim().lines().last().unwrap_or("no details");
        return Err(format!("{name} failed: {detail}"));
    }
    parse_explanation_json(&String::from_utf8_lossy(&output.stdout))
}

/// How often the growing explanation is passed on while it streams.
const PARTIAL_EVERY: Duration = Duration::from_millis(150);

/// Reads Claude Code's `stream-json` output: one JSON event per line. The
/// answer arrives as the input of a `StructuredOutput` tool call, written
/// piece by piece, and the last line is the same result object the plain
/// `json` format prints.
async fn read_claude_code_stream(
    child: &mut tokio::process::Child,
    on_partial: &(dyn Fn(Value) + Send + Sync),
) -> Result<AiExplanation, String> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

    let stdout = child.stdout.take().ok_or("Claude Code gave no output.")?;
    let mut lines = BufReader::new(stdout).lines();

    let mut answer = String::new(); // the answer's JSON text so far
    let mut in_answer = false;
    let mut last_partial: Option<std::time::Instant> = None;
    let mut result = None;

    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match event["type"].as_str() {
            Some("result") => result = Some(line),
            Some("stream_event") => {
                let event = &event["event"];
                match event["type"].as_str() {
                    Some("content_block_start") => {
                        in_answer = event["content_block"]["name"] == "StructuredOutput";
                        if in_answer {
                            answer.clear();
                        }
                    }
                    Some("content_block_delta") if in_answer => {
                        let Some(piece) = event["delta"]["partial_json"].as_str() else {
                            continue;
                        };
                        answer.push_str(piece);
                        if last_partial.is_some_and(|t| t.elapsed() < PARTIAL_EVERY) {
                            continue;
                        }
                        if let Some(partial) = complete_partial_json(&answer) {
                            on_partial(partial);
                            last_partial = Some(std::time::Instant::now());
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    let _ = child.wait().await;
    match result {
        Some(result) => parse_claude_code_output(&result),
        None => {
            // A failed run may print nothing useful on stdout.
            let mut stderr = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = pipe.read_to_string(&mut stderr).await;
            }
            let detail = stderr.trim().lines().last().unwrap_or("no details");
            Err(format!("Claude Code failed: {detail}"))
        }
    }
}

/// Turns a JSON object that is still being written into a valid one, by
/// closing what is open: `{"summary": "Cylinder 1 is mis` becomes
/// `{"summary": "Cylinder 1 is mis"}`. A half-written key, number or
/// escape is left out until it is complete. `None` until there is at least
/// an opening brace.
pub fn complete_partial_json(text: &str) -> Option<Value> {
    // Open objects and arrays, and for objects whether a key comes next.
    let mut open: Vec<(char, bool)> = Vec::new();
    let (mut in_string, mut escaped, mut is_key) = (false, false, false);
    // The longest prefix that ends on a finished value, and what was open.
    let mut safe: (usize, Vec<char>) = (0, Vec::new());

    let kinds = |open: &[(char, bool)]| open.iter().map(|(c, _)| *c).collect::<Vec<char>>();
    let close = |kinds: &[char]| -> String {
        kinds.iter().rev().map(|c| if *c == '{' { '}' } else { ']' }).collect()
    };

    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
                if !is_key {
                    safe = (end, kinds(&open));
                }
            }
            continue;
        }
        match c {
            '{' | '[' => {
                open.push((c, c == '{'));
                safe = (end, kinds(&open));
            }
            '}' | ']' => {
                open.pop();
                safe = (end, kinds(&open));
            }
            '"' => {
                in_string = true;
                is_key = open.last().is_some_and(|(kind, key_next)| *kind == '{' && *key_next);
            }
            ':' => {
                if let Some(top) = open.last_mut() {
                    top.1 = false;
                }
            }
            ',' => {
                if let Some(top) = open.last_mut() {
                    top.1 = top.0 == '{';
                }
            }
            _ => {}
        }
    }

    // In the middle of a string value: show what there is of it.
    if in_string && !is_key {
        let mut closed = text.to_string();
        if escaped {
            closed.pop();
        }
        closed.push('"');
        closed.push_str(&close(&kinds(&open)));
        if let Ok(value) = serde_json::from_str::<Value>(&closed) {
            return Some(value).filter(Value::is_object);
        }
    }

    let (end, kinds) = safe;
    if end == 0 {
        return None;
    }
    serde_json::from_str::<Value>(&format!("{}{}", &text[..end], close(&kinds)))
        .ok()
        .filter(Value::is_object)
}

// -------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "summary": "Random misfires.", "severity": "moderate",
            "drive_advice": "Drive gently.", "vehicle_notes": "",
            "confidence": "high", "checks": ["a"],
            "likely_causes": [{"cause": "Coil", "detail": "Weak spark."}]
        })
    }

    #[test]
    fn providers_round_trip_and_describe_themselves() {
        for p in Provider::ALL {
            assert_eq!(Provider::from_id(p.id()), Some(p));
            assert_eq!(p.uses_key(), p.model().is_some());
            assert_eq!(p.uses_key(), p.key_url().is_some());
        }
        assert_eq!(Provider::Claude.credit(), "Claude (claude-opus-5-5)");
        assert_eq!(Provider::Codex.credit(), "Codex");
        assert!(Provider::from_id("gemini-cli").is_none());
    }

    #[test]
    fn key_sanity_checks() {
        assert!(Provider::Claude.check_key("sk-ant-api03-abc").is_ok());
        assert!(Provider::Claude.check_key("sk-proj-abc").is_err());
        assert!(Provider::Openai.check_key("sk-proj-abc").is_ok());
        assert!(Provider::Openai.check_key("sk-ant-api03-abc").is_err());
        assert!(Provider::Gemini.check_key("AIzaSyA-0123456789abcdefghij").is_ok());
        assert!(Provider::Gemini.check_key("sk-ant-api03-abc").is_err());
    }

    #[test]
    fn json_is_found_inside_extra_text() {
        let wrapped = format!("Here you go:\n```json\n{}\n```", sample());
        assert_eq!(parse_explanation_json(&wrapped).unwrap().severity, "moderate");
        assert!(parse_explanation_json("no json here").is_err());
        assert!(parse_explanation_json("{\"summary\": 1}").is_err());
    }

    #[test]
    fn claude_reply() {
        let ok = json!({"stop_reason": "end_turn", "content": [
            {"type": "thinking", "thinking": ""},
            {"type": "text", "text": sample().to_string()}]});
        assert!(parse_claude_reply(&ok).is_ok());
        assert!(parse_claude_reply(&json!({"stop_reason": "refusal", "content": []}))
            .unwrap_err()
            .contains("declined"));
        assert!(parse_claude_reply(&json!({"stop_reason": "max_tokens", "content": []}))
            .unwrap_err()
            .contains("cut off"));
    }

    #[test]
    fn openai_reply() {
        let ok = json!({"status": "completed", "output": [
            {"type": "reasoning", "summary": []},
            {"type": "message", "content": [{"type": "output_text", "text": sample().to_string()}]}]});
        assert_eq!(parse_openai_reply(&ok).unwrap().summary, "Random misfires.");

        let refused = json!({"status": "completed", "output": [
            {"type": "message", "content": [{"type": "refusal", "refusal": "No."}]}]});
        assert!(parse_openai_reply(&refused).unwrap_err().contains("declined"));

        let cut = json!({"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}});
        assert!(parse_openai_reply(&cut).unwrap_err().contains("cut off"));
    }

    #[test]
    fn gemini_reply() {
        let ok = json!({"status": "completed", "steps": [
            {"type": "thought", "content": []},
            {"type": "model_output", "content": [{"type": "text", "text": sample().to_string()}]}]});
        assert_eq!(parse_gemini_reply(&ok).unwrap().confidence, "high");

        let failed = json!({"status": "failed", "errors": [{"code": "x", "message": "quota"}]});
        assert!(parse_gemini_reply(&failed).unwrap_err().contains("quota"));
        assert!(parse_gemini_reply(&json!({"status": "incomplete"})).unwrap_err().contains("cut off"));
    }

    #[test]
    fn claude_code_output() {
        let structured = json!({"type": "result", "is_error": false, "result": "", "structured_output": sample()});
        assert!(parse_claude_code_output(&structured.to_string()).is_ok());

        let text_only = json!({"is_error": false, "result": sample().to_string()});
        assert!(parse_claude_code_output(&text_only.to_string()).is_ok());

        let error = json!({"is_error": true, "result": "Credit balance is too low"});
        assert!(parse_claude_code_output(&error.to_string()).unwrap_err().contains("Credit balance"));

        // An expired or missing sign-in says how to fix it.
        for message in [
            "Failed to authenticate: OAuth session expired and could not be refreshed",
            "Not logged in · Please run /login",
        ] {
            let error = json!({"is_error": true, "result": message});
            assert_eq!(parse_claude_code_output(&error.to_string()).unwrap_err(), NOT_SIGNED_IN);
        }
    }

    #[test]
    fn partial_json_is_completed() {
        // Every prefix of a real answer either isn't ready yet or is a
        // valid object.
        let full = sample().to_string();
        let mut ready = 0;
        for end in (0..=full.len()).filter(|i| full.is_char_boundary(*i)) {
            if let Some(partial) = complete_partial_json(&full[..end]) {
                assert!(partial.is_object(), "{}", &full[..end]);
                ready += 1;
            }
        }
        assert!(ready >= full.len() - 1, "{ready} of {}", full.len());
        assert_eq!(complete_partial_json(&full).unwrap(), sample());

        let partial = |text| complete_partial_json(text).unwrap();
        assert_eq!(partial(r#"{"summary": "Cylinder 1 is mis"#)["summary"], "Cylinder 1 is mis");
        // a half-written key or escape is left out
        assert_eq!(partial(r#"{"summary": "Misfire.", "sever"#), json!({"summary": "Misfire."}));
        assert_eq!(partial(r#"{"summary": "a \"#)["summary"], "a ");
        assert_eq!(partial(r#"{"summary": "caf\u00"#), json!({}));
        // lists and objects in progress
        assert_eq!(
            partial(r#"{"likely_causes": [{"cause": "Coil", "detail": "Weak"#),
            json!({"likely_causes": [{"cause": "Coil", "detail": "Weak"}]})
        );
        assert_eq!(partial(r#"{"checks": ["a", "b"#), json!({"checks": ["a", "b"]}));
        // braces and quotes inside strings don't confuse it
        assert_eq!(partial(r#"{"summary": "a } \" ] b"#)["summary"], "a } \" ] b");
        assert!(complete_partial_json("").is_none());
        assert!(complete_partial_json("Here you go").is_none());
    }

    fn feed_all(provider: Provider, events: &[Value]) -> (ApiStream, usize) {
        let mut stream = ApiStream::new(provider);
        let grew = events.iter().filter(|event| stream.feed(event)).count();
        (stream, grew)
    }

    #[test]
    fn claude_stream() {
        let answer = sample().to_string();
        let (first, second) = answer.split_at(answer.len() / 2);
        let text = |piece: &str| json!({"type": "content_block_delta", "index": 1,
            "delta": {"type": "text_delta", "text": piece}});
        let (stream, grew) = feed_all(Provider::Claude, &[
            json!({"type": "message_start", "message": {}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "thinking_delta", "thinking": "hmm"}}),
            text(first),
            json!({"type": "ping"}),
            text(second),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}}),
            json!({"type": "message_stop"}),
        ]);
        assert_eq!(grew, 2);
        assert_eq!(stream.finish().unwrap().summary, "Random misfires.");

        let refused = [text(first), json!({"type": "message_delta", "delta": {"stop_reason": "refusal"}})];
        assert!(feed_all(Provider::Claude, &refused).0.finish().unwrap_err().contains("declined"));

        let cut = [text(first), json!({"type": "message_delta", "delta": {"stop_reason": "max_tokens"}})];
        assert!(feed_all(Provider::Claude, &cut).0.finish().unwrap_err().contains("cut off"));

        let failed = [json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}})];
        assert!(feed_all(Provider::Claude, &failed).0.finish().unwrap_err().contains("Overloaded"));

        // a retry on another model starts over
        let retried = [text("{\"summary\": \"half"), json!({"type": "message_start"}), text(&answer)];
        assert!(feed_all(Provider::Claude, &retried).0.finish().is_ok());
    }

    #[test]
    fn openai_stream() {
        let answer = sample().to_string();
        let (first, second) = answer.split_at(10);
        let text = |piece: &str| json!({"type": "response.output_text.delta", "delta": piece});
        let done = json!({"type": "response.completed", "response": {"status": "completed", "output": [
            {"type": "message", "content": [{"type": "output_text", "text": answer}]}]}});
        let (stream, grew) = feed_all(Provider::Openai, &[
            json!({"type": "response.created", "response": {}}),
            text(first),
            text(second),
            done,
        ]);
        assert_eq!(grew, 2);
        assert_eq!(stream.text, answer);
        assert_eq!(stream.finish().unwrap().severity, "moderate");

        // without a closing event the text itself is the answer
        assert!(feed_all(Provider::Openai, &[text(&answer)]).0.finish().is_ok());

        let cut = [text(first), json!({"type": "response.incomplete", "response": {
            "status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}}})];
        assert!(feed_all(Provider::Openai, &cut).0.finish().unwrap_err().contains("cut off"));

        let failed = [json!({"type": "response.failed", "response": {"error": {"message": "quota"}}})];
        assert!(feed_all(Provider::Openai, &failed).0.finish().unwrap_err().contains("quota"));
    }

    #[test]
    fn auth_status() {
        assert_eq!(parse_auth_status("{\"loggedIn\": false, \"authMethod\": \"none\"}\n"), Some(false));
        assert_eq!(parse_auth_status("{\"loggedIn\": true}"), Some(true));
        assert_eq!(parse_auth_status("error: unknown command 'auth'"), None);
        assert_eq!(parse_auth_status("{}"), None);
        assert!(parse_claude_code_output("").is_err());
    }

    #[test]
    fn app_prompt_has_instructions_context_and_schema() {
        let prompt = app_prompt(&ExplanationRequest {
            code: "P0300".into(),
            status: "STORED".into(),
            ..Default::default()
        });
        assert!(prompt.starts_with(INSTRUCTIONS));
        assert!(prompt.contains("Trouble code: P0300 (stored)"));
        assert!(prompt.contains("\"likely_causes\""));
    }

    /// The scratch folder is removed when the run ends.
    #[test]
    fn scratch_dir_is_cleaned_up() {
        let path = {
            let dir = ScratchDir::new().unwrap();
            assert!(dir.0.is_dir());
            dir.0.clone()
        };
        assert!(!path.exists());
    }
}
