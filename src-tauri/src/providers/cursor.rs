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

        // Check both workspaceStorage (SQLite) and ~/.cursor/projects (agent-transcripts)
        let has_agent_transcripts = cursor_home
            .as_ref()
            .is_some_and(|h| h.join("projects").exists());

        // Check for commands in ~/.cursor/commands/
        let has_commands = cursor_home
            .as_ref()
            .is_some_and(|h| h.join("commands").exists());

        // Check for plans in ~/.cursor/plans/
        let has_plans = cursor_home
            .as_ref()
            .is_some_and(|h| h.join("plans").exists());

        ProviderInfo {
            id: "cursor".to_string(),
            name: "Cursor".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: ws_dir.exists() || has_agent_transcripts,
                has_instructions,
                has_config: settings_file.exists(),
                has_skills: false,
                has_plans,
                has_hooks: false,
                has_commands,
                has_rules: false,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let mut sessions = Vec::new();

        // Source 1: workspaceStorage SQLite databases
        let ws_dir = self.workspace_storage_dir();
        if ws_dir.exists() {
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

                let project_name = read_workspace_project_name(&workspace_path);

                let metadata = fs::metadata(&vscdb_path)?;
                let size_bytes = metadata.len();

                let workspace_id = workspace_path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                let modified = metadata.modified().ok().map(|t| {
                    let datetime: chrono::DateTime<chrono::Utc> = t.into();
                    datetime.to_rfc3339()
                });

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
        }

        // Source 2: ~/.cursor/projects/*/agent-transcripts/*.txt
        if let Some(cursor_home) = self.cursor_home_dir() {
            let projects_dir = cursor_home.join("projects");
            if projects_dir.exists() {
                if let Ok(project_entries) = fs::read_dir(&projects_dir) {
                    for project_entry in project_entries.filter_map(|e| e.ok()) {
                        let project_path = project_entry.path();
                        if !project_path.is_dir() {
                            continue;
                        }

                        let transcripts_dir = project_path.join("agent-transcripts");
                        if !transcripts_dir.exists() {
                            continue;
                        }

                        // Derive project name from directory name (e.g., "home-user-repo" -> "repo")
                        let project_dir_name = project_path
                            .file_name()
                            .and_then(|f| f.to_str())
                            .unwrap_or("unknown");
                        let project_name = project_dir_name
                            .rsplit('-')
                            .next()
                            .unwrap_or(project_dir_name)
                            .to_string();

                        if let Ok(transcript_entries) = fs::read_dir(&transcripts_dir) {
                            for t_entry in transcript_entries.filter_map(|e| e.ok()) {
                                let t_path = t_entry.path();
                                if !t_path.is_file() {
                                    continue;
                                }

                                let ext = t_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                                if ext != "txt" {
                                    continue;
                                }

                                let metadata = match fs::metadata(&t_path) {
                                    Ok(m) => m,
                                    Err(_) => continue,
                                };
                                let size_bytes = metadata.len();

                                let session_id = t_path
                                    .file_stem()
                                    .and_then(|f| f.to_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                let modified = metadata.modified().ok().map(|t| {
                                    let datetime: chrono::DateTime<chrono::Utc> = t.into();
                                    datetime.to_rfc3339()
                                });

                                let summary = parse_agent_transcript_summary(&t_path);

                                sessions.push(SessionEntry {
                                    id: session_id,
                                    path: t_path.to_string_lossy().to_string(),
                                    project: project_name.clone(),
                                    timestamp: modified,
                                    first_message: summary.first_message,
                                    message_count: summary.message_count,
                                    size_bytes,
                                });
                            }
                        }
                    }
                }
            }
        }

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        // Filter out sessions with no messages
        sessions.retain(|s| s.message_count > 0);
        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        let p = Path::new(path);
        if p.extension().and_then(|e| e.to_str()) == Some("txt") {
            load_agent_transcript(p)
        } else {
            load_cursor_session(p)
        }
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

    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        let mut commands = Vec::new();

        // Cursor stores custom AI slash commands in ~/.cursor/commands/ as .md files
        if let Some(cursor_home) = self.cursor_home_dir() {
            let commands_dir = cursor_home.join("commands");
            if commands_dir.exists() {
                for entry in WalkDir::new(&commands_dir)
                    .min_depth(1)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }

                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    if ext != "md" && ext != "mdc" {
                        continue;
                    }

                    let content = fs::read_to_string(path).unwrap_or_default();
                    let name = path
                        .file_stem()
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

                    commands.push(CommandEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        content,
                        description,
                    });
                }
            }
        }

        commands.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(commands)
    }

    fn list_plans(&self) -> Result<Vec<PlanEntry>, Box<dyn std::error::Error>> {
        let mut plans = Vec::new();

        // Cursor stores plans in ~/.cursor/plans/ as .plan.md files
        if let Some(cursor_home) = self.cursor_home_dir() {
            let plans_dir = cursor_home.join("plans");
            if plans_dir.exists() {
                for entry in WalkDir::new(&plans_dir)
                    .min_depth(1)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }

                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    if ext != "md" {
                        continue;
                    }

                    let content = fs::read_to_string(path).unwrap_or_default();
                    let name = path
                        .file_stem()
                        .and_then(|f| f.to_str())
                        .unwrap_or("unknown")
                        .to_string();

                    let modified = fs::metadata(path)
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .map(|t| {
                            let datetime: chrono::DateTime<chrono::Utc> = t.into();
                            datetime.to_rfc3339()
                        });

                    plans.push(PlanEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        content,
                        modified,
                    });
                }
            }
        }

        plans.sort_by(|a, b| b.modified.cmp(&a.modified));
        Ok(plans)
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

