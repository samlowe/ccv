use super::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct GeminiProvider {
    /// Path to ~/.gemini
    path: PathBuf,
}

impl GeminiProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Provider for GeminiProvider {
    fn info(&self) -> ProviderInfo {
        let tmp_dir = self.path.join("tmp");
        let settings_path = self.path.join("settings.json");
        let global_md = self.path.join("GEMINI.md");

        // Check if settings.json has mcpServers
        let has_skills = if settings_path.exists() {
            fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .and_then(|v| v.get("mcpServers").and_then(|m| m.as_object()).map(|o| !o.is_empty()))
                .unwrap_or(false)
        } else {
            false
        };

        // Check if any project hash dirs have chats/
        let has_sessions = if tmp_dir.exists() {
            fs::read_dir(&tmp_dir)
                .ok()
                .map(|entries| {
                    entries
                        .filter_map(|e| e.ok())
                        .any(|e| e.path().join("chats").exists())
                })
                .unwrap_or(false)
        } else {
            false
        };

        ProviderInfo {
            id: "gemini".to_string(),
            name: "Gemini CLI".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions,
                has_instructions: global_md.exists(),
                has_config: settings_path.exists(),
                has_skills,
                has_plans: false,
                has_hooks: false,
                has_commands: false,
                has_rules: false,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let tmp_dir = self.path.join("tmp");
        let mut sessions = Vec::new();

        if !tmp_dir.exists() {
            return Ok(sessions);
        }

        // Walk ~/.gemini/tmp/<project_hash>/chats/*.json
        for project_entry in fs::read_dir(&tmp_dir)?.filter_map(|e| e.ok()) {
            let project_path = project_entry.path();
            if !project_path.is_dir() {
                continue;
            }

            let chats_dir = project_path.join("chats");
            if !chats_dir.exists() {
                continue;
            }

            let project_hash = project_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown");

            // Try to shorten the project hash for display
            let project_display = if project_hash.len() > 12 {
                format!("{}…", &project_hash[..12])
            } else {
                project_hash.to_string()
            };

            for chat_entry in fs::read_dir(&chats_dir)?.filter_map(|e| e.ok()) {
                let chat_path = chat_entry.path();
                if !chat_path.is_file() {
                    continue;
                }

                let ext = chat_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext != "json" {
                    continue;
                }

                let metadata = match fs::metadata(&chat_path) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let size_bytes = metadata.len();

                let session_id = chat_path
                    .file_stem()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                let modified = metadata.modified().ok().map(|t| {
                    let datetime: chrono::DateTime<chrono::Utc> = t.into();
                    datetime.to_rfc3339()
                });

                let summary = parse_gemini_session_summary(&chat_path);

                sessions.push(SessionEntry {
                    id: session_id,
                    path: chat_path.to_string_lossy().to_string(),
                    project: project_display.clone(),
                    timestamp: modified,
                    first_message: summary.first_message,
                    message_count: summary.message_count,
                    size_bytes,
                });
            }
        }

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        load_gemini_session(Path::new(path))
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        let mut instructions = Vec::new();

        let global_md = self.path.join("GEMINI.md");
        if global_md.exists() {
            let content = fs::read_to_string(&global_md)?;
            instructions.push(InstructionEntry {
                name: "GEMINI.md".to_string(),
                path: global_md.to_string_lossy().to_string(),
                content,
                scope: "global".to_string(),
                description: Some("Global Gemini CLI instructions".to_string()),
                frontmatter: HashMap::new(),
            });
        }

        Ok(instructions)
    }

    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>> {
        let settings_path = self.path.join("settings.json");
        if settings_path.exists() {
            Ok(fs::read_to_string(&settings_path)?)
        } else {
            Ok("{}".to_string())
        }
    }

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        let mut skills = Vec::new();

        // Gemini CLI supports MCP servers configured in settings.json
        let settings_path = self.path.join("settings.json");
        if !settings_path.exists() {
            return Ok(skills);
        }

        let content = fs::read_to_string(&settings_path)?;
        let settings: serde_json::Value = match serde_json::from_str(&content) {
            Ok(v) => v,
            Err(_) => return Ok(skills),
        };

        if let Some(mcp_servers) = settings.get("mcpServers").and_then(|v| v.as_object()) {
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

                let description = if !command.is_empty() {
                    Some(format!("MCP Server: {} {}", command, args).trim().to_string())
                } else {
                    Some("MCP Server".to_string())
                };

                let skill_content =
                    serde_json::to_string_pretty(server_config).unwrap_or_default();

                let mut frontmatter = HashMap::new();
                frontmatter.insert("type".to_string(), "mcp_server".to_string());
                if !command.is_empty() {
                    frontmatter.insert("command".to_string(), command);
                }

                skills.push(SkillEntry {
                    name: name.clone(),
                    path: settings_path.to_string_lossy().to_string(),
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

// --- Gemini-specific helpers ---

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

#[derive(Default)]
struct GeminiSessionSummary {
    first_message: Option<String>,
    message_count: usize,
}

fn parse_gemini_session_summary(path: &Path) -> GeminiSessionSummary {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return GeminiSessionSummary::default(),
    };

    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return GeminiSessionSummary::default(),
    };

    let mut summary = GeminiSessionSummary::default();

    // Gemini sessions are arrays of Content objects: [{role, parts: [{text}]}]
    let messages = if let Some(arr) = value.as_array() {
        arr.clone()
    } else if let Some(arr) = value.get("messages").and_then(|m| m.as_array()) {
        arr.clone()
    } else if let Some(arr) = value.get("history").and_then(|h| h.as_array()) {
        arr.clone()
    } else {
        return summary;
    };

    summary.message_count = messages.len();

    for msg in &messages {
        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if role == "user" {
            if let Some(text) = extract_gemini_text(msg) {
                if !text.is_empty() {
                    summary.first_message = Some(if text.len() > 200 {
                        format!("{}...", safe_truncate(&text, 200))
                    } else {
                        text
                    });
                    break;
                }
            }
        }
    }

    summary
}

fn extract_gemini_text(msg: &serde_json::Value) -> Option<String> {
    if let Some(parts) = msg.get("parts").and_then(|p| p.as_array()) {
        let texts: Vec<String> = parts
            .iter()
            .filter_map(|part| part.get("text").and_then(|t| t.as_str()).map(String::from))
            .collect();
        if !texts.is_empty() {
            return Some(texts.join("\n"));
        }
    }
    // Fallback: try direct content field
    if let Some(content) = msg.get("content").and_then(|c| c.as_str()) {
        if !content.is_empty() {
            return Some(content.to_string());
        }
    }
    None
}

fn load_gemini_session(
    path: &Path,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let content = fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&content)?;
    let mut messages = Vec::new();

    // Try multiple formats for the message array
    let msg_array = if let Some(arr) = value.as_array() {
        arr.clone()
    } else if let Some(arr) = value.get("messages").and_then(|m| m.as_array()) {
        arr.clone()
    } else if let Some(arr) = value.get("history").and_then(|h| h.as_array()) {
        arr.clone()
    } else {
        return Ok(messages);
    };

    for msg in &msg_array {
        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("user");
        let effective_role = match role {
            "model" => "assistant",
            "function" => "assistant",
            _ => role,
        };

        if let Some(parts) = msg.get("parts").and_then(|p| p.as_array()) {
            let mut text_parts = Vec::new();
            let mut tool_uses = Vec::new();
            let mut tool_results = Vec::new();

            for part in parts {
                // Text content
                if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                    if !text.trim().is_empty() {
                        text_parts.push(text.to_string());
                    }
                }

                // Function call (tool use)
                if let Some(fc) = part.get("functionCall") {
                    let name = fc
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let args = fc
                        .get("args")
                        .map(|a| {
                            let s = serde_json::to_string_pretty(a).unwrap_or_default();
                            if s.len() > 500 {
                                format!("{}...", safe_truncate(&s, 500))
                            } else {
                                s
                            }
                        })
                        .unwrap_or_default();

                    tool_uses.push(ToolUseInfo {
                        name,
                        input_preview: args,
                    });
                }

                // Function response (tool result)
                if let Some(fr) = part.get("functionResponse") {
                    let response = fr
                        .get("response")
                        .map(|r| {
                            if let Some(s) = r.as_str() {
                                s.to_string()
                            } else {
                                serde_json::to_string_pretty(r).unwrap_or_default()
                            }
                        })
                        .unwrap_or_default();
                    if !response.is_empty() {
                        let truncated = if response.len() > 2000 {
                            format!("{}...", safe_truncate(&response, 2000))
                        } else {
                            response
                        };
                        tool_results.push(truncated);
                    }
                }
            }

            if !text_parts.is_empty() {
                messages.push(SessionMessage {
                    role: effective_role.to_string(),
                    content: text_parts.join("\n"),
                    timestamp: None,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }

            for tu in tool_uses {
                messages.push(SessionMessage {
                    role: effective_role.to_string(),
                    content: String::new(),
                    timestamp: None,
                    message_type: "tool_use".to_string(),
                    tool_use: Some(tu),
                    tool_result: None,
                });
            }

            for tr in tool_results {
                messages.push(SessionMessage {
                    role: effective_role.to_string(),
                    content: String::new(),
                    timestamp: None,
                    message_type: "tool_result".to_string(),
                    tool_use: None,
                    tool_result: Some(tr),
                });
            }
        }
    }

    Ok(messages)
}
