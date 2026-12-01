//! One-switch setup for AI agents: registers (or removes) OBDium's MCP server
//! in each agent app's own configuration, so the user never has to copy and
//! paste a config snippet.
//!
//! Only the `obdium` entry is ever added, changed or removed. A config file
//! that cannot be parsed is left untouched and reported as an error.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Serialize;
use serde_json::{json, Map, Value};

/// Name OBDium registers itself under in every agent's config.
const SERVER_NAME: &str = "obdium";

/// Where agent apps keep their settings on this machine.
#[derive(Clone, Debug)]
pub struct ClientDirs {
    /// The user's home folder.
    pub home: PathBuf,
    /// Per-user app config folder (`%APPDATA%`, `~/Library/Application
    /// Support` or `~/.config`).
    pub config: PathBuf,
    /// Per-user local data folder (`%LOCALAPPDATA%` on Windows).
    pub local: PathBuf,
    /// Claude Code's `.claude.json`, where it keeps user-level servers.
    pub claude_code_config: PathBuf,
}

impl ClientDirs {
    pub fn new(home: PathBuf, config: PathBuf, local: PathBuf) -> Self {
        // Claude Code keeps `.claude.json` in the folder named by
        // `CLAUDE_CONFIG_DIR` when that is set, and in the home folder
        // otherwise.
        let claude_code_config = match std::env::var_os("CLAUDE_CONFIG_DIR") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir).join(".claude.json"),
            _ => home.join(".claude.json"),
        };

        Self {
            home,
            config,
            local,
            claude_code_config,
        }
    }
}

/// What the Agent screen shows for one agent app.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClientState {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether the app looks installed for this user.
    pub detected: bool,
    /// Whether the app currently has an `obdium` server entry.
    pub enabled: bool,
}

/// How an app stores its MCP servers.
enum Store {
    /// Claude Code: changed through its own CLI, because it rewrites its
    /// config file while running and a direct edit could be lost.
    ClaudeCode,
    /// A JSON file with a map of servers under `section`.
    Json {
        file: fn(&ClientDirs) -> PathBuf,
        section: &'static str,
        entry: fn(&str) -> Value,
        /// Pulls the server URL back out of an existing entry.
        url_of: fn(&Value) -> Option<&str>,
    },
    /// Codex CLI: a `[mcp_servers.<name>]` table in a TOML file.
    CodexToml { file: fn(&ClientDirs) -> PathBuf },
}

struct Client {
    id: &'static str,
    name: &'static str,
    /// Whether the app has been set up for this user.
    detected: fn(&ClientDirs) -> bool,
    store: Store,
}

const CLIENTS: &[Client] = &[
    Client {
        id: "claude-code",
        name: "CLAUDE CODE",
        detected: |dirs| dirs.home.join(".claude").is_dir(),
        store: Store::ClaudeCode,
    },
    Client {
        id: "claude-desktop",
        name: "CLAUDE DESKTOP",
        detected: |dirs| claude_desktop_dir(dirs).is_some(),
        store: Store::Json {
            file: |dirs| {
                claude_desktop_dir(dirs)
                    .unwrap_or_else(|| dirs.config.join("Claude"))
                    .join("claude_desktop_config.json")
            },
            section: "mcpServers",
            // Claude Desktop's config file only launches local commands, so
            // the HTTP server is reached through the mcp-remote bridge.
            entry: |url| json!({ "command": "npx", "args": ["-y", "mcp-remote", url] }),
            url_of: |entry| entry["args"].as_array()?.last()?.as_str(),
        },
    },
    Client {
        id: "cursor",
        name: "CURSOR",
        detected: |dirs| dirs.home.join(".cursor").is_dir(),
        store: Store::Json {
            file: |dirs| dirs.home.join(".cursor").join("mcp.json"),
            section: "mcpServers",
            entry: |url| json!({ "url": url }),
            url_of: |entry| entry["url"].as_str(),
        },
    },
    Client {
        id: "vscode",
        name: "VS CODE",
        detected: |dirs| dirs.config.join("Code").join("User").is_dir(),
        store: Store::Json {
            file: |dirs| dirs.config.join("Code").join("User").join("mcp.json"),
            section: "servers",
            entry: |url| json!({ "type": "http", "url": url }),
            url_of: |entry| entry["url"].as_str(),
        },
    },
    Client {
        id: "codex",
        name: "CODEX CLI",
        detected: |dirs| dirs.home.join(".codex").is_dir(),
        store: Store::CodexToml {
            file: |dirs| dirs.home.join(".codex").join("config.toml"),
        },
    },
    Client {
        id: "gemini",
        name: "GEMINI CLI",
        detected: |dirs| dirs.home.join(".gemini").is_dir(),
        store: Store::Json {
            file: |dirs| dirs.home.join(".gemini").join("settings.json"),
            section: "mcpServers",
            entry: |url| json!({ "httpUrl": url }),
            url_of: |entry| entry["httpUrl"].as_str(),
        },
    },
];

