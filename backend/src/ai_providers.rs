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
pub async fn explain_with_key(
    provider: Provider,
    key: &str,
    request: &ExplanationRequest,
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
                "system": INSTRUCTIONS,
                "messages": [{ "role": "user", "content": context }],
                "output_config": {
                    "effort": "medium",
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

// ------------------------------------------------------------- agent apps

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
pub async fn explain_with_app(
    provider: Provider,
    program: &Path,
    path: Option<OsString>,
    request: &ExplanationRequest,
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

    match provider {
        // Print mode with a JSON schema, every built-in and MCP tool
        // switched off, and none of the user's MCP servers loaded.
        Provider::ClaudeCode => {
            command
                .arg("-p")
                .arg(&prompt)
                .args(["--output-format", "json"])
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

    let output = tokio::time::timeout(TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| format!("{name} took too long to answer."))?
        .map_err(|err| format!("{name} failed: {err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() && provider != Provider::ClaudeCode {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim().lines().last().unwrap_or("no details");
        return Err(format!("{name} failed: {detail}"));
    }

    match provider {
        Provider::ClaudeCode => parse_claude_code_output(&stdout).map_err(|err| {
            // A failed run may print nothing useful on stdout.
            if stdout.trim().is_empty() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                format!("{name} failed: {}", stderr.trim().lines().last().unwrap_or("no details"))
            } else {
                err
            }
        }),
        _ => parse_explanation_json(&stdout),
    }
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

        let error = json!({"is_error": true, "result": "Not logged in"});
        assert!(parse_claude_code_output(&error.to_string()).unwrap_err().contains("Not logged in"));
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