// --- Agent transcript (.txt) parsing ---
// Cursor stores agent transcripts as plain text files with XML-like tags:
//   <user_query>...</user_query>
//   <cursor_commands>...</cursor_commands>
//   <system_reminder>...</system_reminder>
// Content between tags may span multiple lines.

#[derive(Default)]
struct AgentTranscriptSummary {
    first_message: Option<String>,
    message_count: usize,
}

fn parse_agent_transcript_summary(path: &Path) -> AgentTranscriptSummary {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return AgentTranscriptSummary::default(),
    };

    let mut summary = AgentTranscriptSummary::default();

    // Count tagged sections as messages
    let mut pos = 0;
    while pos < content.len() {
        if let Some(tag_start) = content[pos..].find('<') {
            let abs_start = pos + tag_start;
            if let Some(tag_end) = content[abs_start..].find('>') {
                let tag_name_full = &content[abs_start + 1..abs_start + tag_end];
                // Skip closing tags
                if tag_name_full.starts_with('/') {
                    pos = abs_start + tag_end + 1;
                    continue;
                }
                let tag_name = tag_name_full.split_whitespace().next().unwrap_or("");
                let closing_tag = format!("</{}>", tag_name);
                if let Some(close_pos) = content[abs_start..].find(&closing_tag) {
                    let inner_start = abs_start + tag_end + 1;
                    let inner_end = abs_start + close_pos;
                    let inner = content[inner_start..inner_end].trim();

                    if tag_name == "user_query" {
                        summary.message_count += 1;
                        if summary.first_message.is_none() && !inner.is_empty() {
                            summary.first_message = Some(if inner.len() > 200 {
                                format!("{}...", safe_truncate(inner, 200))
                            } else {
                                inner.to_string()
                            });
                        }
                    } else if tag_name == "cursor_commands" || tag_name == "antml_response" {
                        summary.message_count += 1;
                    }

                    pos = abs_start + close_pos + closing_tag.len();
                    continue;
                }
            }
            pos = abs_start + 1;
        } else {
            break;
        }
    }

    // If no XML tags found, treat each non-empty paragraph as a message
    if summary.message_count == 0 {
        let paragraphs: Vec<&str> = content
            .split("\n\n")
            .filter(|p| !p.trim().is_empty())
            .collect();
        summary.message_count = paragraphs.len();
        if let Some(first) = paragraphs.first() {
            let trimmed = first.trim();
            summary.first_message = Some(if trimmed.len() > 200 {
                format!("{}...", safe_truncate(trimmed, 200))
            } else {
                trimmed.to_string()
            });
        }
    }

    summary
}

fn load_agent_transcript(
    path: &Path,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let content = fs::read_to_string(path)?;
    let mut messages = Vec::new();

    let mut pos = 0;
    while pos < content.len() {
        if let Some(tag_start) = content[pos..].find('<') {
            let abs_start = pos + tag_start;
            if let Some(tag_end) = content[abs_start..].find('>') {
                let tag_name_full = &content[abs_start + 1..abs_start + tag_end];
                if tag_name_full.starts_with('/') {
                    pos = abs_start + tag_end + 1;
                    continue;
                }
                let tag_name = tag_name_full.split_whitespace().next().unwrap_or("");
                let closing_tag = format!("</{}>", tag_name);
                if let Some(close_pos) = content[abs_start..].find(&closing_tag) {
                    let inner_start = abs_start + tag_end + 1;
                    let inner_end = abs_start + close_pos;
                    let inner = content[inner_start..inner_end].trim();

                    match tag_name {
                        "user_query" => {
                            if !inner.is_empty() {
                                messages.push(SessionMessage {
                                    role: "user".to_string(),
                                    content: inner.to_string(),
                                    timestamp: None,
                                    message_type: "text".to_string(),
                                    tool_use: None,
                                    tool_result: None,
                                });
                            }
                        }
                        "cursor_commands" => {
                            if !inner.is_empty() {
                                messages.push(SessionMessage {
                                    role: "assistant".to_string(),
                                    content: String::new(),
                                    timestamp: None,
                                    message_type: "tool_use".to_string(),
                                    tool_use: Some(ToolUseInfo {
                                        name: "cursor_commands".to_string(),
                                        input_preview: if inner.len() > 500 {
                                            format!("{}...", safe_truncate(inner, 500))
                                        } else {
                                            inner.to_string()
                                        },
                                    }),
                                    tool_result: None,
                                });
                            }
                        }
                        "system_reminder" => {
                            // Skip system reminders
                        }
                        _ => {
                            // Any other tagged content — show as assistant message
                            if !inner.is_empty() {
                                messages.push(SessionMessage {
                                    role: "assistant".to_string(),
                                    content: inner.to_string(),
                                    timestamp: None,
                                    message_type: "text".to_string(),
                                    tool_use: None,
                                    tool_result: None,
                                });
                            }
                        }
                    }

                    pos = abs_start + close_pos + closing_tag.len();
                    continue;
                }
            }
            pos = abs_start + 1;
        } else {
            // No more tags; add remaining text as assistant message if non-empty
            let remaining = content[pos..].trim();
            if !remaining.is_empty() {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: remaining.to_string(),
                    timestamp: None,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
            break;
        }
    }

    // Fallback: if no tags found, treat whole file as single message
    if messages.is_empty() && !content.trim().is_empty() {
        messages.push(SessionMessage {
            role: "assistant".to_string(),
            content: content,
            timestamp: None,
            message_type: "text".to_string(),
            tool_use: None,
            tool_result: None,
        });
    }

    Ok(messages)
}
