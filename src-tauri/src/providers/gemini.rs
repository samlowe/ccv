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
        let skills_dir = self.path.join("skills");

        // Check if settings.json has mcpServers
        let has_mcp_servers = if settings_path.exists() {
            fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
                .and_then(|v| {
                    v.get("mcpServers")
                        .and_then(|m| m.as_object())
                        .map(|o| !o.is_empty())
                })
                .unwrap_or(false)
        } else {
            false
        };

        let has_skills = has_mcp_servers || skills_dir.exists();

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
                has_session_search: false,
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

        // MCP servers from settings.json
        let settings_path = self.path.join("settings.json");
        if settings_path.exists() {
            if let Ok(content) = fs::read_to_string(&settings_path) {
                if let Ok(settings) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(mcp_servers) =
                        settings.get("mcpServers").and_then(|v| v.as_object())
                    {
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
                                Some(
                                    format!("MCP Server: {} {}", command, args)
                                        .trim()
                                        .to_string(),
                                )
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
                }
            }
        }

        // SKILL.md files from skills/ directory
        let skills_dir = self.path.join("skills");
        if skills_dir.exists() {
            for entry in WalkDir::new(&skills_dir)
                .min_depth(1)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                if path.file_name().and_then(|f| f.to_str()) == Some("SKILL.md") {
                    let content = fs::read_to_string(path)?;
                    let (frontmatter, _body) = parse_frontmatter(&content);

                    let name = frontmatter.get("name").cloned().unwrap_or_else(|| {
                        path.parent()
                            .and_then(|p| p.file_name())
                            .and_then(|f| f.to_str())
                            .unwrap_or("unknown")
                            .to_string()
                    });

                    let description = frontmatter.get("description").cloned();

                    skills.push(SkillEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        description,
                        content,
                        frontmatter,
                    });
                }
            }
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }
}

