use super::*;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct CodexProvider {
    path: PathBuf,
}

impl CodexProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Provider for CodexProvider {
    fn info(&self) -> ProviderInfo {
        let sessions_dir = self.path.join("sessions");
        let config_file = self.path.join("config.toml");
        let agents_md = self.path.join("AGENTS.md");
        let agents_override = self.path.join("AGENTS.override.md");
        let rules_dir = self.path.join("rules");

        // Check config.toml for MCP servers (shown as "skills")
        let has_mcp_servers = if config_file.exists() {
            let content = fs::read_to_string(&config_file).unwrap_or_default();
            content.contains("[mcp_servers")
        } else {
            false
        };

        ProviderInfo {
            id: "codex".to_string(),
            name: "Codex CLI".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: sessions_dir.exists(),
                has_instructions: agents_md.exists() || agents_override.exists(),
                has_config: config_file.exists(),
                has_skills: has_mcp_servers,
                has_plans: false,
                has_hooks: false,
                has_commands: false,
                has_rules: rules_dir.exists(),
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let sessions_dir = self.path.join("sessions");
        let mut sessions = Vec::new();

        if !sessions_dir.exists() {
            return Ok(sessions);
        }

        // Walk sessions/YYYY/MM/DD/rollout-*.jsonl
        for entry in WalkDir::new(&sessions_dir)
            .min_depth(1)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let file_path = entry.path();
            if !file_path.is_file() {
                continue;
            }

            let filename = file_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("");

            if !filename.ends_with(".jsonl") {
                continue;
            }

            let session_id = file_path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            // Derive project/date from directory structure (YYYY/MM/DD)
            let project = file_path
                .parent()
                .map(|p| {
                    p.strip_prefix(&sessions_dir)
                        .unwrap_or(p)
                        .to_string_lossy()
                        .to_string()
                })
                .unwrap_or_default();

            let metadata = fs::metadata(file_path)?;
            let size_bytes = metadata.len();

            let (first_message, timestamp, message_count) =
                parse_codex_session_summary(file_path).unwrap_or((None, None, 0));

            sessions.push(SessionEntry {
                id: session_id,
                path: file_path.to_string_lossy().to_string(),
                project,
                timestamp,
                first_message,
                message_count,
                size_bytes,
            });
        }

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        load_codex_session(Path::new(path))
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        let mut instructions = Vec::new();

        // AGENTS.override.md takes precedence
        let override_md = self.path.join("AGENTS.override.md");
        if override_md.exists() {
            let content = fs::read_to_string(&override_md)?;
            if !content.trim().is_empty() {
                instructions.push(InstructionEntry {
                    name: "AGENTS.override.md".to_string(),
                    path: override_md.to_string_lossy().to_string(),
                    content,
                    scope: "global".to_string(),
                    description: Some("Global Codex override instructions".to_string()),
                    frontmatter: HashMap::new(),
                });
            }
        }

        // AGENTS.md (only used if override doesn't exist)
        let agents_md = self.path.join("AGENTS.md");
        if agents_md.exists() {
            let content = fs::read_to_string(&agents_md)?;
            if !content.trim().is_empty() {
                instructions.push(InstructionEntry {
                    name: "AGENTS.md".to_string(),
                    path: agents_md.to_string_lossy().to_string(),
                    content,
                    scope: "global".to_string(),
                    description: Some("Global Codex instructions".to_string()),
                    frontmatter: HashMap::new(),
                });
            }
        }

        Ok(instructions)
    }

    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>> {
        let config_path = self.path.join("config.toml");
        if config_path.exists() {
            Ok(fs::read_to_string(&config_path)?)
        } else {
            Ok(String::new())
        }
    }

    fn list_rules(&self) -> Result<Vec<RuleEntry>, Box<dyn std::error::Error>> {
        let rules_dir = self.path.join("rules");
        let mut rules = Vec::new();

        if !rules_dir.exists() {
            return Ok(rules);
        }

        for entry in WalkDir::new(&rules_dir)
            .min_depth(1)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }

            let content = fs::read_to_string(path).unwrap_or_default();
            let name = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown")
                .to_string();

            let description = content.lines().next().map(|l| {
                let l = l.trim();
                if l.starts_with('#') {
                    l.trim_start_matches('#').trim().to_string()
                } else {
                    l.to_string()
                }
            });