/// The state of every supported agent app.
pub fn list(dirs: &ClientDirs) -> Vec<ClientState> {
    CLIENTS
        .iter()
        .map(|client| ClientState {
            id: client.id,
            name: client.name,
            detected: (client.detected)(dirs),
            enabled: registered_url(client, dirs).is_some(),
        })
        .collect()
}

/// Adds (`enabled`) or removes OBDium's server entry for one agent app.
pub fn set(dirs: &ClientDirs, id: &str, enabled: bool, url: &str) -> Result<(), String> {
    let client = CLIENTS
        .iter()
        .find(|client| client.id == id)
        .ok_or_else(|| format!("Unknown agent '{id}'"))?;

    apply(client, dirs, enabled.then_some(url)).map_err(|err| format!("{}: {err}", client.name))
}

/// Points every agent that already has an OBDium entry at `url`. Called when
/// the server starts, in case the port changed since the switch was flipped.
/// Returns one message per agent that could not be updated.
pub fn resync(dirs: &ClientDirs, url: &str) -> Vec<String> {
    CLIENTS
        .iter()
        .filter(|client| registered_url(client, dirs).is_some_and(|registered| registered != url))
        .filter_map(|client| {
            apply(client, dirs, Some(url))
                .err()
                .map(|err| format!("{}: {err}", client.name))
        })
        .collect()
}

/// The URL an app currently has registered for OBDium, if any.
fn registered_url(client: &Client, dirs: &ClientDirs) -> Option<String> {
    match &client.store {
        Store::ClaudeCode => {
            let config = read_json(&dirs.claude_code_config).ok()?;
            config["mcpServers"][SERVER_NAME]["url"]
                .as_str()
                .map(str::to_string)
        }
        Store::Json {
            file,
            section,
            url_of,
            ..
        } => {
            let config = read_json(&file(dirs)).ok()?;
            let entry = config.get(section)?.get(SERVER_NAME)?;
            // An entry in a shape we do not recognise still counts as present.
            Some(url_of(entry).unwrap_or_default().to_string())
        }
        Store::CodexToml { file } => {
            let config = read_toml(&file(dirs)).ok()?;
            let entry = config.get("mcp_servers")?.get(SERVER_NAME)?;
            Some(
                entry
                    .get("url")
                    .and_then(|url| url.as_str())
                    .unwrap_or_default()
                    .to_string(),
            )
        }
    }
}

