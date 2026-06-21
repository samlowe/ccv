use super::*;
use rayon::prelude::*;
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

    /// Discover project root paths from workspace storage metadata.
    fn discover_project_roots(&self) -> Vec<(String, PathBuf)> {
        let mut projects = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // From workspaceStorage: each workspace has a workspace.json with folder path
        let ws_dir = self.workspace_storage_dir();
        if ws_dir.exists() {
            if let Ok(entries) = fs::read_dir(&ws_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let workspace_path = entry.path();
                    if !workspace_path.is_dir() {
                        continue;
                    }
                    if let Some(root) = read_workspace_folder_path(&workspace_path) {
                        if root.join(".cursor").exists() && seen.insert(root.clone()) {
                            let name = root
                                .file_name()
                                .and_then(|f| f.to_str())
                                .unwrap_or("unknown")
                                .to_string();
                            projects.push((name, root));
                        }
                    }
                }
            }
        }

        projects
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

        // Check for commands in ~/.cursor/commands/ or project-level .cursor/commands/
        let has_home_commands = cursor_home
            .as_ref()
            .is_some_and(|h| h.join("commands").exists());
        let has_project_commands = self
            .discover_project_roots()
            .iter()
            .any(|(_, root)| root.join(".cursor").join("commands").exists());
        let has_commands = has_home_commands || has_project_commands;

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
                has_memories: false,
                has_session_search: true,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let mut sessions = Vec::new();

        collect_workspace_storage_sessions(&self.workspace_storage_dir(), &mut sessions)?;

        if let Some(cursor_home) = self.cursor_home_dir() {
            collect_agent_transcript_sessions(&cursor_home.join("projects"), &mut sessions);
        }

        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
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
                        project: String::new(),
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

    fn search_sessions(
        &self,
        query: &str,
    ) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
        let query_lower = query.to_lowercase();
        if query_lower.is_empty() {
            return Ok(Vec::new());
        }

        // Cursor stores sessions in several formats (SQLite workspace state plus
        // .txt/.jsonl agent transcripts). Rather than re-parse each raw format,
        // reuse the same loaders the viewer uses and search the rendered messages
        // in parallel. session ids here match those from `list_sessions`.
        let sessions = self.list_sessions()?;

        let mut results: Vec<ContentSearchResult> = sessions
            .par_iter()
            .filter_map(|session| {
                let messages = self.load_session(&session.path).ok()?;
                search_session_messages(&messages, &session.id, &query_lower)
            })
            .collect();

        results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
        Ok(results)
    }

    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        let mut commands = Vec::new();

        // Cursor stores custom AI slash commands in ~/.cursor/commands/ as .md files
        if let Some(cursor_home) = self.cursor_home_dir() {
            let commands_dir = cursor_home.join("commands");
            collect_cursor_commands(&commands_dir, "", &mut commands);
        }

        // Scan project directories for project-level commands
        for (project_name, project_root) in self.discover_project_roots() {
            let project_commands_dir = project_root.join(".cursor").join("commands");
            collect_cursor_commands(&project_commands_dir, &project_name, &mut commands);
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
                        project: String::new(),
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

/// Collect commands from a cursor commands directory into the provided vec.
fn collect_cursor_commands(commands_dir: &Path, project: &str, commands: &mut Vec<CommandEntry>) {
    if !commands_dir.exists() {
        return;
    }
    for entry in WalkDir::new(commands_dir)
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
            project: project.to_string(),
            description: description_from_first_line(&content),
            content,
        });
    }
}

/// Read the project folder path from a workspace.json file.
fn read_workspace_folder_path(workspace_path: &Path) -> Option<PathBuf> {
    let content = fs::read_to_string(workspace_path.join("workspace.json")).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&content).ok()?;
    let folder = parsed.get("folder")?.as_str()?;
    let stripped = folder.strip_prefix("file://").unwrap_or(folder);
    let decoded = percent_decode(stripped);
    Some(PathBuf::from(decoded))
}

