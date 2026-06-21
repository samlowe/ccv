use super::*;
use rayon::prelude::*;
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

        let skills_dir = self.path.join("skills");

        // Check config.toml for MCP servers (shown as "skills")
        let has_mcp_servers = if config_file.exists() {
            let content = fs::read_to_string(&config_file).unwrap_or_default();
            content.contains("[mcp_servers")
        } else {
            false
        };

        // Check for skills directory with SKILL.md files
        let has_skill_files = skills_dir.exists();

        let has_project_skills = discover_known_project_roots()
            .iter()
            .any(|(_, root)| root.join(".codex").join("skills").exists());

        ProviderInfo {
            id: "codex".to_string(),
            name: "Codex CLI".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: sessions_dir.exists(),
                has_instructions: agents_md.exists() || agents_override.exists(),
                has_config: config_file.exists(),
                has_skills: has_mcp_servers || has_skill_files || has_project_skills,
                has_plans: false,
                has_hooks: false,
                has_commands: false,
                has_rules: rules_dir.exists(),
                has_memories: false,
                has_session_search: true,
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

            let filename = file_path.file_name().and_then(|f| f.to_str()).unwrap_or("");

            if !filename.ends_with(".jsonl") {
                continue;
            }

            let session_id = extract_codex_session_id(
                &file_path.file_stem().unwrap_or_default().to_string_lossy(),
            );

            // Codex sessions are organized by date (YYYY/MM/DD), not by project.
            // Leave project empty since there's no project association.
            let project = String::new();

            let metadata = fs::metadata(file_path)?;
            let size_bytes = metadata.len();

            let summary = parse_codex_session_summary(file_path).unwrap_or_default();

            sessions.push(SessionEntry {
                id: session_id,
                path: file_path.to_string_lossy().to_string(),
                project,
                timestamp: summary.timestamp,
                first_message: summary.first_message,
                message_count: summary.message_count,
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
                    project: String::new(),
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
                    project: String::new(),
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

    fn search_sessions(
        &self,
        query: &str,
    ) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
        let sessions_dir = self.path.join("sessions");
        let query_lower = query.to_lowercase();

        if !sessions_dir.exists() || query_lower.is_empty() {
            return Ok(Vec::new());
        }

        // Enumerate sessions/YYYY/MM/DD/rollout-*.jsonl, then load each through
        // the same renderer the viewer uses and search the messages in parallel.
        // session ids here match those produced by `list_sessions`.
        let mut session_files: Vec<(PathBuf, String)> = Vec::new();
        for entry in WalkDir::new(&sessions_dir)
            .min_depth(1)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let file_path = entry.path();
            if !file_path.is_file() {
                continue;
            }
            if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let session_id = extract_codex_session_id(
                &file_path.file_stem().unwrap_or_default().to_string_lossy(),
            );
            session_files.push((file_path.to_path_buf(), session_id));
        }

        let mut results: Vec<ContentSearchResult> = session_files
            .par_iter()
            .filter_map(|(path, session_id)| {
                let messages = load_codex_session(path).ok()?;
                search_session_messages(&messages, session_id, &query_lower)
            })
            .collect();

        results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
        Ok(results)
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

            rules.push(RuleEntry {
                name,
                path: path.to_string_lossy().to_string(),
                description: description_from_first_line(&content),
                content,
            });
        }

        rules.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(rules)
    }

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        let config_path = self.path.join("config.toml");
        let skills_dir = self.path.join("skills");
        let mut skills = Vec::new();

        // MCP servers from config.toml (Codex uses TOML, not JSON)
        if config_path.exists() {
            if let Ok(content) = fs::read_to_string(&config_path) {
                if let Ok(toml_value) = toml::from_str::<toml::Value>(&content) {
                    if let Some(mcp_servers) =
                        toml_value.get("mcp_servers").and_then(|v| v.as_table())
                    {
                        for (name, server_config) in mcp_servers {
                            skills.push(codex_mcp_to_skill_entry(
                                name,
                                server_config,
                                &config_path,
                            ));
                        }
                    }
                }
            }
        }

        skills.extend(scan_skill_md_files(&skills_dir)?);

        // Scan known project roots for project-level .codex/skills/
        for (project_name, repo_root) in discover_known_project_roots() {
            let project_skills_dir = repo_root.join(".codex").join("skills");
            let mut project_skills = scan_skill_md_files(&project_skills_dir)?;
            for skill in &mut project_skills {
                skill.project = project_name.clone();
            }
            skills.extend(project_skills);
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }
}