/// Writes the entry for `url`, or removes it when `url` is `None`.
fn apply(client: &Client, dirs: &ClientDirs, url: Option<&str>) -> Result<(), String> {
    match &client.store {
        Store::ClaudeCode => {
            // `claude mcp add` refuses to overwrite, so always clear first.
            let removed = claude(
                &dirs.home,
                &["mcp", "remove", "--scope", "user", SERVER_NAME],
            );
            match url {
                Some(url) => claude(
                    &dirs.home,
                    &[
                        "mcp",
                        "add",
                        "--transport",
                        "http",
                        "--scope",
                        "user",
                        SERVER_NAME,
                        url,
                    ],
                ),
                // Removing something that is already gone is not a failure.
                None if registered_url(client, dirs).is_none() => Ok(()),
                None => removed,
            }
        }
        Store::Json {
            file,
            section,
            entry,
            ..
        } => {
            let path = file(dirs);
            let mut config = read_json(&path)?;
            let root = config
                .as_object_mut()
                .ok_or_else(|| format!("{} is not a JSON object", path.display()))?;

            match url {
                Some(url) => {
                    let servers = root
                        .entry(*section)
                        .or_insert_with(|| Value::Object(Map::new()))
                        .as_object_mut()
                        .ok_or_else(|| {
                            format!("\"{section}\" in {} is not an object", path.display())
                        })?;
                    servers.insert(SERVER_NAME.to_string(), entry(url));
                }
                None => {
                    let Some(servers) = root.get_mut(*section).and_then(Value::as_object_mut)
                    else {
                        return Ok(());
                    };
                    if servers.shift_remove(SERVER_NAME).is_none() {
                        return Ok(());
                    }
                }
            }

            let text = serde_json::to_string_pretty(&config).map_err(|err| err.to_string())?;
            write_file(&path, &format!("{text}\n"))
        }
        Store::CodexToml { file } => {
            let path = file(dirs);
            let mut config = read_toml(&path)?;

            match url {
                Some(url) => {
                    let servers = config
                        .entry("mcp_servers")
                        .or_insert(toml_edit::table())
                        .as_table_mut()
                        .ok_or_else(|| {
                            format!("\"mcp_servers\" in {} is not a table", path.display())
                        })?;
                    // Keep `[mcp_servers]` itself out of the file; only
                    // `[mcp_servers.obdium]` should appear.
                    servers.set_implicit(true);

                    let mut entry = toml_edit::Table::new();
                    entry["url"] = toml_edit::value(url);
                    servers.insert(SERVER_NAME, toml_edit::Item::Table(entry));
                }
                None => {
                    let Some(servers) = config
                        .get_mut("mcp_servers")
                        .and_then(|servers| servers.as_table_mut())
                    else {
                        return Ok(());
                    };
                    if servers.remove(SERVER_NAME).is_none() {
                        return Ok(());
                    }
                }
            }

            write_file(&path, &config.to_string())
        }
    }
}

/// The folder holding Claude Desktop's `claude_desktop_config.json`, if the
/// app has been set up for this user.
///
/// On Windows this depends on how the app was installed, so the candidates
/// are tried newest layout first. A folder the app has moved its data out of
/// (it leaves a `.user-data-left` marker behind) is ignored.
fn claude_desktop_dir(dirs: &ClientDirs) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    // Current Windows builds: %LOCALAPPDATA%\Claude-Data\<package>\
    candidates.extend(subfolders(&dirs.local.join("Claude-Data")));
    // Older Microsoft Store builds: the package's private copy of %APPDATA%.
    candidates.extend(
        subfolders(&dirs.local.join("Packages"))
            .into_iter()
            .filter(|package| {
                package
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("Claude_"))
            })
            .map(|package| package.join("LocalCache").join("Roaming").join("Claude")),
    );
    // Everything else: the regular per-user config folder.
    candidates.push(dirs.config.join("Claude"));

    let in_use: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|folder| folder.is_dir() && !data_moved_away(folder))
        .collect();

    in_use
        .iter()
        .find(|folder| folder.join("claude_desktop_config.json").is_file())
        .or(in_use.first())
        .cloned()
}

fn subfolders(parent: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };

    let mut folders: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders
}

fn data_moved_away(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".user-data-left")
        })
    })
}

/// Builds the command that runs Claude Code's `claude` tool.
fn claude_command(home: &Path) -> Command {
    // On Windows `claude` may be a .cmd shim, which only `cmd` can launch.
    // Apps there inherit the user's PATH, so no searching is needed.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let _ = home;
        let mut command = Command::new("cmd");
        command
            .args(["/C", "claude"])
            .creation_flags(CREATE_NO_WINDOW);
        command
    }

    // On macOS and Linux an app opened from the dock or a launcher does not
    // get the PATH the user's terminal has, so look for `claude` in that
    // PATH too, and hand it to the tool so it can find `node` if it needs it.
    #[cfg(not(windows))]
    {
        let folders = tool_search_folders(home);
        let program = find_program(&folders, "claude").unwrap_or_else(|| "claude".into());

        let mut command = Command::new(program);
        if let Ok(path) = std::env::join_paths(&folders) {
            command.env("PATH", path);
        }
        command
    }
}