/// Decode percent-encoded characters in a URI path (e.g. `%20` → ` `, `%23` → `#`).
fn percent_decode(input: &str) -> String {
    let mut result = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&input[i + 1..i + 3], 16) {
                result.push(byte);
                i += 3;
                continue;
            }
        }
        result.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(result).unwrap_or_else(|_| input.to_string())
}

// --- Cursor-specific helpers ---

/// Collect sessions from workspaceStorage SQLite databases.
fn collect_workspace_storage_sessions(
    ws_dir: &Path,
    sessions: &mut Vec<SessionEntry>,
) -> Result<(), Box<dyn std::error::Error>> {
    if !ws_dir.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(ws_dir)? {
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

    Ok(())
}

/// Collect sessions from ~/.cursor/projects/*/agent-transcripts/ (.txt and .jsonl).
fn collect_agent_transcript_sessions(projects_dir: &Path, sessions: &mut Vec<SessionEntry>) {
    if !projects_dir.exists() {
        return;
    }

    let project_entries = match fs::read_dir(projects_dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for project_entry in project_entries.filter_map(|e| e.ok()) {
        let project_path = project_entry.path();
        if !project_path.is_dir() {
            continue;
        }

        let transcripts_dir = project_path.join("agent-transcripts");
        if !transcripts_dir.exists() {
            continue;
        }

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

fn read_workspace_project_name(workspace_path: &Path) -> String {
    let fallback = || {
        workspace_path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("unknown")
            .to_string()
    };

    // workspace.json typically has {"folder": "file:///path/to/project"}
    let content = fs::read_to_string(workspace_path.join("workspace.json")).ok();
    let parsed = content
        .as_deref()
        .and_then(|c| serde_json::from_str::<serde_json::Value>(c).ok());
    let folder = parsed
        .as_ref()
        .and_then(|v| v.get("folder"))
        .and_then(|f| f.as_str());

    match folder {
        Some(f) => {
            let stripped = f.strip_prefix("file://").unwrap_or(f);
            let path = percent_decode(stripped);
            Path::new(&path)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(&path)
                .to_string()
        }
        None => fallback(),
    }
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

    // Collect all chat objects — composerData can be an object or an array
    let chats: Vec<&serde_json::Value> = match data {
        serde_json::Value::Object(obj) => obj.values().collect(),
        serde_json::Value::Array(arr) => arr.iter().collect(),
        _ => vec![],
    };

    let user_roles = ["user", "human"];
    for chat in chats {
        for key in ["messages", "conversation"] {
            if let Some(msgs) = chat.get(key).and_then(|m| m.as_array()) {
                total_messages += msgs.len();
                if first_message.is_none() {
                    first_message = find_first_user_message(msgs, &user_roles);
                }
            }
        }
    }

    (total_messages, first_message)
}

/// Find the first user message text from a message array, truncated to 200 chars.
fn find_first_user_message(msgs: &[serde_json::Value], user_roles: &[&str]) -> Option<String> {
    for msg in msgs {
        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if !user_roles.contains(&role) {
            continue;
        }
        if let Some(text) = extract_cursor_message_text(msg) {
            return Some(if text.len() > 200 {
                format!("{}...", safe_truncate(&text, 200))
            } else {
                text
            });
        }
    }
    None
}

fn count_cursor_legacy_messages(data: &serde_json::Value) -> (usize, Option<String>) {
    let mut total_messages = 0;
    let mut first_message: Option<String> = None;

    let tabs = data.get("tabs").and_then(|t| t.as_array());
    for tab in tabs.into_iter().flatten() {
        let bubbles = match tab.get("bubbles").and_then(|b| b.as_array()) {
            Some(b) => b,
            None => continue,
        };
        total_messages += bubbles.len();
        if first_message.is_some() {
            continue;
        }
        for bubble in bubbles {
            let btype = bubble.get("type").and_then(|t| t.as_str()).unwrap_or("");
            let text = bubble.get("text").and_then(|t| t.as_str()).unwrap_or("");
            if btype == "user" && !text.is_empty() {
                first_message = Some(if text.len() > 200 {
                    format!("{}...", safe_truncate(text, 200))
                } else {
                    text.to_string()
                });
                break;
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
    let chats: Vec<&serde_json::Value> = match data {
        serde_json::Value::Object(obj) => obj.values().collect(),
        serde_json::Value::Array(arr) => arr.iter().collect(),
        _ => vec![],
    };

    for chat in chats {
        for key in ["messages", "conversation"] {
            for msg in chat
                .get(key)
                .and_then(|m| m.as_array())
                .into_iter()
                .flatten()
            {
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

                for tc in msg
                    .get("tool_calls")
                    .and_then(|tc| tc.as_array())
                    .into_iter()
                    .flatten()
                {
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
}

fn extract_cursor_legacy_session_messages(
    data: &serde_json::Value,
    messages: &mut Vec<SessionMessage>,
) {
    let tabs = data.get("tabs").and_then(|t| t.as_array());
    for tab in tabs.into_iter().flatten() {
        for bubble in tab
            .get("bubbles")
            .and_then(|b| b.as_array())
            .into_iter()
            .flatten()
        {
            let btype = bubble
                .get("type")
                .and_then(|t| t.as_str())
                .unwrap_or("user");
            let role = if btype == "ai" || btype == "assistant" {
                "assistant"
            } else {
                "user"
            };
            let text = bubble.get("text").and_then(|t| t.as_str()).unwrap_or("");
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

// --- Agent transcript (.txt) parsing ---
// Cursor stores agent transcripts as plain text files with XML-like tags:
//   <user_query>...</user_query>
//   <cursor_commands>...</cursor_commands>
//   <system_reminder>...</system_reminder>
// Content between tags may span multiple lines.

/// A parsed XML-like tag with its name and inner content.
struct TagBlock<'a> {
    name: &'a str,
    inner: &'a str,
}

/// Extract XML-like `<tag>...</tag>` blocks from content.
/// Returns the parsed tags and whether any were found.
fn extract_xml_tags(content: &str) -> Vec<TagBlock<'_>> {
    let mut tags = Vec::new();
    let mut pos = 0;

    while pos < content.len() {
        let tag_start = match content[pos..].find('<') {
            Some(i) => pos + i,
            None => break,
        };
        let tag_end = match content[tag_start..].find('>') {
            Some(i) => i,
            None => break,
        };

        let tag_name_full = &content[tag_start + 1..tag_start + tag_end];

        // Skip closing tags
        if tag_name_full.starts_with('/') {
            pos = tag_start + tag_end + 1;
            continue;
        }

        let name = tag_name_full.split_whitespace().next().unwrap_or("");
        let closing_tag = format!("</{}>", name);

        match content[tag_start..].find(&closing_tag) {
            Some(close_pos) => {
                let inner_start = tag_start + tag_end + 1;
                let inner_end = tag_start + close_pos;
                tags.push(TagBlock {
                    name,
                    inner: content[inner_start..inner_end].trim(),
                });
                pos = tag_start + close_pos + closing_tag.len();
            }
            None => {
                pos = tag_start + 1;
            }
        }
    }

    tags
}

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

    let tags = extract_xml_tags(&content);

    if tags.is_empty() {
        // No XML tags found — treat each non-empty paragraph as a message
        let paragraphs: Vec<&str> = content
            .split("\n\n")
            .filter(|p| !p.trim().is_empty())
            .collect();
        let first_message = paragraphs.first().map(|p| {
            let trimmed = p.trim();
            if trimmed.len() > 200 {
                format!("{}...", safe_truncate(trimmed, 200))
            } else {
                trimmed.to_string()
            }
        });
        return AgentTranscriptSummary {
            message_count: paragraphs.len(),
            first_message,
        };
    }

    let mut summary = AgentTranscriptSummary::default();
    for tag in &tags {
        match tag.name {
            "user_query" => {
                summary.message_count += 1;
                if summary.first_message.is_none() && !tag.inner.is_empty() {
                    summary.first_message = Some(if tag.inner.len() > 200 {
                        format!("{}...", safe_truncate(tag.inner, 200))
                    } else {
                        tag.inner.to_string()
                    });
                }
            }
            "cursor_commands" | "antml_response" => {
                summary.message_count += 1;
            }
            _ => {}
        }
    }

    summary
}

fn load_agent_transcript(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let content = fs::read_to_string(path)?;
    let tags = extract_xml_tags(&content);

    if tags.is_empty() {
        // No tags found — treat whole file as single message if non-empty
        if !content.trim().is_empty() {
            return Ok(vec![SessionMessage {
                role: "assistant".to_string(),
                content,
                timestamp: None,
                message_type: "text".to_string(),
                tool_use: None,
                tool_result: None,
            }]);
        }
        return Ok(vec![]);
    }

    let mut messages = Vec::new();
    for tag in &tags {
        if tag.inner.is_empty() {
            continue;
        }
        match tag.name {
            "user_query" => {
                messages.push(SessionMessage {
                    role: "user".to_string(),
                    content: tag.inner.to_string(),
                    timestamp: None,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
            "cursor_commands" => {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: String::new(),
                    timestamp: None,
                    message_type: "tool_use".to_string(),
                    tool_use: Some(ToolUseInfo {
                        name: "cursor_commands".to_string(),
                        input_preview: if tag.inner.len() > 500 {
                            format!("{}...", safe_truncate(tag.inner, 500))
                        } else {
                            tag.inner.to_string()
                        },
                    }),
                    tool_result: None,
                });
            }
            "system_reminder" => {}
            _ => {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: tag.inner.to_string(),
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

    #[test]
    fn composer_messages_object_with_both_fields() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "messages": [
                    {"role": "user", "text": "From messages"}
                ],
                "conversation": [
                    {"role": "human", "text": "From conversation"}
                ]
            }
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "From messages");
    }

    #[test]
    fn composer_messages_first_user_not_first_message() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "messages": [
                    {"role": "assistant", "text": "I'm ready"},
                    {"role": "user", "text": "Do the thing"}
                ]
            }
        }"#,
        )
        .unwrap();
        let (count, first) = count_cursor_composer_messages(&data);
        assert_eq!(count, 2);
        assert_eq!(first.unwrap(), "Do the thing");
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

    #[test]
    fn workspace_name_invalid_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("workspace.json"), "not json").unwrap();
        let name = read_workspace_project_name(dir.path());
        // Falls back to directory name
        assert!(!name.is_empty());
    }

    #[test]
    fn workspace_name_no_folder_key() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("workspace.json"), r#"{"other": "value"}"#).unwrap();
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

    // --- session search ---

    #[test]
    fn search_finds_matches_in_jsonl_transcript() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"user","message":{"content":[{"type":"text","text":"How do I parse JSON?"}]}}
{"role":"assistant","message":{"content":[{"type":"text","text":"Use a JSON parser library."}]}}
"#,
        )
        .unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        let result = search_session_messages(&messages, "sess1", "json").unwrap();
        assert_eq!(result.session_id, "sess1");
        // "JSON" in the question, "JSON" in the answer — case-insensitive.
        assert_eq!(result.match_count, 2);
        assert!(result.snippet.unwrap().to_lowercase().contains("json"));
    }

    #[test]
    fn search_matches_tool_use_in_composer_session() {
        let data: serde_json::Value = serde_json::from_str(
            r#"{
            "chat1": {
                "messages": [
                    {"role": "user", "text": "Read the config"},
                    {"role": "assistant", "tool_calls": [
                        {"function": {"name": "read_file", "arguments": "{\"path\": \"settings.json\"}"}}
                    ]}
                ]
            }
        }"#,
        )
        .unwrap();
        let mut messages = Vec::new();
        extract_cursor_composer_session_messages(&data, &mut messages);
        // Matches the tool name ...
        assert!(search_session_messages(&messages, "s", "read_file").is_some());
        // ... and text inside the tool arguments.
        assert!(search_session_messages(&messages, "s", "settings.json").is_some());
    }

    #[test]
    fn search_returns_none_when_no_match() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        std::fs::write(
            &path,
            r#"{"role":"user","message":{"content":[{"type":"text","text":"Hello there"}]}}
"#,
        )
        .unwrap();
        let messages = load_jsonl_transcript(&path).unwrap();
        assert!(search_session_messages(&messages, "sess1", "nonexistent").is_none());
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
