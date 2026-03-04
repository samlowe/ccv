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

        ProviderInfo {
            id: "codex".to_string(),
            name: "Codex CLI".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: sessions_dir.exists(),
                has_instructions: agents_md.exists() || agents_override.exists(),
                has_config: config_file.exists(),
                has_skills: false,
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

        // Codex JSONL uses "type" field for event types
        let event_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");

        // Count user and assistant messages
        let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if role == "user" || role == "assistant" || event_type == "user" || event_type == "assistant"
        {
            message_count += 1;
        }

        // Extract timestamp
        if first_timestamp.is_none() {
            if let Some(ts) = value.get("timestamp").and_then(|t| t.as_str()) {
                first_timestamp = Some(ts.to_string());
            } else if let Some(ts) = value.get("created_at").and_then(|t| t.as_str()) {
                first_timestamp = Some(ts.to_string());
            }
        }

        // Extract first user message
        if first_user_message.is_none()
            && (role == "user" || event_type == "user" || event_type == "message")
        {
            let text = extract_codex_message_text(&value);
            if !text.is_empty() {
                let truncated = if text.len() > 200 {
                    format!("{}...", safe_truncate(&text, 200))
                } else {
                    text
                };
                first_user_message = Some(truncated);
            }
        }

        if message_count > 50 && first_user_message.is_some() {
            break;
        }
    }

    Ok((first_user_message, first_timestamp, message_count))
}

fn extract_codex_message_text(value: &serde_json::Value) -> String {
    // Try various Codex message formats
    if let Some(content) = value.get("content").and_then(|c| c.as_str()) {
        return content.to_string();
    }
    if let Some(msg) = value.get("message") {
        if let Some(content) = msg.get("content").and_then(|c| c.as_str()) {
            return content.to_string();
        }
        if let Some(arr) = msg.get("content").and_then(|c| c.as_array()) {
            return arr
                .iter()
                .filter_map(|item| {
                    if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                        item.get("text").and_then(|t| t.as_str()).map(String::from)
                    } else if item.get("type").and_then(|t| t.as_str()) == Some("input_text") {
                        item.get("text").and_then(|t| t.as_str()).map(String::from)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
    }
    // Try top-level text
    if let Some(text) = value.get("text").and_then(|t| t.as_str()) {
        return text.to_string();
    }
    String::new()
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

        let event_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let role = value.get("role").and_then(|r| r.as_str()).unwrap_or("");

        let timestamp = value
            .get("timestamp")
            .or_else(|| value.get("created_at"))
            .and_then(|t| t.as_str())
            .map(String::from);

        // Determine the effective role
        let effective_role = if !role.is_empty() {
            role.to_string()
        } else if event_type == "user" || event_type == "message" {
            "user".to_string()
        } else if event_type == "assistant" || event_type == "response" {
            "assistant".to_string()
        } else {
            continue; // Skip non-message events
        };

        let text = extract_codex_message_text(&value);

        // Check for tool calls in the response
        let tool_calls = value
            .get("message")
            .and_then(|m| m.get("tool_calls"))
            .and_then(|tc| tc.as_array())
            .or_else(|| {
                value
                    .get("output")
                    .and_then(|o| o.as_array())
            });

        if !text.is_empty() {
            messages.push(SessionMessage {
                role: effective_role.clone(),
                content: text,
                timestamp: timestamp.clone(),
                message_type: "text".to_string(),
                tool_use: None,
                tool_result: None,
            });
        }

        if let Some(calls) = tool_calls {
            for call in calls {
                let call_type = call.get("type").and_then(|t| t.as_str()).unwrap_or("");

                if call_type == "function_call" || call_type == "tool_use" {
                    let name = call
                        .get("name")
                        .or_else(|| call.get("function").and_then(|f| f.get("name")))
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown")
                        .to_string();

                    let input_preview = call
                        .get("arguments")
                        .or_else(|| call.get("input"))
                        .or_else(|| call.get("function").and_then(|f| f.get("arguments")))
                        .map(|v| {
                            let s = if v.is_string() {
                                v.as_str().unwrap_or("").to_string()
                            } else {
                                serde_json::to_string_pretty(v).unwrap_or_default()
                            };
                            if s.len() > 500 {
                                format!("{}...", safe_truncate(&s, 500))
                            } else {
                                s
                            }
                        })
                        .unwrap_or_default();

                    messages.push(SessionMessage {
                        role: effective_role.clone(),
                        content: String::new(),
                        timestamp: timestamp.clone(),
                        message_type: "tool_use".to_string(),
                        tool_use: Some(ToolUseInfo {
                            name,
                            input_preview,
                        }),
                        tool_result: None,
                    });
                } else if call_type == "function_call_output" {
                    let output = call
                        .get("output")
                        .and_then(|o| o.as_str())
                        .unwrap_or("");
                    if !output.is_empty() {
                        let truncated = if output.len() > 1000 {
                            format!("{}...", safe_truncate(output, 1000))
                        } else {
                            output.to_string()
                        };
                        messages.push(SessionMessage {
                            role: effective_role.clone(),
                            content: String::new(),
                            timestamp: timestamp.clone(),
                            message_type: "tool_result".to_string(),
                            tool_use: None,
                            tool_result: Some(truncated),
                        });
                    }
                }
            }
        }
    }

    Ok(messages)
}