// --- Codex-specific helpers ---

/// Extract the UUID session ID from a Codex filename stem.
///
/// Codex filenames look like `rollout-2026-03-27T13-41-30-<uuid>`.
/// This strips the `rollout-` prefix and the `YYYY-MM-DDTHH-MM-SS-` datetime
/// portion (20 chars) to return just the UUID. Falls back to the full stem
/// if the filename doesn't match the expected pattern.
fn extract_codex_session_id(filename_stem: &str) -> String {
    filename_stem
        .strip_prefix("rollout-")
        .and_then(|s| s.get(20..)) // skip "YYYY-MM-DDTHH-MM-SS-"
        .unwrap_or(filename_stem)
        .to_string()
}

/// Convert a TOML MCP server config to a SkillEntry.
/// Codex uses TOML (not JSON) and has an `enabled` field.
fn codex_mcp_to_skill_entry(
    name: &str,
    server_config: &toml::Value,
    config_path: &Path,
) -> SkillEntry {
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
        Some(
            format!("MCP Server: {} {}{}", command, args, status)
                .trim()
                .to_string(),
        )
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

    SkillEntry {
        name: name.to_string(),
        path: config_path.to_string_lossy().to_string(),
        project: String::new(),
        description,
        content: skill_content,
        frontmatter,
    }
}

fn parse_codex_session_summary(path: &Path) -> Result<SessionSummary, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut summary = SessionSummary::default();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if summary.timestamp.is_none() {
            if let Some(ts) = value.get("timestamp").and_then(|t| t.as_str()) {
                summary.timestamp = Some(ts.to_string());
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
                            summary.message_count += 1;
                            if summary.first_message.is_none() {
                                if let Some(msg) = p.get("message").and_then(|m| m.as_str()) {
                                    if !msg.is_empty() {
                                        summary.first_message = Some(truncate_string(msg, 200));
                                    }
                                }
                            }
                        }
                        "agent_message" => {
                            summary.message_count += 1;
                        }
                        _ => {}
                    }
                }
            }
            "response_item" => {
                if let Some(p) = payload {
                    let item_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    if item_type == "message" {
                        summary.message_count += 1;
                        let role = p.get("role").and_then(|r| r.as_str()).unwrap_or("");
                        if summary.first_message.is_none() && role == "user" {
                            let text = extract_content_items_text(p);
                            if !text.is_empty() {
                                summary.first_message = Some(truncate_string(&text, 200));
                            }
                        }
                    }
                }
            }
            _ => {
                let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");
                if role == "user" || role == "assistant" {
                    summary.message_count += 1;
                    if summary.first_message.is_none() && role == "user" {
                        let text = extract_content_items_text(&value);
                        if !text.is_empty() {
                            summary.first_message = Some(truncate_string(&text, 200));
                        }
                    }
                }
            }
        }

        if summary.message_count > 100 && summary.first_message.is_some() {
            break;
        }
    }

    Ok(summary)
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

fn truncate_preview(v: &serde_json::Value, max: usize) -> String {
    let s = if v.is_string() {
        v.as_str().unwrap_or("").to_string()
    } else {
        serde_json::to_string_pretty(v).unwrap_or_default()
    };
    truncate_string(&s, max)
}

