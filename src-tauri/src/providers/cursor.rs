use super::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct CursorProvider {
    /// Path to Cursor's User directory (e.g., ~/.config/Cursor/User)
    path: PathBuf,
}

impl CursorProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn workspace_storage_dir(&self) -> PathBuf {
        self.path.join("workspaceStorage")
    }

    fn global_storage_dir(&self) -> PathBuf {
        self.path.join("globalStorage")
    }

    fn cursor_home_dir(&self) -> Option<PathBuf> {
        dirs::home_dir().map(|h| h.join(".cursor"))
    }
}

impl Provider for CursorProvider {
    fn info(&self) -> ProviderInfo {
        let ws_dir = self.workspace_storage_dir();
        let settings_file = self.path.join("settings.json");
        let cursor_home = self.cursor_home_dir();
        let has_instructions = cursor_home
            .as_ref()
            .is_some_and(|h| h.join("rules").exists());

        ProviderInfo {
            id: "cursor".to_string(),
            name: "Cursor".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: ws_dir.exists(),
                has_instructions,
                has_config: settings_file.exists(),
                has_skills: false,
                has_plans: false,
                has_hooks: false,
                has_commands: false,
                has_rules: false,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let ws_dir = self.workspace_storage_dir();
        let mut sessions = Vec::new();

        if !ws_dir.exists() {
            return Ok(sessions);
        }

        for entry in fs::read_dir(&ws_dir)? {
            let entry = entry?;
            let workspace_path = entry.path();

            if !workspace_path.is_dir() {
                continue;
            }

            let vscdb_path = workspace_path.join("state.vscdb");
            if !vscdb_path.exists() {
                continue;
            }

            // Read workspace.json to get the project path
            let project_name = read_workspace_project_name(&workspace_path);

            let metadata = fs::metadata(&vscdb_path)?;
            let size_bytes = metadata.len();

            // Use the workspace hash as session ID
            let workspace_id = workspace_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown")
                .to_string();

            let modified = metadata.modified().ok().map(|t| {
                let datetime: chrono::DateTime<chrono::Utc> = t.into();
                datetime.to_rfc3339()
            });

            // Try to get chat count from the database
            let chat_info = get_cursor_chat_summary(&vscdb_path).unwrap_or_default();

            sessions.push(SessionEntry {
                id: workspace_id,
                path: vscdb_path.to_string_lossy().to_string(),
                project: project_name,
                timestamp: modified,
                first_message: chat_info.first_message,
                message_count: chat_info.message_count,
                size_bytes,
            });
        }

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        // Filter out workspaces with no chats
        sessions.retain(|s| s.message_count > 0);
        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        load_cursor_session(Path::new(path))
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        let mut instructions = Vec::new();

        // Check ~/.cursor/rules/ for .mdc files
        if let Some(cursor_home) = self.cursor_home_dir() {
            let rules_dir = cursor_home.join("rules");
            if rules_dir.exists() {
                for entry in WalkDir::new(&rules_dir)
                    .min_depth(1)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }

                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    if ext != "mdc" && ext != "md" {
                        continue;
                    }

                    let content = fs::read_to_string(path).unwrap_or_default();
                    let (frontmatter, _body) = parse_mdc_frontmatter(&content);

                    let name = path
                        .file_stem()
                        .and_then(|f| f.to_str())
                        .unwrap_or("unknown")
                        .to_string();

                    let description = frontmatter.get("description").cloned();

                    instructions.push(InstructionEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        content,
                        scope: "global".to_string(),
                        description,
                        frontmatter,
                    });
                }
            }
        }

        instructions.sort_by(|a, b| a.name.cmp(&b.name));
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
}

// --- Cursor-specific helpers ---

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

fn parse_mdc_frontmatter(content: &str) -> (HashMap<String, String>, String) {
    let mut frontmatter = HashMap::new();

    if !content.starts_with("---") {
        return (frontmatter, content.to_string());
    }

    let rest = &content[3..];
    if let Some(end_idx) = rest.find("\n---") {
        let fm_str = &rest[..end_idx];
        let body = &rest[end_idx + 4..];

        for line in fm_str.lines() {
            let line = line.trim();
            if let Some(colon_idx) = line.find(':') {
                let key = line[..colon_idx].trim().to_string();
                let value = line[colon_idx + 1..].trim().to_string();
                frontmatter.insert(key, value);
            }
        }

        return (frontmatter, body.trim_start().to_string());
    }

    (frontmatter, content.to_string())
}