// --- Gemini-specific helpers ---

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
        let raw_role = gemini_msg_role(msg);
        if raw_role == "user" {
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

/// Extract the role from a Gemini message, handling both old format ("role") and new format ("type").
fn gemini_msg_role(msg: &serde_json::Value) -> &str {
    msg.get("role")
        .or_else(|| msg.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
}

/// Map raw Gemini role strings to normalized role names.
fn normalize_gemini_role(raw: &str) -> &str {
    match raw {
        "model" | "gemini" => "assistant",
        "function" => "assistant",
        "" => "user",
        other => other,
    }
}

fn extract_gemini_text(msg: &serde_json::Value) -> Option<String> {
    // Old format: parts: [{text: "..."}]
    if let Some(parts) = msg.get("parts").and_then(|p| p.as_array()) {
        let texts: Vec<String> = parts
            .iter()
            .filter_map(|part| part.get("text").and_then(|t| t.as_str()).map(String::from))
            .collect();
        if !texts.is_empty() {
            return Some(texts.join("\n"));
        }
    }
    // New format: content is either a string or an array of {text: "..."} objects
    if let Some(content) = msg.get("content") {
        if let Some(s) = content.as_str() {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        } else if let Some(arr) = content.as_array() {
            let texts: Vec<String> = arr
                .iter()
                .filter_map(|item| item.get("text").and_then(|t| t.as_str()).map(String::from))
                .collect();
            if !texts.is_empty() {
                return Some(texts.join("\n"));
            }
        }
    }
    None
}

fn load_gemini_session(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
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
        let raw_role = gemini_msg_role(msg);
        let effective_role = normalize_gemini_role(raw_role);
        let timestamp = msg
            .get("timestamp")
            .and_then(|t| t.as_str())
            .map(String::from);

        let mut text_parts = Vec::new();
        let mut tool_uses = Vec::new();
        let mut tool_results = Vec::new();

        // Old format: parts: [{text, functionCall, functionResponse}]
        if let Some(parts) = msg.get("parts").and_then(|p| p.as_array()) {
            for part in parts {
                if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                    if !text.trim().is_empty() {
                        text_parts.push(text.to_string());
                    }
                }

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
        }

        // New format: content is a string or array of {text} objects
        if text_parts.is_empty() {
            if let Some(content) = msg.get("content") {
                if let Some(s) = content.as_str() {
                    if !s.trim().is_empty() {
                        text_parts.push(s.to_string());
                    }
                } else if let Some(arr) = content.as_array() {
                    for item in arr {
                        if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                            if !text.trim().is_empty() {
                                text_parts.push(text.to_string());
                            }
                        }
                    }
                }
            }
        }

        // New format: toolCalls array at message level
        if let Some(tool_calls) = msg.get("toolCalls").and_then(|tc| tc.as_array()) {
            for tc in tool_calls {
                let name = tc
                    .get("name")
                    .and_then(|n| n.as_str())
                    .or_else(|| tc.get("displayName").and_then(|n| n.as_str()))
                    .unwrap_or("unknown")
                    .to_string();
                let args = tc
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

                // Extract tool results from the nested result array
                if let Some(results) = tc.get("result").and_then(|r| r.as_array()) {
                    for res in results {
                        if let Some(fr) = res.get("functionResponse") {
                            let response = fr
                                .get("response")
                                .and_then(|r| r.get("output"))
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
                }
            }
        }

        if !text_parts.is_empty() {
            messages.push(SessionMessage {
                role: effective_role.to_string(),
                content: text_parts.join("\n"),
                timestamp: timestamp.clone(),
                message_type: "text".to_string(),
                tool_use: None,
                tool_result: None,
            });
        }

        for tu in tool_uses {
            messages.push(SessionMessage {
                role: effective_role.to_string(),
                content: String::new(),
                timestamp: timestamp.clone(),
                message_type: "tool_use".to_string(),
                tool_use: Some(tu),
                tool_result: None,
            });
        }

        for tr in tool_results {
            messages.push(SessionMessage {
                role: effective_role.to_string(),
                content: String::new(),
                timestamp: timestamp.clone(),
                message_type: "tool_result".to_string(),
                tool_use: None,
                tool_result: Some(tr),
            });
        }
    }

    Ok(messages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // --- Role helpers ---

    #[test]
    fn gemini_msg_role_old_format() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"role": "model", "parts": []}"#).unwrap();
        assert_eq!(gemini_msg_role(&msg), "model");
    }

    #[test]
    fn gemini_msg_role_new_format() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"type": "gemini", "content": ""}"#).unwrap();
        assert_eq!(gemini_msg_role(&msg), "gemini");
    }

    #[test]
    fn gemini_msg_role_prefers_role_over_type() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"role": "user", "type": "gemini"}"#).unwrap();
        assert_eq!(gemini_msg_role(&msg), "user");
    }

    #[test]
    fn gemini_msg_role_missing_both() {
        let msg: serde_json::Value = serde_json::from_str(r#"{"content": "hi"}"#).unwrap();
        assert_eq!(gemini_msg_role(&msg), "");
    }

    #[test]
    fn normalize_role_gemini() {
        assert_eq!(normalize_gemini_role("gemini"), "assistant");
    }

    #[test]
    fn normalize_role_model() {
        assert_eq!(normalize_gemini_role("model"), "assistant");
    }

    #[test]
    fn normalize_role_user() {
        assert_eq!(normalize_gemini_role("user"), "user");
    }

    #[test]
    fn normalize_role_function() {
        assert_eq!(normalize_gemini_role("function"), "assistant");
    }

    #[test]
    fn normalize_role_empty() {
        assert_eq!(normalize_gemini_role(""), "user");
    }

    // --- extract_gemini_text ---

    #[test]
    fn extract_text_old_format_parts() {
        let msg: serde_json::Value = serde_json::from_str(
            r#"{"role": "user", "parts": [{"text": "hello"}, {"text": "world"}]}"#,
        )
        .unwrap();
        assert_eq!(extract_gemini_text(&msg).unwrap(), "hello\nworld");
    }

    #[test]
    fn extract_text_new_format_string_content() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"type": "gemini", "content": "Here is the answer."}"#)
                .unwrap();
        assert_eq!(extract_gemini_text(&msg).unwrap(), "Here is the answer.");
    }

    #[test]
    fn extract_text_new_format_array_content() {
        let msg: serde_json::Value = serde_json::from_str(
            r#"{"type": "user", "content": [{"text": "first"}, {"text": "second"}]}"#,
        )
        .unwrap();
        assert_eq!(extract_gemini_text(&msg).unwrap(), "first\nsecond");
    }

    #[test]
    fn extract_text_empty_string_content() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"type": "gemini", "content": ""}"#).unwrap();
        assert!(extract_gemini_text(&msg).is_none());
    }

    #[test]
    fn extract_text_no_text() {
        let msg: serde_json::Value = serde_json::from_str(r#"{"type": "gemini"}"#).unwrap();
        assert!(extract_gemini_text(&msg).is_none());
    }

    // --- Session summary parsing ---

    fn write_session_file(content: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    #[test]
    fn summary_new_format() {
        let json = r#"{
            "sessionId": "abc",
            "messages": [
                {"type": "user", "content": [{"text": "What is Rust?"}]},
                {"type": "gemini", "content": "Rust is a systems programming language."},
                {"type": "user", "content": [{"text": "Tell me more"}]}
            ]
        }"#;
        let f = write_session_file(json);
        let summary = parse_gemini_session_summary(f.path());
        assert_eq!(summary.message_count, 3);
        assert_eq!(summary.first_message.unwrap(), "What is Rust?");
    }

    #[test]
    fn summary_old_format() {
        let json = r#"[
            {"role": "user", "parts": [{"text": "Hello old format"}]},
            {"role": "model", "parts": [{"text": "Hi there"}]}
        ]"#;
        let f = write_session_file(json);
        let summary = parse_gemini_session_summary(f.path());
        assert_eq!(summary.message_count, 2);
        assert_eq!(summary.first_message.unwrap(), "Hello old format");
    }

    #[test]
    fn summary_skips_gemini_for_first_message() {
        let json = r#"{
            "messages": [
                {"type": "gemini", "content": "System message"},
                {"type": "user", "content": [{"text": "My question"}]}
            ]
        }"#;
        let f = write_session_file(json);
        let summary = parse_gemini_session_summary(f.path());
        assert_eq!(summary.first_message.unwrap(), "My question");
    }

    #[test]
    fn summary_empty_messages() {
        let json = r#"{"messages": []}"#;
        let f = write_session_file(json);
        let summary = parse_gemini_session_summary(f.path());
        assert_eq!(summary.message_count, 0);
        assert!(summary.first_message.is_none());
    }

    // --- Session loading ---

    #[test]
    fn load_new_format_text_messages() {
        let json = r#"{
            "messages": [
                {
                    "type": "user",
                    "timestamp": "2026-02-25T01:12:43.832Z",
                    "content": [{"text": "Hello"}]
                },
                {
                    "type": "gemini",
                    "timestamp": "2026-02-25T01:12:50.000Z",
                    "content": "Hi there!"
                }
            ]
        }"#;
        let f = write_session_file(json);
        let messages = load_gemini_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);

        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[0].message_type, "text");
        assert_eq!(
            messages[0].timestamp.as_deref(),
            Some("2026-02-25T01:12:43.832Z")
        );

        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "Hi there!");
        assert_eq!(messages[1].message_type, "text");
    }

    #[test]
    fn load_new_format_tool_calls() {
        let json = r#"{
            "messages": [
                {
                    "type": "gemini",
                    "content": "",
                    "toolCalls": [
                        {
                            "name": "glob",
                            "displayName": "FindFiles",
                            "args": {"pattern": "**/*.py"},
                            "result": [
                                {
                                    "functionResponse": {
                                        "name": "glob",
                                        "response": {"output": "found 3 files"}
                                    }
                                }
                            ]
                        }
                    ]
                }
            ]
        }"#;
        let f = write_session_file(json);
        let messages = load_gemini_session(f.path()).unwrap();

        // Should produce a tool_use and a tool_result (no text since content is "")
        assert_eq!(messages.len(), 2);

        assert_eq!(messages[0].message_type, "tool_use");
        assert_eq!(messages[0].role, "assistant");
        let tu = messages[0].tool_use.as_ref().unwrap();
        assert_eq!(tu.name, "glob");
        assert!(tu.input_preview.contains("**/*.py"));

        assert_eq!(messages[1].message_type, "tool_result");
        assert_eq!(messages[1].tool_result.as_deref(), Some("found 3 files"));
    }

    #[test]
    fn load_old_format() {
        let json = r#"[
            {"role": "user", "parts": [{"text": "What is 2+2?"}]},
            {"role": "model", "parts": [{"text": "4"}]}
        ]"#;
        let f = write_session_file(json);
        let messages = load_gemini_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "What is 2+2?");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "4");
    }

    #[test]
    fn load_old_format_function_call() {
        let json = r#"[
            {"role": "model", "parts": [
                {"functionCall": {"name": "search", "args": {"query": "test"}}}
            ]},
            {"role": "function", "parts": [
                {"functionResponse": {"response": "result data"}}
            ]}
        ]"#;
        let f = write_session_file(json);
        let messages = load_gemini_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);

        assert_eq!(messages[0].message_type, "tool_use");
        assert_eq!(messages[0].role, "assistant");
        let tu = messages[0].tool_use.as_ref().unwrap();
        assert_eq!(tu.name, "search");

        assert_eq!(messages[1].message_type, "tool_result");
        assert_eq!(messages[1].role, "assistant");
    }

    #[test]
    fn load_empty_session() {
        let json = r#"{"messages": []}"#;
        let f = write_session_file(json);
        let messages = load_gemini_session(f.path()).unwrap();
        assert!(messages.is_empty());
    }

    // --- Skills directory ---

    #[test]
    fn list_skills_from_directory() {
        let dir = tempfile::tempdir().unwrap();
        let skills_dir = dir.path().join("skills");
        let skill_dir = skills_dir.join("my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: my-skill\ndescription: \"A test skill\"\n---\n\n# My Skill\n",
        )
        .unwrap();

        let provider = GeminiProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "my-skill");
        assert_eq!(skills[0].description.as_deref(), Some("A test skill"));
    }

    #[test]
    fn list_skills_no_directory() {
        let dir = tempfile::tempdir().unwrap();
        let provider = GeminiProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert!(skills.is_empty());
    }

    #[test]
    fn info_detects_skills_directory() {
        let dir = tempfile::tempdir().unwrap();
        let skills_dir = dir.path().join("skills");
        std::fs::create_dir_all(&skills_dir).unwrap();

        let provider = GeminiProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(info.capabilities.has_skills);
    }
}