/// Every folder worth searching for a command line tool: this process's
/// PATH, the PATH of the user's login shell, then the usual install spots.
#[cfg_attr(windows, allow(dead_code))]
fn tool_search_folders(home: &Path) -> Vec<PathBuf> {
    static SHELL_PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

    let own = std::env::var_os("PATH").unwrap_or_default();
    let shell = SHELL_PATH.get_or_init(login_shell_path).clone();

    let usual = [
        home.join(".local").join("bin"),
        home.join(".claude").join("local"),
        home.join(".claude").join("bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        home.join(".npm-global").join("bin"),
        home.join(".bun").join("bin"),
        home.join(".volta").join("bin"),
    ];

    merge_folders(
        std::env::split_paths(&own)
            .chain(shell.iter().flat_map(std::env::split_paths))
            .chain(usual),
    )
}

/// Asks the user's login shell for its PATH. The value is wrapped in markers
/// because shell start-up files often print text of their own.
#[cfg_attr(windows, allow(dead_code))]
fn login_shell_path() -> Option<String> {
    let shell = std::env::var_os("SHELL")?;
    let output = Command::new(shell)
        .args([
            "-ilc",
            "printf '%s%s%s' __OBDIUM_PATH_START__ \"$PATH\" __OBDIUM_PATH_END__",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;

    between_markers(&String::from_utf8_lossy(&output.stdout))
}

#[cfg_attr(windows, allow(dead_code))]
fn between_markers(text: &str) -> Option<String> {
    const START: &str = "__OBDIUM_PATH_START__";
    const END: &str = "__OBDIUM_PATH_END__";

    let from = text.rfind(START)? + START.len();
    let length = text[from..].find(END)?;
    let value = text[from..from + length].trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// Drops empty and repeated folders, keeping the first of each.
#[cfg_attr(windows, allow(dead_code))]
fn merge_folders(folders: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut merged: Vec<PathBuf> = Vec::new();
    for folder in folders {
        if !folder.as_os_str().is_empty() && !merged.contains(&folder) {
            merged.push(folder);
        }
    }
    merged
}

/// The first of `folders` that contains a file called `name`.
#[cfg_attr(windows, allow(dead_code))]
fn find_program(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    folders
        .iter()
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}

/// Finds an installed command line tool, searching the same folders as agent
/// setup, and returns it with the PATH to run it with (some tools need to
/// find `node`).
pub fn locate_cli(home: &Path, name: &str) -> Option<(PathBuf, std::ffi::OsString)> {
    let folders = tool_search_folders(home);
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd"), name.to_string()]
    } else {
        vec![name.to_string()]
    };
    let program = names.iter().find_map(|n| find_program(&folders, n))?;
    let path = std::env::join_paths(&folders).ok()?;
    Some((program, path))
}

/// Runs the `claude` command line tool and returns its error output on failure.
fn claude(home: &Path, args: &[&str]) -> Result<(), String> {
    let output = claude_command(home)
        .args(args)
        .output()
        .map_err(|err| format!("could not run the claude command: {err}"))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let message = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    Err(if message.is_empty() {
        "the claude command failed".to_string()
    } else {
        message.to_string()
    })
}

/// Reads a JSON config. A missing or empty file is an empty object; a file
/// that does not parse is an error, so it is never overwritten.
fn read_json(path: &Path) -> Result<Value, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("could not read {}: {err}", path.display())),
    };

    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }

    serde_json::from_str(text).map_err(|err| {
        format!(
            "{} is not plain JSON ({err}), so it was left unchanged",
            path.display()
        )
    })
}

fn read_toml(path: &Path) -> Result<toml_edit::DocumentMut, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("could not read {}: {err}", path.display())),
    };

    text.parse().map_err(|err| {
        format!(
            "{} is not valid TOML ({err}), so it was left unchanged",
            path.display()
        )
    })
}