fn read_workspace_project_name(workspace_path: &Path) -> String {
    let workspace_json = workspace_path.join("workspace.json");
    if workspace_json.exists() {
        if let Ok(content) = fs::read_to_string(&workspace_json) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) {
                // workspace.json typically has {"folder": "file:///path/to/project"}
                if let Some(folder) = value.get("folder").and_then(|f| f.as_str()) {
                    let path = folder
                        .strip_prefix("file://")
                        .unwrap_or(folder);
                    // Return just the last component as project name
                    return Path::new(path)
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or(path)
                        .to_string();
                }
            }
        }
    }

    workspace_path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("unknown")
        .to_string()
}

#[derive(Default)]
struct CursorChatSummary {
    first_message: Option<String>,
    message_count: usize,
}

fn get_cursor_chat_summary(vscdb_path: &Path) -> Result<CursorChatSummary, Box<dyn std::error::Error>> {
    let conn = rusqlite::Connection::open_with_flags(
        vscdb_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;

    let mut summary = CursorChatSummary::default();

    // Try the newer composer.composerData key first
    if let Ok(data) = query_item_table(&conn, "composer.composerData") {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&data) {
            let (count, first_msg) = count_cursor_composer_messages(&parsed);
            if count > 0 {
                summary.message_count = count;
                summary.first_message = first_msg;
                return Ok(summary);
            }
        }
    }

    // Fall back to legacy chat data key
    if let Ok(data) = query_item_table(&conn, "workbench.panel.aichat.view.aichat.chatdata") {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&data) {
            let (count, first_msg) = count_cursor_legacy_messages(&parsed);
            if count > 0 {
                summary.message_count = count;
                summary.first_message = first_msg;
                return Ok(summary);
            }
        }
    }

    Ok(summary)
}

fn query_item_table(conn: &rusqlite::Connection, key: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut stmt = conn.prepare("SELECT value FROM ItemTable WHERE key = ?1")?;
    let value: String = stmt.query_row(rusqlite::params![key], |row| row.get(0))?;
    Ok(value)
}