fn load_codex_session(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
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
                    handle_codex_event_msg(p, &timestamp, &mut messages);
                }
            }
            "response_item" => {
                if let Some(p) = payload {
                    handle_codex_response_item(p, &timestamp, &mut messages);
                }
            }
            _ => {
                // Legacy format: bare ResponseItem without RolloutLine wrapper
                let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");
                if line_type == "message" && !role.is_empty() {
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

fn handle_codex_event_msg(
    p: &serde_json::Value,
    timestamp: &Option<String>,
    messages: &mut Vec<SessionMessage>,
) {
    let event_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
    match event_type {
        "user_message" | "agent_message" => {
            let msg = p.get("message").and_then(|m| m.as_str()).unwrap_or("");
            if !msg.is_empty() {
                let role = if event_type == "user_message" {
                    "user"
                } else {
                    "assistant"
                };
                messages.push(SessionMessage {
                    role: role.to_string(),
                    content: msg.to_string(),
                    timestamp: timestamp.clone(),
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
        }
        "exec_command_begin" => {
            let cmd = p
                .get("command")
                .and_then(|c| c.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .or_else(|| p.get("command").and_then(|c| c.as_str()).map(String::from))
                .unwrap_or_else(|| "shell".to_string());
            messages.push(SessionMessage {
                role: "assistant".to_string(),
                content: String::new(),
                timestamp: timestamp.clone(),
                message_type: "tool_use".to_string(),
                tool_use: Some(ToolUseInfo {
                    name: "shell".to_string(),
                    input_preview: truncate_string(&cmd, 500),
                }),
                tool_result: None,
            });
        }
        "exec_command_end" => {
            let output = p
                .get("aggregated_output")
                .and_then(|o| o.as_str())
                .unwrap_or("");
            let exit_code = p
                .get("exit_code")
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
                    tool_result: Some(truncate_string(&format!("{}{}", output, exit_code), 2000)),
                });
            }
        }
        _ => {}
    }
}

fn handle_codex_response_item(
    p: &serde_json::Value,
    timestamp: &Option<String>,
    messages: &mut Vec<SessionMessage>,
) {
    let item_type = p.get("type").and_then(|t| t.as_str()).unwrap_or("");
    match item_type {
        "message" => {
            let role = p
                .get("role")
                .and_then(|r| r.as_str())
                .unwrap_or("assistant");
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
            let name = p
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("tool")
                .to_string();
            let input_preview = p
                .get("arguments")
                .or_else(|| p.get("input"))
                .map(|v| truncate_preview(v, 500))
                .or_else(|| {
                    p.get("action")
                        .and_then(|a| a.get("command"))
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
            let output_text = extract_codex_output_text(p);
            if !output_text.is_empty() {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: String::new(),
                    timestamp: timestamp.clone(),
                    message_type: "tool_result".to_string(),
                    tool_use: None,
                    tool_result: Some(truncate_string(&output_text, 2000)),
                });
            }
        }
        _ => {}
    }
}

/// Extract output text from a codex function_call_output payload.
/// Output can be a string, an object with {body, success}, or other JSON.
fn extract_codex_output_text(p: &serde_json::Value) -> String {
    let output = match p.get("output") {
        Some(o) => o,
        None => return String::new(),
    };
    if let Some(s) = output.as_str() {
        return s.to_string();
    }
    if let Some(body) = output.get("body").and_then(|b| b.as_str()) {
        return body.to_string();
    }
    serde_json::to_string_pretty(output).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // --- Session summary parsing ---

    fn write_jsonl_file(lines: &[&str]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::with_suffix(".jsonl").unwrap();
        for line in lines {
            writeln!(f, "{}", line).unwrap();
        }
        f.flush().unwrap();
        f
    }

    #[test]
    fn summary_event_msg_format() {
        let f = write_jsonl_file(&[
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "user_message", "message": "Hello codex"}}"#,
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "agent_message", "message": "Hi!"}}"#,
        ]);
        let summary = parse_codex_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "Hello codex");
        assert_eq!(summary.timestamp.unwrap(), "2026-01-01T00:00:00Z");
        assert_eq!(summary.message_count, 2);
    }

    #[test]
    fn summary_response_item_format() {
        let f = write_jsonl_file(&[
            r#"{"type": "response_item", "timestamp": "2026-01-01T10:00:00Z", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "What is Rust?"}]}}"#,
            r#"{"type": "response_item", "timestamp": "2026-01-01T10:00:01Z", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "A language."}]}}"#,
        ]);
        let summary = parse_codex_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "What is Rust?");
        assert_eq!(summary.timestamp.unwrap(), "2026-01-01T10:00:00Z");
        assert_eq!(summary.message_count, 2);
    }

    #[test]
    fn summary_empty_file() {
        let f = write_jsonl_file(&[]);
        let summary = parse_codex_session_summary(f.path()).unwrap();
        assert!(summary.first_message.is_none());
        assert!(summary.timestamp.is_none());
        assert_eq!(summary.message_count, 0);
    }

    // --- Session loading ---

    #[test]
    fn load_event_msg_session() {
        let f = write_jsonl_file(&[
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "user_message", "message": "Hello"}}"#,
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "agent_message", "message": "Hi there"}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "Hi there");
    }

    #[test]
    fn load_exec_command_events() {
        let f = write_jsonl_file(&[
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "exec_command_begin", "command": ["ls", "-la"]}}"#,
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "exec_command_end", "aggregated_output": "file1\nfile2", "exit_code": 0}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].message_type, "tool_use");
        let tu = messages[0].tool_use.as_ref().unwrap();
        assert_eq!(tu.name, "shell");
        assert!(tu.input_preview.contains("ls"));

        assert_eq!(messages[1].message_type, "tool_result");
        assert!(messages[1].tool_result.as_ref().unwrap().contains("file1"));
    }

    #[test]
    fn load_response_item_function_call() {
        let f = write_jsonl_file(&[
            r#"{"type": "response_item", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "function_call", "name": "read_file", "arguments": "{\"path\": \"test.txt\"}"}}"#,
            r#"{"type": "response_item", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "function_call_output", "output": "file contents here"}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].message_type, "tool_use");
        assert_eq!(messages[0].tool_use.as_ref().unwrap().name, "read_file");
        assert_eq!(messages[1].message_type, "tool_result");
        assert_eq!(
            messages[1].tool_result.as_deref(),
            Some("file contents here")
        );
    }

    // --- Session search ---

    #[test]
    fn search_finds_matches_across_formats() {
        let f = write_jsonl_file(&[
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "user_message", "message": "How do I parse JSON?"}}"#,
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "agent_message", "message": "Use a JSON library."}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        let result = search_session_messages(&messages, "sess1", "json").unwrap();
        assert_eq!(result.session_id, "sess1");
        // "JSON" in the question and "JSON" in the answer, case-insensitive.
        assert_eq!(result.match_count, 2);
        assert!(result.snippet.unwrap().to_lowercase().contains("json"));
    }

    #[test]
    fn search_matches_tool_calls_and_output() {
        let f = write_jsonl_file(&[
            r#"{"type": "response_item", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "function_call", "name": "read_file", "arguments": "{\"path\": \"config.toml\"}"}}"#,
            r#"{"type": "response_item", "timestamp": "2026-01-01T00:00:01Z", "payload": {"type": "function_call_output", "output": "key = value"}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        // Tool name ...
        assert!(search_session_messages(&messages, "s", "read_file").is_some());
        // ... arguments preview ...
        assert!(search_session_messages(&messages, "s", "config.toml").is_some());
        // ... and tool output text.
        assert!(search_session_messages(&messages, "s", "key = value").is_some());
    }

    #[test]
    fn search_returns_none_when_no_match() {
        let f = write_jsonl_file(&[
            r#"{"type": "event_msg", "timestamp": "2026-01-01T00:00:00Z", "payload": {"type": "user_message", "message": "Hello"}}"#,
        ]);
        let messages = load_codex_session(f.path()).unwrap();
        assert!(search_session_messages(&messages, "sess1", "nonexistent").is_none());
    }

    // --- Skills directory ---

    #[test]
    fn list_skills_from_directory() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("skills").join("brainstorming");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: brainstorming\ndescription: \"Brainstorm ideas\"\n---\n\n# Brainstorming\n",
        )
        .unwrap();

        let provider = CodexProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "brainstorming");
        assert_eq!(skills[0].description.as_deref(), Some("Brainstorm ideas"));
    }

    #[test]
    fn list_skills_mcp_from_config() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.toml"),
            r#"