            rules.push(RuleEntry {
                name,
                path: path.to_string_lossy().to_string(),
                content,
                description,
            });
        }

        rules.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(rules)
    }

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        let config_path = self.path.join("config.toml");
        let mut skills = Vec::new();

        if !config_path.exists() {
            return Ok(skills);
        }

        let content = fs::read_to_string(&config_path)?;
        let toml_value: toml::Value = toml::from_str(&content)?;

        if let Some(mcp_servers) = toml_value.get("mcp_servers").and_then(|v| v.as_table()) {
            for (name, server_config) in mcp_servers {
                let command = server_config
                    .get("command")
                    .and_then(|c| c.as_str())
                    .unwrap_or("")
                    .to_string();

                let args = server_config
                    .get("args")
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();

                let enabled = server_config
                    .get("enabled")
                    .and_then(|e| e.as_bool())
                    .unwrap_or(true);

                let description = if !command.is_empty() {
                    let status = if enabled { "" } else { " [disabled]" };
                    Some(format!("MCP Server: {} {}{}", command, args, status).trim().to_string())
                } else {
                    Some("MCP Server".to_string())
                };

                let skill_content = toml::to_string_pretty(server_config).unwrap_or_default();

                let mut frontmatter = HashMap::new();
                frontmatter.insert("type".to_string(), "mcp_server".to_string());
                if !command.is_empty() {
                    frontmatter.insert("command".to_string(), command);
                }
                if !enabled {
                    frontmatter.insert("enabled".to_string(), "false".to_string());
                }

                skills.push(SkillEntry {
                    name: name.clone(),
                    path: config_path.to_string_lossy().to_string(),
                    description,
                    content: skill_content,
                    frontmatter,
                });
            }
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }
}

// --- Codex-specific helpers ---

fn safe_truncate(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn parse_codex_session_summary(
    path: &Path,
) -> Result<(Option<String>, Option<String>, usize), Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut first_user_message: Option<String> = None;
    let mut first_timestamp: Option<String> = None;
    let mut message_count: usize = 0;

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        // Extract timestamp from RolloutLine wrapper
        if first_timestamp.is_none() {
            if let Some(ts) = value.get("timestamp").and_then(|t| t.as_str()) {
                first_timestamp = Some(ts.to_string());
            }
        }

        let line_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let payload = value.get("payload");

        match line_type {
            "event_msg" => {
                if let Some(p) = payload {
                    let event_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    match event_type {
                        "user_message" => {
                            message_count += 1;
                            if first_user_message.is_none() {
                                if let Some(msg) = p.get("message").and_then(|m| m.as_str()) {
                                    if !msg.is_empty() {
                                        first_user_message = Some(truncate_message(msg, 200));
                                    }
                                }
                            }
                        }
                        "agent_message" => {
                            message_count += 1;
                        }
                        _ => {}
                    }
                }
            }
            "response_item" => {
                if let Some(p) = payload {
                    let item_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    if item_type == "message" {
                        message_count += 1;
                        let role = p.get("role").and_then(|r| r.as_str()).unwrap_or("");
                        if first_user_message.is_none() && role == "user" {
                            let text = extract_content_items_text(p);
                            if !text.is_empty() {
                                first_user_message = Some(truncate_message(&text, 200));
                            }
                        }
                    }
                }
            }
            _ => {
                // Legacy format fallback: bare objects without RolloutLine wrapper
                let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");
                if role == "user" || role == "assistant" {
                    message_count += 1;
                    if first_user_message.is_none() && role == "user" {
                        let text = extract_content_items_text(&value);
                        if !text.is_empty() {
                            first_user_message = Some(truncate_message(&text, 200));
                        }
                    }
                }
            }
        }

        if message_count > 100 && first_user_message.is_some() {
            break;
        }
    }

    Ok((first_user_message, first_timestamp, message_count))
}

/// Extract text from a ResponseItem's content array (input_text / output_text items)
fn extract_content_items_text(item: &serde_json::Value) -> String {
    if let Some(arr) = item.get("content").and_then(|c| c.as_array()) {
        let texts: Vec<String> = arr
            .iter()
            .filter_map(|ci| {
                let ci_type = ci.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if ci_type == "input_text" || ci_type == "output_text" || ci_type == "text" {
                    ci.get("text").and_then(|t| t.as_str()).map(String::from)
                } else {
                    None
                }
            })
            .collect();
        return texts.join("\n");
    }
    // Fallback: try content as string
    if let Some(s) = item.get("content").and_then(|c| c.as_str()) {
        return s.to_string();
    }
    String::new()
}

fn truncate_message(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", safe_truncate(s, max))
    } else {
        s.to_string()
    }
}

fn truncate_preview(v: &serde_json::Value, max: usize) -> String {
    let s = if v.is_string() {
        v.as_str().unwrap_or("").to_string()
    } else {
        serde_json::to_string_pretty(v).unwrap_or_default()
    };
    truncate_message(&s, max)
}