/// Replaces `path` in one step, so a crash cannot leave a half-written config.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let describe = |err: std::io::Error| format!("could not write {}: {err}", path.display());

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(describe)?;
    }

    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".obdium-tmp");
    let temporary = PathBuf::from(temporary);

    fs::write(&temporary, text).map_err(describe)?;
    fs::rename(&temporary, path).map_err(|err| {
        let _ = fs::remove_file(&temporary);
        describe(err)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:8765/mcp";

    /// Fresh home/config folders with every file-based app "installed".
    fn sandbox(name: &str) -> ClientDirs {
        let root = std::env::temp_dir().join(format!("obdium-mcp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        let dirs = ClientDirs {
            home: root.join("home"),
            config: root.join("config"),
            local: root.join("local"),
            // Never the real one: tests must not reach the claude CLI.
            claude_code_config: root.join("home").join(".claude.json"),
        };
        for folder in [
            dirs.home.join(".claude"),
            dirs.home.join(".cursor"),
            dirs.home.join(".codex"),
            dirs.home.join(".gemini"),
            dirs.config.join("Claude"),
            dirs.config.join("Code").join("User"),
        ] {
            fs::create_dir_all(folder).unwrap();
        }
        dirs
    }

    fn state(dirs: &ClientDirs, id: &str) -> ClientState {
        list(dirs).into_iter().find(|c| c.id == id).unwrap()
    }

    #[test]
    fn switch_on_then_off_for_every_file_based_agent() {
        let dirs = sandbox("roundtrip");

        for id in ["claude-desktop", "cursor", "vscode", "codex", "gemini"] {
            assert!(state(&dirs, id).detected, "{id} should be detected");
            assert!(!state(&dirs, id).enabled, "{id} should start off");

            set(&dirs, id, true, URL).unwrap();
            assert!(state(&dirs, id).enabled, "{id} should be on");

            set(&dirs, id, false, URL).unwrap();
            assert!(!state(&dirs, id).enabled, "{id} should be off again");

            // Switching off twice is fine.
            set(&dirs, id, false, URL).unwrap();
        }
    }

    #[test]
    fn writes_the_shape_each_agent_expects() {
        let dirs = sandbox("shapes");
        for id in ["claude-desktop", "cursor", "vscode", "codex", "gemini"] {
            set(&dirs, id, true, URL).unwrap();
        }

        let json = |path: PathBuf| read_json(&path).unwrap();

        assert_eq!(
            json(dirs.home.join(".cursor/mcp.json")),
            json!({ "mcpServers": { "obdium": { "url": URL } } })
        );
        assert_eq!(
            json(dirs.config.join("Code/User/mcp.json")),
            json!({ "servers": { "obdium": { "type": "http", "url": URL } } })
        );
        assert_eq!(
            json(dirs.home.join(".gemini/settings.json")),
            json!({ "mcpServers": { "obdium": { "httpUrl": URL } } })
        );
        assert_eq!(
            json(dirs.config.join("Claude/claude_desktop_config.json")),
            json!({ "mcpServers": { "obdium": {
                "command": "npx", "args": ["-y", "mcp-remote", URL]
            } } })
        );
        assert_eq!(
            fs::read_to_string(dirs.home.join(".codex/config.toml")).unwrap(),
            format!("[mcp_servers.obdium]\nurl = \"{URL}\"\n")
        );
    }

    #[test]
    fn leaves_the_rest_of_a_config_alone() {
        let dirs = sandbox("preserve");

        let cursor = dirs.home.join(".cursor/mcp.json");
        fs::write(
            &cursor,
            r#"{"zeta": 1, "mcpServers": {"other": {"url": "https://example.com"}}, "alpha": 2}"#,
        )
        .unwrap();

        let codex = dirs.home.join(".codex/config.toml");
        let codex_before = "# my settings\nmodel = \"gpt\"\n\n[mcp_servers.other]\nurl = \"https://example.com\"\n";
        fs::write(&codex, codex_before).unwrap();

        set(&dirs, "cursor", true, URL).unwrap();
        set(&dirs, "codex", true, URL).unwrap();

        let written = fs::read_to_string(&cursor).unwrap();
        let order: Vec<usize> = ["zeta", "mcpServers", "other", "obdium", "alpha"]
            .iter()
            .map(|key| written.find(&format!("\"{key}\"")).unwrap())
            .collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{written}");
        assert!(fs::read_to_string(&codex)
            .unwrap()
            .starts_with(codex_before));

        set(&dirs, "cursor", false, URL).unwrap();
        set(&dirs, "codex", false, URL).unwrap();

        assert_eq!(
            read_json(&cursor).unwrap(),
            json!({"zeta": 1, "mcpServers": {"other": {"url": "https://example.com"}}, "alpha": 2})
        );
        assert_eq!(fs::read_to_string(&codex).unwrap(), codex_before);
    }

    #[test]
    fn refuses_to_touch_a_config_it_cannot_parse() {
        let dirs = sandbox("unparsable");
        let path = dirs.config.join("Code/User/mcp.json");
        let with_comments = "{\n  // my servers\n  \"servers\": {}\n}\n";
        fs::write(&path, with_comments).unwrap();

        let error = set(&dirs, "vscode", true, URL).unwrap_err();
        assert!(error.contains("left unchanged"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), with_comments);
    }

    #[test]
    fn resync_updates_only_agents_that_are_switched_on() {
        let dirs = sandbox("resync");
        set(&dirs, "cursor", true, URL).unwrap();

        let new_url = "http://127.0.0.1:9000/mcp";
        assert!(resync(&dirs, new_url).is_empty());

        assert_eq!(
            read_json(&dirs.home.join(".cursor/mcp.json")).unwrap()["mcpServers"]["obdium"]["url"],
            new_url
        );
        assert!(!dirs.home.join(".gemini/settings.json").exists());
    }

    #[test]
    fn an_app_that_was_never_run_is_not_detected() {
        let dirs = sandbox("missing");
        fs::remove_dir_all(dirs.home.join(".gemini")).unwrap();
        assert!(!state(&dirs, "gemini").detected);
    }

    #[test]
    fn finds_claude_desktop_in_its_windows_data_folder() {
        let dirs = sandbox("desktop-windows");

        // What a current Windows install looks like: the old roaming folder
        // only holds a "data moved" marker and the real one is elsewhere.
        fs::write(dirs.config.join("Claude/.user-data-left.claude_abc"), "").unwrap();
        let data = dirs.local.join("Claude-Data/claude_abc");
        fs::create_dir_all(&data).unwrap();
        fs::write(
            data.join("claude_desktop_config.json"),
            r#"{"mcpServers": {"other": {"command": "x"}}, "preferences": {}}"#,
        )
        .unwrap();

        assert!(state(&dirs, "claude-desktop").detected);
        set(&dirs, "claude-desktop", true, URL).unwrap();

        let written = read_json(&data.join("claude_desktop_config.json")).unwrap();
        assert_eq!(written["mcpServers"]["obdium"]["args"][2], URL);
        assert_eq!(written["mcpServers"]["other"]["command"], "x");
        assert!(written.get("preferences").is_some());
        assert!(!dirs
            .config
            .join("Claude/claude_desktop_config.json")
            .exists());
    }

    #[test]
    fn claude_desktop_is_not_detected_from_a_leftover_folder_alone() {
        let dirs = sandbox("desktop-leftover");
        fs::write(dirs.config.join("Claude/.user-data-left.claude_abc"), "").unwrap();

        assert!(!state(&dirs, "claude-desktop").detected);
    }

    #[test]
    fn reads_the_shell_path_from_between_its_markers() {
        let noisy =
            "Welcome back!\n__OBDIUM_PATH_START__/usr/bin:/home/me/.local/bin__OBDIUM_PATH_END__\n";
        assert_eq!(
            between_markers(noisy).as_deref(),
            Some("/usr/bin:/home/me/.local/bin")
        );
        assert_eq!(between_markers("no markers here"), None);
        assert_eq!(
            between_markers("__OBDIUM_PATH_START____OBDIUM_PATH_END__"),
            None
        );
    }

    #[test]
    fn finds_a_tool_in_the_first_folder_that_has_it() {
        let dirs = sandbox("find-program");
        let first = dirs.home.join("first");
        let second = dirs.home.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(second.join("claude"), "").unwrap();

        let folders = merge_folders([
            first.clone(),
            PathBuf::new(),
            second.clone(),
            first.clone(),
            second.clone(),
        ]);
        assert_eq!(folders, vec![first, second.clone()]);
        assert_eq!(
            find_program(&folders, "claude"),
            Some(second.join("claude"))
        );
        assert_eq!(find_program(&folders, "missing"), None);
    }
}
