use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use walkdir::WalkDir;

/// Safely truncate a string at a character boundary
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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClaudeFolder {
    pub path: String,
    pub has_sessions: bool,
    pub has_skills: bool,
    pub has_plans: bool,
    pub has_hooks: bool,
    pub has_commands: bool,
    pub has_settings: bool,
    pub settings_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SessionEntry {
    pub id: String,
    pub path: String,
    pub project: String,
    pub timestamp: Option<String>,
    pub first_message: Option<String>,
    pub message_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SessionMessage {
    pub role: String,
    pub content: String,
    pub timestamp: Option<String>,
    pub message_type: String,
    pub tool_use: Option<ToolUseInfo>,
    pub tool_result: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ToolUseInfo {
    pub name: String,
    pub input_preview: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillEntry {
    pub name: String,
    pub path: String,
    pub description: Option<String>,
    pub content: String,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlanEntry {
    pub name: String,
    pub path: String,
    pub content: String,
    pub modified: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HookConfig {
    pub event: String,
    pub matcher: String,
    pub hook_type: String,
    pub command: String,
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommandEntry {
    pub name: String,
    pub path: String,
    pub content: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ContentSearchResult {
    pub session_id: String,
    pub match_count: usize,
    pub snippet: Option<String>,
}

pub fn scan_claude_folder(path: &Path) -> Result<ClaudeFolder, Box<dyn std::error::Error>> {
    let claude_path = path.to_path_buf();

    let projects_dir = claude_path.join("projects");
    let skills_dir = claude_path.join("skills");
    let plans_dir = claude_path.join("plans");
    let commands_dir = claude_path.join("commands");
    let settings_file = claude_path.join("settings.json");

    let has_hooks = if settings_file.exists() {
        let content = fs::read_to_string(&settings_file).unwrap_or_default();
        content.contains("\"hooks\"")
    } else {
        false
    };

    Ok(ClaudeFolder {
        path: claude_path.to_string_lossy().to_string(),
        has_sessions: projects_dir.exists(),
        has_skills: skills_dir.exists(),
        has_plans: plans_dir.exists(),
        has_hooks,
        has_commands: commands_dir.exists(),
        has_settings: settings_file.exists(),
        settings_path: if settings_file.exists() {
            Some(settings_file.to_string_lossy().to_string())
        } else {
            None
        },
    })
}

pub fn list_sessions(claude_path: &Path) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
    let projects_dir = claude_path.join("projects");
    let mut sessions = Vec::new();

    if !projects_dir.exists() {
        return Ok(sessions);
    }

    for project_entry in fs::read_dir(&projects_dir)? {
        let project_entry = project_entry?;
        let project_path = project_entry.path();

        if !project_path.is_dir() {
            continue;
        }

        let project_name = project_entry
            .file_name()
            .to_string_lossy()
            .replace('-', "/");

        for file_entry in fs::read_dir(&project_path)? {
            let file_entry = file_entry?;
            let file_path = file_entry.path();

            if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }

            let session_id = file_path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            let metadata = fs::metadata(&file_path)?;
            let size_bytes = metadata.len();

            let (first_message, timestamp, message_count) =
                parse_session_summary(&file_path).unwrap_or((None, None, 0));

            sessions.push(SessionEntry {
                id: session_id,
                path: file_path.to_string_lossy().to_string(),
                project: project_name.clone(),
                timestamp,
                first_message,
                message_count,
                size_bytes,
            });
        }
    }

    sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    Ok(sessions)
}

fn parse_session_summary(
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

        let msg_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");

        if msg_type == "user" || msg_type == "assistant" {
            message_count += 1;
        }

        if first_timestamp.is_none() {
            if let Some(ts) = value.get("timestamp").and_then(|t| t.as_str()) {
                first_timestamp = Some(ts.to_string());
            }
        }

        if first_user_message.is_none() && msg_type == "user" {
            if let Some(msg) = value.get("message") {
                if let Some(content) = msg.get("content") {
                    let text = if let Some(s) = content.as_str() {
                        s.to_string()
                    } else if let Some(arr) = content.as_array() {
                        arr.iter()
                            .filter_map(|item| {
                                if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                                    item.get("text").and_then(|t| t.as_str()).map(String::from)
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    } else {
                        String::new()
                    };

                    if !text.is_empty() {
                        let truncated = if text.len() > 200 {
                            format!("{}...", safe_truncate(&text, 200))
                        } else {
                            text
                        };
                        first_user_message = Some(truncated);
                    }
                }
            }
        }

        // Only parse first ~50 lines for summary to keep it fast
        if message_count > 50 && first_user_message.is_some() {
            // Estimate remaining by file size
            break;
        }
    }

    Ok((first_user_message, first_timestamp, message_count))
}

pub fn load_session(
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

        let msg_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");

        // Skip non-message types
        if msg_type != "user" && msg_type != "assistant" {
            continue;
        }

        // Skip sidechain messages (subagent internal messages)
        if value
            .get("isSidechain")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            continue;
        }

        let timestamp = value
            .get("timestamp")
            .and_then(|t| t.as_str())
            .map(String::from);

        let role = value
            .get("message")
            .and_then(|m| m.get("role"))
            .and_then(|r| r.as_str())
            .unwrap_or(msg_type)
            .to_string();

        if let Some(msg) = value.get("message") {
            if let Some(content) = msg.get("content") {
                if let Some(text) = content.as_str() {
                    if !text.trim().is_empty() {
                        messages.push(SessionMessage {
                            role: role.clone(),
                            content: text.to_string(),
                            timestamp: timestamp.clone(),
                            message_type: "text".to_string(),
                            tool_use: None,
                            tool_result: None,
                        });
                    }
                } else if let Some(arr) = content.as_array() {
                    let mut text_parts = Vec::new();
                    let mut tool_uses = Vec::new();

                    for item in arr {
                        let item_type = item.get("type").and_then(|t| t.as_str()).unwrap_or("");

                        match item_type {
                            "text" => {
                                if let Some(t) = item.get("text").and_then(|t| t.as_str()) {
                                    if !t.trim().is_empty() {
                                        text_parts.push(t.to_string());
                                    }
                                }
                            }
                            "tool_use" => {
                                let name = item
                                    .get("name")
                                    .and_then(|n| n.as_str())
                                    .unwrap_or("unknown")
                                    .to_string();

                                let input_preview = if let Some(input) = item.get("input") {
                                    let s = serde_json::to_string_pretty(input)
                                        .unwrap_or_default();
                                    if s.len() > 500 {
                                        format!("{}...", safe_truncate(&s, 500))
                                    } else {
                                        s
                                    }
                                } else {
                                    String::new()
                                };

                                tool_uses.push(ToolUseInfo {
                                    name,
                                    input_preview,
                                });
                            }
                            "tool_result" => {
                                let result_content =
                                    if let Some(c) = item.get("content").and_then(|c| c.as_str()) {
                                        c.to_string()
                                    } else if let Some(arr) =
                                        item.get("content").and_then(|c| c.as_array())
                                    {
                                        arr.iter()
                                            .filter_map(|i| {
                                                i.get("text").and_then(|t| t.as_str()).map(String::from)
                                            })
                                            .collect::<Vec<_>>()
                                            .join("\n")
                                    } else {
                                        String::new()
                                    };

                                if !result_content.is_empty() {
                                    let truncated = if result_content.len() > 1000 {
                                        format!("{}...", safe_truncate(&result_content, 1000))
                                    } else {
                                        result_content
                                    };
                                    messages.push(SessionMessage {
                                        role: role.clone(),
                                        content: String::new(),
                                        timestamp: timestamp.clone(),
                                        message_type: "tool_result".to_string(),
                                        tool_use: None,
                                        tool_result: Some(truncated),
                                    });
                                }
                            }
                            _ => {}
                        }
                    }

                    if !text_parts.is_empty() {
                        messages.push(SessionMessage {
                            role: role.clone(),
                            content: text_parts.join("\n"),
                            timestamp: timestamp.clone(),
                            message_type: "text".to_string(),
                            tool_use: None,
                            tool_result: None,
                        });
                    }

                    for tu in tool_uses {
                        messages.push(SessionMessage {
                            role: role.clone(),
                            content: String::new(),
                            timestamp: timestamp.clone(),
                            message_type: "tool_use".to_string(),
                            tool_use: Some(tu),
                            tool_result: None,
                        });
                    }
                }
            }
        }
    }

    Ok(messages)
}

pub fn list_skills(claude_path: &Path) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let skills_dir = claude_path.join("skills");
    let mut skills = Vec::new();

    if !skills_dir.exists() {
        return Ok(skills);
    }

    for entry in WalkDir::new(&skills_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.file_name().and_then(|f| f.to_str()) == Some("SKILL.md") {
            let content = fs::read_to_string(path)?;
            let (frontmatter, _body) = parse_frontmatter(&content);

            let name = frontmatter
                .get("name")
                .cloned()
                .unwrap_or_else(|| {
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

    // Also check for .md files directly in skills directory
    for entry in fs::read_dir(&skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
            && path.extension().and_then(|e| e.to_str()) == Some("md")
            && path.file_name().and_then(|f| f.to_str()) != Some("SKILL.md")
        {
            let content = fs::read_to_string(&path)?;
            let (frontmatter, _body) = parse_frontmatter(&content);

            let name = frontmatter
                .get("name")
                .cloned()
                .unwrap_or_else(|| {
                    path.file_stem()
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

    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

fn parse_frontmatter(content: &str) -> (HashMap<String, String>, String) {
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

pub fn list_plans(claude_path: &Path) -> Result<Vec<PlanEntry>, Box<dyn std::error::Error>> {
    let plans_dir = claude_path.join("plans");
    let mut plans = Vec::new();

    if !plans_dir.exists() {
        return Ok(plans);
    }

    for entry in WalkDir::new(&plans_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.is_file() {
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

    plans.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(plans)
}

pub fn list_hooks(claude_path: &Path) -> Result<Vec<HookConfig>, Box<dyn std::error::Error>> {
    let mut hooks = Vec::new();

    // Check settings.json for hooks
    let settings_path = claude_path.join("settings.json");
    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path)?;
        let settings: serde_json::Value = serde_json::from_str(&content)?;

        if let Some(hooks_obj) = settings.get("hooks").and_then(|h| h.as_object()) {
            for (event, matchers) in hooks_obj {
                if let Some(arr) = matchers.as_array() {
                    for matcher_entry in arr {
                        let matcher = matcher_entry
                            .get("matcher")
                            .and_then(|m| m.as_str())
                            .unwrap_or("")
                            .to_string();

                        if let Some(hook_list) =
                            matcher_entry.get("hooks").and_then(|h| h.as_array())
                        {
                            for hook in hook_list {
                                let hook_type = hook
                                    .get("type")
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("command")
                                    .to_string();

                                let command = hook
                                    .get("command")
                                    .and_then(|c| c.as_str())
                                    .unwrap_or("")
                                    .to_string();

                                hooks.push(HookConfig {
                                    event: event.clone(),
                                    matcher: matcher.clone(),
                                    hook_type,
                                    command,
                                    source: settings_path.to_string_lossy().to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Also check for hook scripts in hooks directory
    let hooks_dir = claude_path.join("hooks");
    if hooks_dir.exists() {
        for entry in fs::read_dir(&hooks_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                hooks.push(HookConfig {
                    event: name.clone(),
                    matcher: String::new(),
                    hook_type: "script".to_string(),
                    command: path.to_string_lossy().to_string(),
                    source: path.to_string_lossy().to_string(),
                });
            }
        }
    }

    // Check for standalone hook scripts in the claude folder
    for entry in fs::read_dir(claude_path)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("sh") {
            let name = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown")
                .to_string();

            // Avoid duplicates
            if !hooks.iter().any(|h| h.command == path.to_string_lossy().to_string()) {
                hooks.push(HookConfig {
                    event: "script".to_string(),
                    matcher: String::new(),
                    hook_type: "script".to_string(),
                    command: path.to_string_lossy().to_string(),
                    source: name,
                });
            }
        }
    }

    Ok(hooks)
}

pub fn list_commands(
    claude_path: &Path,
) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
    let commands_dir = claude_path.join("commands");
    let mut commands = Vec::new();

    if !commands_dir.exists() {
        return Ok(commands);
    }

    for entry in WalkDir::new(&commands_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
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

    commands.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(commands)
}

pub fn search_sessions(
    claude_path: &Path,
    query: &str,
) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
    let projects_dir = claude_path.join("projects");
    let mut results = Vec::new();
    let query_lower = query.to_lowercase();

    if !projects_dir.exists() || query_lower.is_empty() {
        return Ok(results);
    }

    for project_entry in fs::read_dir(&projects_dir)? {
        let project_entry = project_entry?;
        let project_path = project_entry.path();

        if !project_path.is_dir() {
            continue;
        }

        for file_entry in fs::read_dir(&project_path)? {
            let file_entry = file_entry?;
            let file_path = file_entry.path();

            if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }

            let session_id = file_path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            if let Some(hit) = search_session_file(&file_path, &session_id, &query_lower) {
                results.push(hit);
            }
        }
    }

    // Sort by match count descending (most relevant first)
    results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
    Ok(results)
}

fn search_session_file(
    path: &Path,
    session_id: &str,
    query_lower: &str,
) -> Option<ContentSearchResult> {
    let file = fs::File::open(path).ok()?;
    let reader = BufReader::new(file);
    let mut match_count: usize = 0;
    let mut first_snippet: Option<String> = None;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };

        if line.trim().is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let msg_type = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if msg_type != "user" && msg_type != "assistant" {
            continue;
        }

        // Search through message content
        if let Some(msg) = value.get("message") {
            if let Some(content) = msg.get("content") {
                let texts = extract_searchable_text(content);
                for text in &texts {
                    let text_lower = text.to_lowercase();
                    let count = text_lower.matches(query_lower).count();
                    if count > 0 {
                        match_count += count;
                        if first_snippet.is_none() {
                            first_snippet = Some(build_snippet(text, query_lower));
                        }
                    }
                }
            }
        }
    }

    if match_count > 0 {
        Some(ContentSearchResult {
            session_id: session_id.to_string(),
            match_count,
            snippet: first_snippet,
        })
    } else {
        None
    }
}

/// Extract all searchable text strings from a message content value.
fn extract_searchable_text(content: &serde_json::Value) -> Vec<String> {
    let mut texts = Vec::new();

    if let Some(s) = content.as_str() {
        texts.push(s.to_string());
    } else if let Some(arr) = content.as_array() {
        for item in arr {
            let item_type = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
            match item_type {
                "text" => {
                    if let Some(t) = item.get("text").and_then(|t| t.as_str()) {
                        texts.push(t.to_string());
                    }
                }
                "tool_use" => {
                    if let Some(name) = item.get("name").and_then(|n| n.as_str()) {
                        texts.push(name.to_string());
                    }
                    if let Some(input) = item.get("input") {
                        if let Ok(s) = serde_json::to_string(input) {
                            texts.push(s);
                        }
                    }
                }
                "tool_result" => {
                    if let Some(c) = item.get("content").and_then(|c| c.as_str()) {
                        texts.push(c.to_string());
                    } else if let Some(arr) = item.get("content").and_then(|c| c.as_array()) {
                        for i in arr {
                            if let Some(t) = i.get("text").and_then(|t| t.as_str()) {
                                texts.push(t.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    texts
}

/// Build a snippet around the first occurrence of the query in the text.
fn build_snippet(text: &str, query_lower: &str) -> String {
    let text_lower = text.to_lowercase();
    if let Some(pos) = text_lower.find(query_lower) {
        let context_chars = 60;
        let start = if pos > context_chars {
            // Find a safe char boundary
            let mut s = pos - context_chars;
            while s > 0 && !text.is_char_boundary(s) {
                s -= 1;
            }
            s
        } else {
            0
        };
        let end = {
            let mut e = (pos + query_lower.len() + context_chars).min(text.len());
            while e < text.len() && !text.is_char_boundary(e) {
                e += 1;
            }
            e
        };

        let mut snippet = String::new();
        if start > 0 {
            snippet.push_str("...");
        }
        snippet.push_str(&text[start..end]);
        if end < text.len() {
            snippet.push_str("...");
        }
        // Collapse whitespace for cleaner display
        snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
        snippet
    } else {
        safe_truncate(text, 120).to_string()
    }
}