fn load_codex_session(
    path: &Path,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut messages = Vec::new();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let timestamp = value
            .get("timestamp")
            .and_then(|t| t.as_str())
            .map(String::from);

        let line_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let payload = value.get("payload");

        match line_type {
            "event_msg" => {
                if let Some(p) = payload {
                    let event_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    match event_type {
                        "user_message" => {
                            let msg = p.get("message").and_then(|m| m.as_str()).unwrap_or("");
                            if !msg.is_empty() {
                                messages.push(SessionMessage {
                                    role: "user".to_string(),
                                    content: msg.to_string(),
                                    timestamp: timestamp.clone(),
                                    message_type: "text".to_string(),
                                    tool_use: None,
                                    tool_result: None,
                                });
                            }
                        }
                        "agent_message" => {
                            let msg = p.get("message").and_then(|m| m.as_str()).unwrap_or("");
                            if !msg.is_empty() {
                                messages.push(SessionMessage {
                                    role: "assistant".to_string(),
                                    content: msg.to_string(),
                                    timestamp: timestamp.clone(),
                                    message_type: "text".to_string(),
                                    tool_use: None,
                                    tool_result: None,
                                });
                            }
                        }
                        "exec_command_begin" => {
                            let cmd = p.get("command")
                                .and_then(|c| c.as_array())
                                .map(|arr| arr.iter()
                                    .filter_map(|v| v.as_str())
                                    .collect::<Vec<_>>()
                                    .join(" "))
                                .or_else(|| p.get("command").and_then(|c| c.as_str()).map(String::from))
                                .unwrap_or_else(|| "shell".to_string());
                            messages.push(SessionMessage {
                                role: "assistant".to_string(),
                                content: String::new(),
                                timestamp: timestamp.clone(),
                                message_type: "tool_use".to_string(),
                                tool_use: Some(ToolUseInfo {
                                    name: "shell".to_string(),
                                    input_preview: truncate_message(&cmd, 500),
                                }),
                                tool_result: None,
                            });
                        }
                        "exec_command_end" => {
                            let output = p.get("aggregated_output")
                                .and_then(|o| o.as_str())
                                .unwrap_or("");
                            let exit_code = p.get("exit_code")
                                .and_then(|e| e.as_i64())
                                .map(|c| format!(" (exit {})", c))
                                .unwrap_or_default();
                            if !output.is_empty() {
                                messages.push(SessionMessage {
                                    role: "assistant".to_string(),
                                    content: String::new(),
                                    timestamp: timestamp.clone(),
                                    message_type: "tool_result".to_string(),
                                    tool_use: None,
                                    tool_result: Some(truncate_message(
                                        &format!("{}{}", output, exit_code),
                                        2000,
                                    )),
                                });
                            }
                        }
                        _ => {} // Skip turn_started, turn_complete, token_count, etc.
                    }
                }
            }
            "response_item" => {
                if let Some(p) = payload {
                    let item_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    match item_type {
                        "message" => {
                            let role = p.get("role").and_then(|r| r.as_str()).unwrap_or("assistant");
                            let text = extract_content_items_text(p);
                            if !text.is_empty() {
                                messages.push(SessionMessage {
                                    role: role.to_string(),
                                    content: text,
                                    timestamp: timestamp.clone(),
                                    message_type: "text".to_string(),
                                    tool_use: None,
                                    tool_result: None,
                                });
                            }
                        }
                        "function_call" | "local_shell_call" | "custom_tool_call" => {
                            let name = p.get("name")
                                .and_then(|n| n.as_str())
                                .unwrap_or("tool")
                                .to_string();
                            let input_preview = p.get("arguments")
                                .or_else(|| p.get("input"))
                                .map(|v| truncate_preview(v, 500))
                                .or_else(|| {
                                    // local_shell_call has action.command
                                    p.get("action").and_then(|a| a.get("command"))
                                        .map(|v| truncate_preview(v, 500))
                                })
                                .unwrap_or_default();
                            messages.push(SessionMessage {
                                role: "assistant".to_string(),
                                content: String::new(),
                                timestamp: timestamp.clone(),
                                message_type: "tool_use".to_string(),
                                tool_use: Some(ToolUseInfo {
                                    name,
                                    input_preview,
                                }),
                                tool_result: None,
                            });
                        }
                        "function_call_output" | "custom_tool_call_output" => {
                            let output_text = p.get("output")
                                .map(|o| {
                                    // output can be string or {body, success}
                                    if let Some(s) = o.as_str() {
                                        s.to_string()
                                    } else if let Some(body) = o.get("body").and_then(|b| b.as_str()) {
                                        body.to_string()
                                    } else {
                                        serde_json::to_string_pretty(o).unwrap_or_default()
                                    }
                                })
                                .unwrap_or_default();
                            if !output_text.is_empty() {
                                messages.push(SessionMessage {
                                    role: "assistant".to_string(),
                                    content: String::new(),
                                    timestamp: timestamp.clone(),
                                    message_type: "tool_result".to_string(),
                                    tool_use: None,
                                    tool_result: Some(truncate_message(&output_text, 2000)),
                                });
                            }
                        }
                        _ => {} // Skip reasoning, web_search_call, etc.
                    }
                }
            }
            _ => {
                // Legacy format fallback: bare ResponseItem without RolloutLine wrapper
                let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");
                let item_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if item_type == "message" && !role.is_empty() {
                    let text = extract_content_items_text(&value);
                    if !text.is_empty() {
                        messages.push(SessionMessage {
                            role: role.to_string(),
                            content: text,
                            timestamp: timestamp.clone(),
                            message_type: "text".to_string(),
                            tool_use: None,
                            tool_result: None,
                        });
                    }
                }
            }
        }
    }

    Ok(messages)
}