[mcp_servers.my-server]
command = "npx"
args = ["-y", "my-server"]
"#,
        )
        .unwrap();

        let provider = CodexProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "my-server");
        assert!(skills[0].description.as_ref().unwrap().contains("npx"));
    }

    #[test]
    fn list_skills_combined() {
        let dir = tempfile::tempdir().unwrap();

        // MCP server in config
        std::fs::write(
            dir.path().join("config.toml"),
            "[mcp_servers.server1]\ncommand = \"node\"\n",
        )
        .unwrap();

        // SKILL.md in skills dir
        let skill_dir = dir.path().join("skills").join("my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: my-skill\n---\n# Skill\n",
        )
        .unwrap();

        let provider = CodexProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 2);
        let names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"server1"));
        assert!(names.contains(&"my-skill"));
    }

    #[test]
    fn list_skills_empty() {
        let dir = tempfile::tempdir().unwrap();
        let provider = CodexProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert!(skills.is_empty());
    }

    #[test]
    fn info_detects_skills_directory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("skills")).unwrap();

        let provider = CodexProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(info.capabilities.has_skills);
    }

    #[test]
    fn info_detects_mcp_servers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.toml"),
            "[mcp_servers.test]\ncommand = \"echo\"\n",
        )
        .unwrap();

        let provider = CodexProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(info.capabilities.has_skills);
    }

    #[test]
    fn info_no_skills() {
        let dir = tempfile::tempdir().unwrap();
        let provider = CodexProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(!info.capabilities.has_skills);
    }
}
