//! Trouble code explanations in the app: which AI services are ready (API
//! keys in the OS keychain, installed agent apps), and the explain-dtc
//! request that uses the one the user picked.
//!
//! Explanations an agent sends over MCP (`show_code_explanation`) arrive
//! through `bridge::mcp` instead; both reach the frontend as
//! `dtc-explanation` events.

use std::sync::Arc;

use obdium::{
    ai_providers::{self, Provider},
    explain::{self, ShownExplanation},
};
use serde::{Deserialize, Serialize};
use tauri::{async_runtime::spawn, Emitter, Listener, Manager, WebviewWindow};

use super::mcp_clients::locate_cli;

const KEYCHAIN_SERVICE: &str = "obdium";

fn keychain_entry(provider: Provider) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYCHAIN_SERVICE, &format!("{}-api-key", provider.id()))
        .map_err(|err| format!("Could not open the system keychain: {err}"))
}

fn load_key(provider: Provider) -> Option<String> {
    keychain_entry(provider)
        .ok()?
        .get_password()
        .ok()
        .filter(|key| !key.trim().is_empty())
}

fn locate_app(window: &WebviewWindow, provider: Provider) -> Option<(std::path::PathBuf, std::ffi::OsString)> {
    let home = window.app_handle().path().home_dir().ok()?;
    locate_cli(&home, provider.program()?)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProviderStatus {
    id: &'static str,
    name: &'static str,
    /// "api" (needs a key) or "app" (an installed agent app)
    kind: &'static str,
    model: Option<&'static str>,
    /// Ready to explain: a key is saved, or the app is installed and
    /// signed in.
    ready: bool,
    /// An installed app that needs signing in before it can explain.
    needs_sign_in: bool,
    /// The last 4 characters of a saved key, so the user can tell which.
    key_hint: Option<String>,
    key_url: Option<&'static str>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AiStatus {
    providers: Vec<ProviderStatus>,
    /// Set when saving or removing a key failed.
    error: Option<String>,
}

fn status(window: &WebviewWindow, error: Option<String>) -> AiStatus {
    let providers = Provider::ALL
        .into_iter()
        .map(|provider| {
            let key = provider.uses_key().then(|| load_key(provider)).flatten();
            let app = (!provider.uses_key())
                .then(|| locate_app(window, provider))
                .flatten();
            let needs_sign_in = app.as_ref().is_some_and(|(program, path)| {
                ai_providers::app_signed_in(provider, program, Some(path)) == Some(false)
            });
            let ready = if provider.uses_key() {
                key.is_some()
            } else {
                app.is_some() && !needs_sign_in
            };
            ProviderStatus {
                id: provider.id(),
                name: provider.name(),
                kind: if provider.uses_key() { "api" } else { "app" },
                model: provider.model(),
                ready,
                needs_sign_in,
                key_hint: key.map(|k| {
                    let tail: Vec<char> = k.chars().rev().take(4).collect();
                    format!("…{}", tail.into_iter().rev().collect::<String>())
                }),
                key_url: provider.key_url(),
            }
        })
        .collect();
    AiStatus { providers, error }
}

#[derive(Deserialize)]
struct KeyPayload {
    provider: String,
    key: Option<String>,
}

#[derive(Deserialize)]
struct ExplainPayload {
    code: String,
    provider: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ExplanationError {
    code: String,
    error: String,
}

pub fn listen_ai(window: &Arc<WebviewWindow>) {
    let w = Arc::clone(window);
    window.listen("get-ai-status", move |_| {
        let w = Arc::clone(&w);
        // Finding installed apps can ask the login shell for its PATH; keep
        // that off the event thread.
        std::thread::spawn(move || {
            let _ = w.emit("ai-status", status(&w, None));
        });
    });

    let w = Arc::clone(window);
    window.listen("set-api-key", move |event| {
        let result = serde_json::from_str::<KeyPayload>(event.payload())
            .map_err(|_| "Invalid request.".to_string())
            .and_then(|payload| {
                let provider = Provider::from_id(&payload.provider)
                    .filter(|p| p.uses_key())
                    .ok_or("Unknown AI service.")?;
                let key = payload.key.unwrap_or_default().trim().to_string();
                provider.check_key(&key)?;
                keychain_entry(provider)?
                    .set_password(&key)
                    .map_err(|err| format!("Could not save the key: {err}"))
            });
        let _ = w.emit("ai-status", status(&w, result.err()));
    });

    let w = Arc::clone(window);
    window.listen("clear-api-key", move |event| {
        let result = serde_json::from_str::<KeyPayload>(event.payload())
            .ok()
            .and_then(|payload| Provider::from_id(&payload.provider))
            .ok_or("Unknown AI service.".to_string())
            .and_then(keychain_entry)
            .and_then(|entry| match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(err) => Err(format!("Could not remove the key: {err}")),
            });
        let _ = w.emit("ai-status", status(&w, result.err()));
    });

    // Sign in to an installed agent app: it opens the user's browser, and
    // the new status is sent once they finish (or give up).
    let w = Arc::clone(window);
    window.listen("ai-sign-in", move |event| {
        let provider = serde_json::from_str::<KeyPayload>(event.payload())
            .ok()
            .and_then(|payload| Provider::from_id(&payload.provider));
        let w = Arc::clone(&w);

        spawn(async move {
            let result = match provider.and_then(|p| Some((p, locate_app(&w, p)?))) {
                Some((provider, (program, path))) => {
                    ai_providers::sign_in_app(provider, &program, Some(path)).await
                }
                None => Err("That app isn't installed on this computer.".to_string()),
            };
            // Checking the status runs the app again; keep it off the
            // async runtime.
            std::thread::spawn(move || {
                let _ = w.emit("ai-status", status(&w, result.err()));
            });
        });
    });

    // Explain one code with the AI service the user picked.
    let w = Arc::clone(window);
    window.listen("explain-dtc", move |event| {
        let Ok(payload) = serde_json::from_str::<ExplainPayload>(event.payload()) else {
            return;
        };
        let w = Arc::clone(&w);

        spawn(async move {
            let code = payload.code.trim().to_ascii_uppercase();
            let fail = |error: String| {
                let _ = w.emit(
                    "dtc-explanation-error",
                    ExplanationError { code: code.clone(), error },
                );
            };

            if explain::offline_explanation(&code).is_none() {
                return fail(format!("'{code}' is not a trouble code."));
            }
            let Some(provider) = Provider::from_id(&payload.provider) else {
                return fail("Pick an AI service in Settings first.".into());
            };

            let request = explain::request_for(&code);
            // Show the explanation as it is written.
            let on_partial = |partial: serde_json::Value| {
                let _ = w.emit(
                    "dtc-explanation-partial",
                    serde_json::json!({ "code": request.code, "explanation": partial }),
                );
            };
            let result = if provider.uses_key() {
                match load_key(provider) {
                    Some(key) => {
                        ai_providers::explain_with_key(provider, &key, &request, &on_partial).await
                    }
                    None => Err(format!("Add your {} API key first.", provider.name())),
                }
            } else {
                match locate_app(&w, provider) {
                    Some((program, path)) => {
                        ai_providers::explain_with_app(
                            provider,
                            &program,
                            Some(path),
                            &request,
                            &on_partial,
                        )
                        .await
                    }
                    None => Err(format!("{} isn't installed on this computer.", provider.name())),
                }
            };

            match result {
                Ok(explanation) => {
                    let _ = w.emit(
                        "dtc-explanation",
                        ShownExplanation {
                            code: request.code,
                            source: provider.id().into(),
                            by: Some(provider.credit()),
                            explanation,
                        },
                    );
                }
                Err(error) => fail(error),
            }
        });
    });
}