fn count_cursor_composer_messages(data: &serde_json::Value) -> (usize, Option<String>) {
    let mut total_messages = 0;
    let mut first_message: Option<String> = None;

    // composerData can be an object with chats/conversations as values
    if let Some(obj) = data.as_object() {
        for (_key, chat) in obj {
            if let Some(messages) = chat.get("messages").and_then(|m| m.as_array()) {
                total_messages += messages.len();
                if first_message.is_none() {
                    for msg in messages {
                        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
                        if role == "user" {
                            if let Some(text) = extract_cursor_message_text(msg) {
                                first_message = Some(if text.len() > 200 {
                                    format!("{}...", safe_truncate(&text, 200))
                                } else {
                                    text
                                });
                                break;
                            }
                        }
                    }
                }
            }
            // Also try "conversation" field
            if let Some(conversation) = chat.get("conversation").and_then(|c| c.as_array()) {
                total_messages += conversation.len();
                if first_message.is_none() {
                    for msg in conversation {
                        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
                        if role == "user" || role == "human" {
                            if let Some(text) = extract_cursor_message_text(msg) {
                                first_message = Some(if text.len() > 200 {
                                    format!("{}...", safe_truncate(&text, 200))
                                } else {
                                    text
                                });
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    // composerData can also be an array
    if let Some(arr) = data.as_array() {
        for chat in arr {
            if let Some(messages) = chat.get("messages").and_then(|m| m.as_array()) {
                total_messages += messages.len();
                if first_message.is_none() {
                    for msg in messages {
                        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
                        if role == "user" {
                            if let Some(text) = extract_cursor_message_text(msg) {
                                first_message = Some(if text.len() > 200 {
                                    format!("{}...", safe_truncate(&text, 200))
                                } else {
                                    text
                                });
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    (total_messages, first_message)
}

fn count_cursor_legacy_messages(data: &serde_json::Value) -> (usize, Option<String>) {
    let mut total_messages = 0;
    let mut first_message: Option<String> = None;

    // Legacy format uses tabs[] with bubbles[]
    if let Some(tabs) = data.get("tabs").and_then(|t| t.as_array()) {
        for tab in tabs {
            if let Some(bubbles) = tab.get("bubbles").and_then(|b| b.as_array()) {
                total_messages += bubbles.len();
                if first_message.is_none() {
                    for bubble in bubbles {
                        let btype = bubble.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        if btype == "user" {
                            if let Some(text) = bubble.get("text").and_then(|t| t.as_str()) {
                                if !text.is_empty() {
                                    first_message = Some(if text.len() > 200 {
                                        format!("{}...", safe_truncate(text, 200))
                                    } else {
                                        text.to_string()
                                    });
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    (total_messages, first_message)
}

fn extract_cursor_message_text(msg: &serde_json::Value) -> Option<String> {
    // Try direct text/content field
    if let Some(text) = msg.get("text").and_then(|t| t.as_str()) {
        if !text.is_empty() {
            return Some(text.to_string());
        }
    }
    if let Some(content) = msg.get("content").and_then(|c| c.as_str()) {
        if !content.is_empty() {
            return Some(content.to_string());
        }
    }
    // Try content array
    if let Some(arr) = msg.get("content").and_then(|c| c.as_array()) {
        let text: String = arr
            .iter()
            .filter_map(|item| {
                if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                    item.get("text").and_then(|t| t.as_str()).map(String::from)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

fn load_cursor_session(
    vscdb_path: &Path,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let conn = rusqlite::Connection::open_with_flags(
        vscdb_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;

    let mut messages = Vec::new();

    // Try composer.composerData first
    if let Ok(data) = query_item_table(&conn, "composer.composerData") {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&data) {
            extract_cursor_composer_session_messages(&parsed, &mut messages);
            if !messages.is_empty() {
                return Ok(messages);
            }
        }
    }

    // Fall back to legacy format
    if let Ok(data) = query_item_table(&conn, "workbench.panel.aichat.view.aichat.chatdata") {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&data) {
            extract_cursor_legacy_session_messages(&parsed, &mut messages);
        }
    }

    Ok(messages)
}

fn extract_cursor_composer_session_messages(
    data: &serde_json::Value,
    messages: &mut Vec<SessionMessage>,
) {
    let process_chat = |chat: &serde_json::Value, messages: &mut Vec<SessionMessage>| {
        let msg_arrays = [
            chat.get("messages").and_then(|m| m.as_array()),
            chat.get("conversation").and_then(|c| c.as_array()),
        ];

        for msg_array in msg_arrays.iter().flatten() {
            for msg in *msg_array {
                let role = msg
                    .get("role")
                    .and_then(|r| r.as_str())
                    .unwrap_or("user")
                    .to_string();

                if let Some(text) = extract_cursor_message_text(msg) {
                    messages.push(SessionMessage {
                        role: role.clone(),
                        content: text,
                        timestamp: None,
                        message_type: "text".to_string(),
                        tool_use: None,
                        tool_result: None,
                    });
                }

                // Check for tool calls
                if let Some(tool_calls) = msg.get("tool_calls").and_then(|tc| tc.as_array()) {
                    for tc in tool_calls {
                        let name = tc
                            .get("function")
                            .and_then(|f| f.get("name"))
                            .and_then(|n| n.as_str())
                            .unwrap_or("unknown")
                            .to_string();

                        let input_preview = tc
                            .get("function")
                            .and_then(|f| f.get("arguments"))
                            .and_then(|a| a.as_str())
                            .unwrap_or("")
                            .to_string();

                        let truncated = if input_preview.len() > 500 {
                            format!("{}...", safe_truncate(&input_preview, 500))
                        } else {
                            input_preview
                        };

                        messages.push(SessionMessage {
                            role: role.clone(),
                            content: String::new(),
                            timestamp: None,
                            message_type: "tool_use".to_string(),
                            tool_use: Some(ToolUseInfo {
                                name,
                                input_preview: truncated,
                            }),
                            tool_result: None,
                        });
                    }
                }
            }
        }
    };

    if let Some(obj) = data.as_object() {
        for (_key, chat) in obj {
            process_chat(chat, messages);
        }
    }
    if let Some(arr) = data.as_array() {
        for chat in arr {
            process_chat(chat, messages);
        }
    }
}

fn extract_cursor_legacy_session_messages(
    data: &serde_json::Value,
    messages: &mut Vec<SessionMessage>,
) {
    if let Some(tabs) = data.get("tabs").and_then(|t| t.as_array()) {
        for tab in tabs {
            if let Some(bubbles) = tab.get("bubbles").and_then(|b| b.as_array()) {
                for bubble in bubbles {
                    let btype = bubble
                        .get("type")
                        .and_then(|t| t.as_str())
                        .unwrap_or("user");

                    let role = if btype == "ai" || btype == "assistant" {
                        "assistant"
                    } else {
                        "user"
                    };

                    if let Some(text) = bubble.get("text").and_then(|t| t.as_str()) {
                        if !text.is_empty() {
                            messages.push(SessionMessage {
                                role: role.to_string(),
                                content: text.to_string(),
                                timestamp: None,
                                message_type: "text".to_string(),
                                tool_use: None,
                                tool_result: None,
                            });
                        }
                    }
                }
            }
        }
    }
}
