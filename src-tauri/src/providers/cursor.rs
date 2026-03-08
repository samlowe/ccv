use super::*;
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
                has_session_search: false,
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

                        for t_entry in WalkDir::new(&transcripts_dir)
                            .min_depth(1)
                            .into_iter()
                            .filter_map(|e| e.ok())
                        {
                            let t_path = t_entry.path().to_path_buf();
                            if !t_path.is_file() {
                                continue;
                            }

                            let ext = t_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                            if ext != "txt" && ext != "jsonl" {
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

                            let summary = if ext == "jsonl" {
                                parse_jsonl_transcript_summary(&t_path)
                            } else {
                                parse_agent_transcript_summary(&t_path)
                            };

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

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        // Filter out sessions with no messages
        sessions.retain(|s| s.message_count > 0);
        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        let p = Path::new(path);
        match p.extension().and_then(|e| e.to_str()) {
            Some("txt") => load_agent_transcript(p),
            Some("jsonl") => load_jsonl_transcript(p),
            _ => load_cursor_session(p),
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
                    let (frontmatter, _body) = parse_frontmatter(&content);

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

                    commands.push(CommandEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        description: description_from_first_line(&content),
                        content,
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

                    let modified =
                        fs::metadata(path)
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

fn read_workspace_project_name(workspace_path: &Path) -> String {
    let workspace_json = workspace_path.join("workspace.json");
    if workspace_json.exists() {
        if let Ok(content) = fs::read_to_string(&workspace_json) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) {
                // workspace.json typically has {"folder": "file:///path/to/project"}
                if let Some(folder) = value.get("folder").and_then(|f| f.as_str()) {
                    let path = folder.strip_prefix("file://").unwrap_or(folder);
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

fn get_cursor_chat_summary(
    vscdb_path: &Path,
) -> Result<CursorChatSummary, Box<dyn std::error::Error>> {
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

fn query_item_table(
    conn: &rusqlite::Connection,
    key: &str,
) -> Result<String, Box<dyn std::error::Error>> {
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

fn load_agent_transcript(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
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
            content,
            timestamp: None,
            message_type: "text".to_string(),
            tool_use: None,
            tool_result: None,
        });
    }

    Ok(messages)
}

// --- Agent transcript (.jsonl) parsing ---
// Newer Cursor versions store agent transcripts as JSONL files where each line is:
//   {"role": "user"|"assistant", "message": {"content": [{"type": "text", "text": "..."}]}}

fn parse_jsonl_transcript_summary(path: &Path) -> AgentTranscriptSummary {
    use std::io::{BufRead, BufReader};

    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return AgentTranscriptSummary::default(),
    };

    let mut summary = AgentTranscriptSummary::default();

    for line in BufReader::new(file).lines() {
        let line = match line {
            Ok(l) if !l.trim().is_empty() => l,
            _ => continue,
        };

        let entry: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let role = entry.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if role != "user" && role != "assistant" {
            continue;
        }

        let text = extract_jsonl_message_text(&entry);
        if text.is_none() {
            continue;
        }

        summary.message_count += 1;

        if summary.first_message.is_none() && role == "user" {
            if let Some(ref t) = text {
                summary.first_message = Some(if t.len() > 200 {
                    format!("{}...", safe_truncate(t, 200))
                } else {
                    t.clone()
                });
            }
        }
    }

    summary
}

fn load_jsonl_transcript(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    use std::io::{BufRead, BufReader};

    let file = fs::File::open(path)?;
    let mut messages = Vec::new();

    for line in BufReader::new(file).lines() {
        let line = match line {
            Ok(l) if !l.trim().is_empty() => l,
            _ => continue,
        };

        let entry: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let role = match entry.get("role").and_then(|r| r.as_str()) {
            Some("user") => "user",
            Some("assistant") => "assistant",
            _ => continue,
        };

        if let Some(text) = extract_jsonl_message_text(&entry) {
            if !text.is_empty() {
                messages.push(SessionMessage {
                    role: role.to_string(),
                    content: text,
                    timestamp: None,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
        }
    }

    Ok(messages)
}

/// Extract text from a JSONL transcript entry.
/// Format: {"role": "...", "message": {"content": [{"type": "text", "text": "..."}]}}
fn extract_jsonl_message_text(entry: &serde_json::Value) -> Option<String> {
    let content = entry.get("message")?.get("content")?.as_array()?;
    let text: String = content
        .iter()
        .filter_map(|item| {
            if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                item.get("text").and_then(|t| t.as_str()).map(String::from)
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- extract_cursor_message_text ---

    #[test]
    fn extract_text_from_text_field() {
        let msg: serde_json::Value = serde_json::from_str(r#"{"text": "hello there"}"#).unwrap();
        assert_eq!(extract_cursor_message_text(&msg).unwrap(), "hello there");
    }

    #[test]
    fn extract_text_from_content_string() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"content": "some content"}"#).unwrap();
        assert_eq!(extract_cursor_message_text(&msg).unwrap(), "some content");
    }

    #[test]
    fn extract_text_from_content_array() {
        let msg: serde_json::Value = serde_json::from_str(
            r#"{"content": [{"type": "text", "text": "a"}, {"type": "text", "text": "b"}]}"#,
        )
        .unwrap();
        assert_eq!(extract_cursor_message_text(&msg).unwrap(), "a b");
    }

    #[test]
    fn extract_text_skips_non_text_items() {
        let msg: serde_json::Value = serde_json::from_str(
            r#"{"content": [{"type": "image", "url": "x"}, {"type": "text", "text": "only this"}]}"#,
        )
        .unwrap();
        assert_eq!(extract_cursor_message_text(&msg).unwrap(), "only this");
    }

    #[test]
    fn extract_text_empty() {
        let msg: serde_json::Value = serde_json::from_str(r#"{"text": ""}"#).unwrap();
        assert!(extract_cursor_message_text(&msg).is_none());
    }

    #[test]
    fn extract_text_prefers_text_over_content() {
        let msg: serde_json::Value =
            serde_json::from_str(r#"{"text": "from text", "content": "from content"}"#).unwrap();
        assert_eq!(extract_cursor_message_text(&msg).unwrap(), "from text");
    }

    // --- count_cursor_composer_messages ---

    #[test]
    fn composer_messages_object_format() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "messages": [
                    {"role": "user", "text": "Hello"},
                    {"role": "assistant", "text": "Hi"}
                ]
            }
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "Hello");
    }

    #[test]
    fn composer_messages_array_format() {
        let data: serde_json::Value = serde_json::from_str(
            r#"[
            {
                "messages": [
                    {"role": "user", "text": "What is Rust?"},
                    {"role": "assistant", "text": "A language."}
                ]
            }
        ]"#,
        )
        .unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "What is Rust?");
    }

    #[test]
    fn composer_messages_conversation_field() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "conversation": [
                    {"role": "human", "text": "Hey"},
                    {"role": "assistant", "text": "Hello"}
                ]
            }
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "Hey");
    }

    #[test]
    fn composer_messages_empty() {
        let data: serde_json::Value = serde_json::from_str(r#"{}"#).unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 0);
        assert!(first.is_none());
    }

    // --- count_cursor_legacy_messages ---

    #[test]
    fn legacy_messages_basic() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "tabs": [
                {
                    "bubbles": [
                        {"type": "user", "text": "Fix this bug"},
                        {"type": "ai", "text": "Sure, here's the fix"}
                    ]
                }
            ]
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_legacy_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "Fix this bug");
    }

    #[test]
    fn legacy_messages_multiple_tabs() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "tabs": [
                {"bubbles": [{"type": "user", "text": "Tab 1"}]},
                {"bubbles": [{"type": "user", "text": "Tab 2"}]}
            ]
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_legacy_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "Tab 1");
    }

    #[test]
    fn legacy_messages_empty() {
        let data: serde_json::Value = serde_json::from_str(r#"{"tabs": []}"#).unwrap();
        let (count, first) = count_cursor_legacy_messages(&data);
        assert_eq!(count, 0);
        assert!(first.is_none());
    }

    // --- extract_cursor_composer_session_messages ---

    #[test]
    fn composer_session_text_and_tool_calls() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "messages": [
                    {"role": "user", "text": "Read the file"},
                    {"role": "assistant", "text": "Sure", "tool_calls": [
                        {"function": {"name": "read_file", "arguments": "{\"path\": \"a.rs\"}"}}
                    ]}
                ]
            }
        }"#,
        )
        .unwrap();
        let mut messages = Vec::new();
        extract_cursor_composer_session_messages(&data, &mut messages);
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Read the file");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "Sure");
        assert_eq!(messages[2].message_type, "tool_use");
        assert_eq!(messages[2].tool_use.as_ref().unwrap().name, "read_file");
    }

    // --- extract_cursor_legacy_session_messages ---

    #[test]
    fn legacy_session_messages() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "tabs": [{
                "bubbles": [
                    {"type": "user", "text": "Hello"},
                    {"type": "ai", "text": "Hi!"},
                    {"type": "assistant", "text": "Also hi"}
                ]
            }]
        }"#,
        )
        .unwrap();
        let mut messages = Vec::new();
        extract_cursor_legacy_session_messages(&data, &mut messages);
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[2].role, "assistant");
    }

    // --- read_workspace_project_name ---

    #[test]
    fn workspace_name_from_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("workspace.json"),
            r#"{"folder": "file:///home/user/my-project"}"#,
        )
        .unwrap();
        assert_eq!(read_workspace_project_name(dir.path()), "my-project");
    }

    #[test]
    fn workspace_name_no_json() {
        let dir = tempfile::tempdir().unwrap();
        let name = read_workspace_project_name(dir.path());
        // Falls back to directory name
        assert!(!name.is_empty());
    }

    // --- Agent transcript summary ---

    #[test]
    fn transcript_summary_xml_tags() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(
            &path,
            "<user_query>Fix the bug</user_query>\n<cursor_commands>edit file</cursor_commands>\n",
        )
        .unwrap();
        let summary = parse_agent_transcript_summary(&path);
        assert_eq!(summary.message_count, 2);
        assert_eq!(summary.first_message.unwrap(), "Fix the bug");
    }

    #[test]
    fn transcript_summary_skips_system_reminder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(
            &path,
            "<system_reminder>ignore this</system_reminder>\n<user_query>Real question</user_query>\n",
        )
        .unwrap();
        let summary = parse_agent_transcript_summary(&path);
        // system_reminder doesn't count, only user_query
        assert_eq!(summary.message_count, 1);
        assert_eq!(summary.first_message.unwrap(), "Real question");
    }

    #[test]
    fn transcript_summary_paragraph_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(&path, "First paragraph\n\nSecond paragraph\n\nThird\n").unwrap();
        let summary = parse_agent_transcript_summary(&path);
        assert_eq!(summary.message_count, 3);
        assert_eq!(summary.first_message.unwrap(), "First paragraph");
    }

    // --- Agent transcript loading ---

    #[test]
    fn load_transcript_xml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(
            &path,
            "<user_query>What is 2+2?</user_query>\n<antml_response>4</antml_response>\n",
        )
        .unwrap();
        let messages = load_agent_transcript(&path).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "What is 2+2?");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "4");
    }

    #[test]
    fn load_transcript_cursor_commands() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(&path, "<cursor_commands>run tests</cursor_commands>\n").unwrap();
        let messages = load_agent_transcript(&path).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].message_type, "tool_use");
        assert_eq!(
            messages[0].tool_use.as_ref().unwrap().name,
            "cursor_commands"
        );
        assert_eq!(
            messages[0].tool_use.as_ref().unwrap().input_preview,
            "run tests"
        );
    }

    #[test]
    fn load_transcript_skips_system_reminder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(
            &path,
            "<system_reminder>skip me</system_reminder>\n<user_query>Hello</user_query>\n",
        )
        .unwrap();
        let messages = load_agent_transcript(&path).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello");
    }

    #[test]
    fn load_transcript_plain_text_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(&path, "Just plain text, no tags.").unwrap();
        let messages = load_agent_transcript(&path).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].role, "assistant");
        assert_eq!(messages[0].content, "Just plain text, no tags.");
    }

    #[test]
    fn load_transcript_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.txt");
        std::fs::write(&path, "").unwrap();
        let messages = load_agent_transcript(&path).unwrap();
        assert!(messages.is_empty());
    }

    // --- JSONL transcript summary ---

    #[test]
    fn jsonl_summary_basic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"user","message":{"content":[{"type":"text","text":"Fix the bug"}]}}
{"role":"assistant","message":{"content":[{"type":"text","text":"Sure, fixing it now."}]}}
"#,
        )
        .unwrap();
        let summary = parse_jsonl_transcript_summary(&path);
        assert_eq!(summary.message_count, 2);
        assert_eq!(summary.first_message.unwrap(), "Fix the bug");
    }

    #[test]
    fn jsonl_summary_empty_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(&path, "").unwrap();
        let summary = parse_jsonl_transcript_summary(&path);
        assert_eq!(summary.message_count, 0);
        assert!(summary.first_message.is_none());
    }

    #[test]
    fn jsonl_summary_skips_invalid_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"not valid json
{"role":"user","message":{"content":[{"type":"text","text":"Hello"}]}}
"#,
        )
        .unwrap();
        let summary = parse_jsonl_transcript_summary(&path);
        assert_eq!(summary.message_count, 1);
        assert_eq!(summary.first_message.unwrap(), "Hello");
    }

    // --- JSONL transcript loading ---

    #[test]
    fn load_jsonl_basic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"user","message":{"content":[{"type":"text","text":"What is 2+2?"}]}}
{"role":"assistant","message":{"content":[{"type":"text","text":"4"}]}}
"#,
        )
        .unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "What is 2+2?");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "4");
    }

    #[test]
    fn load_jsonl_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(&path, "").unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        assert!(messages.is_empty());
    }

    #[test]
    fn load_jsonl_skips_unknown_roles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"system","message":{"content":[{"type":"text","text":"System prompt"}]}}
{"role":"user","message":{"content":[{"type":"text","text":"Hello"}]}}
"#,
        )
        .unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].role, "user");
    }

    #[test]
    fn load_jsonl_multi_content_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"assistant","message":{"content":[{"type":"text","text":"Part 1"},{"type":"text","text":"Part 2"}]}}
"#,
        )
        .unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].content, "Part 1\nPart 2");
    }
}
