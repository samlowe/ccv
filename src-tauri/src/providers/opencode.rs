use super::*;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub struct OpenCodeProvider {
    /// Path to ~/.local/share/opencode
    data_path: PathBuf,
    /// Path to ~/.config/opencode
    config_path: PathBuf,
}

impl OpenCodeProvider {
    pub fn new(data_path: PathBuf, config_path: PathBuf) -> Self {
        Self {
            data_path,
            config_path,
        }
    }

    /// Find the global config file: ~/.config/opencode/opencode.json or ~/.opencode.json
    fn find_config_file(&self) -> Option<PathBuf> {
        let xdg_config = self.config_path.join("opencode.json");
        if xdg_config.exists() {
            return Some(xdg_config);
        }
        // Fallback: ~/.opencode.json
        if let Some(home) = dirs::home_dir() {
            let home_config = home.join(".opencode.json");
            if home_config.exists() {
                return Some(home_config);
            }
        }
        None
    }

    /// Find AGENTS.md files: global (~/.config/opencode/AGENTS.md) and project-local
    fn find_agents_md_files(&self) -> Vec<(PathBuf, String)> {
        let mut files = Vec::new();

        // Global AGENTS.md
        let global_agents = self.config_path.join("AGENTS.md");
        if global_agents.exists() {
            files.push((global_agents, "global".to_string()));
        }

        files
    }

    /// Return directories to scan for SKILL.md files.
    fn skill_directories(&self) -> Vec<PathBuf> {
        let candidates = [
            self.config_path.join("skills"),
            dirs::home_dir()
                .map(|h| h.join(".opencode").join("skills"))
                .unwrap_or_default(),
        ];

        candidates.into_iter().filter(|d| d.exists()).collect()
    }

    /// Find command files from .opencode/commands/*.md
    fn find_command_files(&self) -> Vec<PathBuf> {
        let mut cmd_files = Vec::new();

        let cmd_dirs = [
            self.config_path.join("commands"),
            dirs::home_dir()
                .map(|h| h.join(".opencode").join("commands"))
                .unwrap_or_default(),
        ];

        for cmd_dir in &cmd_dirs {
            if !cmd_dir.exists() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(cmd_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("md") {
                        cmd_files.push(path);
                    }
                }
            }
        }

        cmd_files
    }

    /// Find all project directories under data_path/project/
    fn project_dirs(&self) -> Vec<PathBuf> {
        let project_root = self.data_path.join("project");
        if !project_root.exists() {
            return vec![];
        }
        let mut dirs = Vec::new();
        if let Ok(entries) = fs::read_dir(&project_root) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                }
            }
        }
        dirs
    }

    /// Check if any project directories have session storage
    fn has_any_sessions(&self) -> bool {
        for project_dir in self.project_dirs() {
            let info_dir = project_dir.join("storage/session/info");
            if info_dir.exists() && info_dir.is_dir() {
                if let Ok(mut entries) = fs::read_dir(&info_dir) {
                    if entries.next().is_some() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Convert a project directory name (e.g. "home-samlowe-personal-git-myproject") to a
/// human-readable project path. Delegates to the shared decoder which checks the
/// filesystem to correctly handle literal hyphens in directory names.
fn project_name_from_dir(dir_name: &str) -> String {
    decode_project_dir_to_path(dir_name)
        .to_string_lossy()
        .to_string()
}

/// Convert milliseconds-since-epoch to RFC3339 string.
fn millis_to_rfc3339(millis: i64) -> Option<String> {
    let secs = millis / 1000;
    let nanos = ((millis % 1000) * 1_000_000) as u32;
    chrono::DateTime::from_timestamp(secs, nanos).map(|dt| dt.to_rfc3339())
}

impl Provider for OpenCodeProvider {
    fn info(&self) -> ProviderInfo {
        let has_sessions = self.has_any_sessions();
        let config_file = self.find_config_file();
        let agents_files = self.find_agents_md_files();
        let has_skill_dirs = !self.skill_directories().is_empty();
        let command_files = self.find_command_files();

        let has_mcp = config_file
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
            .and_then(|v| {
                v.get("mcpServers")
                    .and_then(|m| m.as_object())
                    .map(|o| !o.is_empty())
            })
            .unwrap_or(false);

        // Check project-level .opencode/ dirs for skills/commands
        let has_project_content = self.project_dirs().iter().any(|dir| {
            let name = dir
                .file_name()
                .and_then(|f| f.to_str())
                .map(project_name_from_dir)
                .unwrap_or_default();
            let root = PathBuf::from(&name);
            let oc = root.join(".opencode");
            oc.join("skills").exists() || oc.join("commands").exists()
        });

        ProviderInfo {
            id: "opencode".to_string(),
            name: "OpenCode".to_string(),
            home_path: self.data_path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions,
                has_instructions: !agents_files.is_empty(),
                has_config: config_file.is_some(),
                has_skills: has_skill_dirs || has_mcp || has_project_content,
                has_plans: false,
                has_hooks: false,
                has_commands: !command_files.is_empty() || has_project_content,
                has_rules: false,
                has_memories: false,
                has_session_search: true,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let mut sessions = Vec::new();

        for project_dir in self.project_dirs() {
            let info_dir = project_dir.join("storage/session/info");
            if !info_dir.exists() {
                continue;
            }

            let project_name = project_dir
                .file_name()
                .and_then(|f| f.to_str())
                .map(project_name_from_dir)
                .unwrap_or_else(|| "opencode".to_string());

            let entries = match fs::read_dir(&info_dir) {
                Ok(e) => e,
                Err(_) => continue,
            };

            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }

                let content = match fs::read_to_string(&path) {
                    Ok(c) => c,
                    Err(_) => continue,
                };

                let info: serde_json::Value = match serde_json::from_str(&content) {
                    Ok(v) => v,
                    Err(_) => continue,
                };

                let session_id = info
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if session_id.is_empty() {
                    continue;
                }

                let title = info
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let time_created = info
                    .get("time")
                    .and_then(|t| t.get("updated").or_else(|| t.get("created")))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);

                let timestamp = if time_created > 0 {
                    millis_to_rfc3339(time_created)
                } else {
                    None
                };

                // Count messages by listing the message directory
                let msg_dir = project_dir
                    .join("storage/session/message")
                    .join(&session_id);
                let message_count = if msg_dir.exists() {
                    fs::read_dir(&msg_dir)
                        .map(|entries| {
                            entries
                                .filter_map(|e| e.ok())
                                .filter(|e| {
                                    e.path().extension().and_then(|ext| ext.to_str())
                                        == Some("json")
                                })
                                .count()
                        })
                        .unwrap_or(0)
                } else {
                    0
                };

                // Get first user message preview from parts
                let first_message = get_first_user_message(&project_dir, &session_id);

                let display_title = if title.is_empty() || title.starts_with("New session") {
                    first_message
                } else {
                    Some(title)
                };

                // Estimate size: sum of all part files for this session
                let part_dir = project_dir.join("storage/session/part").join(&session_id);
                let size_bytes = dir_size_recursive(&part_dir);

                // Use the project_dir + session_id as path so we can find the session later
                let session_path = project_dir.join(&session_id).to_string_lossy().to_string();

                sessions.push(SessionEntry {
                    id: session_id,
                    path: session_path,
                    project: project_name.clone(),
                    timestamp,
                    first_message: display_title,
                    message_count,
                    size_bytes,
                });
            }
        }

        // Sort by timestamp descending
        sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        // path is "<project_dir>/<session_id>"
        let path_buf = PathBuf::from(path);
        let session_id = path_buf
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or("Invalid session path")?;
        let project_dir = path_buf.parent().ok_or("Invalid session path")?;

        load_opencode_session(project_dir, session_id)
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        let mut instructions = Vec::new();

        for (path, scope) in self.find_agents_md_files() {
            let content = fs::read_to_string(&path)?;
            if content.trim().is_empty() {
                continue;
            }
            instructions.push(InstructionEntry {
                name: path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("AGENTS.md")
                    .to_string(),
                path: path.to_string_lossy().to_string(),
                project: String::new(),
                content,
                scope,
                description: Some("OpenCode instructions".to_string()),
                frontmatter: HashMap::new(),
            });
        }

        Ok(instructions)
    }

    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>> {
        if let Some(config_path) = self.find_config_file() {
            Ok(fs::read_to_string(&config_path)?)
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

        // OpenCode spreads each session across info/message/part JSON files.
        // Rather than re-walk that layout, reuse the same loader the viewer uses
        // and search the rendered messages in parallel. session ids here match
        // those from `list_sessions`.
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

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        let mut skills = Vec::new();

        // Scan home-level skill directories for SKILL.md files
        for skills_dir in self.skill_directories() {
            skills.extend(scan_skill_md_files(&skills_dir)?);
        }

        // MCP servers from config
        if let Some(config_path) = self.find_config_file() {
            if let Ok(content) = fs::read_to_string(&config_path) {
                if let Ok(config) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(mcp_servers) = config.get("mcpServers").and_then(|v| v.as_object())
                    {
                        skills.extend(parse_mcp_servers_json(
                            mcp_servers,
                            &config_path.to_string_lossy(),
                        ));
                    }
                }
            }
        }

        // Scan project directories for project-level .opencode/skills/
        for project_dir in self.project_dirs() {
            let project_name = project_dir
                .file_name()
                .and_then(|f| f.to_str())
                .map(project_name_from_dir)
                .unwrap_or_default();
            let repo_root = PathBuf::from(&project_name);
            let project_skills_dir = repo_root.join(".opencode").join("skills");
            let mut project_skills = scan_skill_md_files(&project_skills_dir)?;
            for skill in &mut project_skills {
                skill.project = project_name.clone();
            }
            skills.extend(project_skills);
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }

    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        let mut commands = Vec::new();

        // Home-level commands
        for cmd_path in self.find_command_files() {
            let content = fs::read_to_string(&cmd_path).unwrap_or_default();
            let name = cmd_path
                .file_stem()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown")
                .to_string();

            commands.push(CommandEntry {
                name,
                path: cmd_path.to_string_lossy().to_string(),
                project: String::new(),
                description: description_from_first_line(&content),
                content,
            });
        }

        // Scan project directories for project-level .opencode/commands/
        for project_dir in self.project_dirs() {
            let project_name = project_dir
                .file_name()
                .and_then(|f| f.to_str())
                .map(project_name_from_dir)
                .unwrap_or_default();
            let repo_root = PathBuf::from(&project_name);
            let project_commands_dir = repo_root.join(".opencode").join("commands");
            if !project_commands_dir.exists() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&project_commands_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("md") {
                        let content = fs::read_to_string(&path).unwrap_or_default();
                        let name = path
                            .file_stem()
                            .and_then(|f| f.to_str())
                            .unwrap_or("unknown")
                            .to_string();
                        commands.push(CommandEntry {
                            name,
                            path: path.to_string_lossy().to_string(),
                            project: project_name.clone(),
                            description: description_from_first_line(&content),
                            content,
                        });
                    }
                }
            }
        }

        commands.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(commands)
    }
}

// --- OpenCode file-based helpers ---

/// Recursively compute the total size of files in a directory.
fn dir_size_recursive(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size_recursive(&p);
            } else if let Ok(meta) = p.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

/// Get the first user message text for a session by reading parts.
fn get_first_user_message(project_dir: &std::path::Path, session_id: &str) -> Option<String> {
    let msg_dir = project_dir.join("storage/session/message").join(session_id);
    if !msg_dir.exists() {
        return None;
    }

    // Read all message files, find user messages sorted by creation time
    let mut user_msgs: Vec<(i64, String)> = Vec::new(); // (time_created, msg_id)

    if let Ok(entries) = fs::read_dir(&msg_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let msg: serde_json::Value = match serde_json::from_str(&content) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
            if role != "user" {
                continue;
            }
            let msg_id = msg
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let time_created = msg
                .get("time")
                .and_then(|t| t.get("created"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if !msg_id.is_empty() {
                user_msgs.push((time_created, msg_id));
            }
        }
    }

    user_msgs.sort_by_key(|(t, _)| *t);

    // Get text from the first user message's parts
    for (_, msg_id) in user_msgs.iter().take(5) {
        let part_dir = project_dir
            .join("storage/session/part")
            .join(session_id)
            .join(msg_id);
        if !part_dir.exists() {
            continue;
        }

        if let Ok(entries) = fs::read_dir(&part_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let content = match fs::read_to_string(entry.path()) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let part: serde_json::Value = match serde_json::from_str(&content) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let part_type = part.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if part_type == "text" {
                    if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                        if !text.is_empty() {
                            return Some(truncate_string(text, 200));
                        }
                    }
                }
            }
        }
    }

    None
}

/// Load a full session by reading messages and their parts.
fn load_opencode_session(
    project_dir: &std::path::Path,
    session_id: &str,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let msg_dir = project_dir.join("storage/session/message").join(session_id);
    if !msg_dir.exists() {
        return Ok(vec![]);
    }

    // Read all messages and sort by creation time
    let mut msg_entries: Vec<(i64, String, serde_json::Value)> = Vec::new(); // (time, msg_id, msg_data)

    if let Ok(entries) = fs::read_dir(&msg_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let msg: serde_json::Value = match serde_json::from_str(&content) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let msg_id = msg
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let time_created = msg
                .get("time")
                .and_then(|t| t.get("created"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if !msg_id.is_empty() {
                msg_entries.push((time_created, msg_id, msg));
            }
        }
    }

    msg_entries.sort_by_key(|(t, _, _)| *t);

    let mut messages = Vec::new();

    for (time_created, msg_id, msg_data) in &msg_entries {
        let role = msg_data
            .get("role")
            .and_then(|r| r.as_str())
            .unwrap_or("unknown");
        let timestamp = if *time_created > 0 {
            millis_to_rfc3339(*time_created)
        } else {
            None
        };

        // Read parts for this message
        let part_dir = project_dir
            .join("storage/session/part")
            .join(session_id)
            .join(msg_id);

        if !part_dir.exists() {
            continue;
        }

        // Collect and sort parts by their ID (which encodes creation order)
        let mut parts: Vec<(String, serde_json::Value)> = Vec::new();

        if let Ok(entries) = fs::read_dir(&part_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let content = match fs::read_to_string(&path) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let part: serde_json::Value = match serde_json::from_str(&content) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let part_id = part
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                parts.push((part_id, part));
            }
        }

        // Sort parts by ID (lexicographic on the ID gives chronological order
        // since the IDs encode timestamps)
        parts.sort_by(|(a, _), (b, _)| a.cmp(b));

        for (_, part) in &parts {
            let part_type = part.get("type").and_then(|t| t.as_str()).unwrap_or("");

            match part_type {
                "text" => {
                    let text = part
                        .get("text")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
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
                "tool" => {
                    let tool_name = part
                        .get("tool")
                        .and_then(|t| t.as_str())
                        .unwrap_or("tool")
                        .to_string();

                    let state = part.get("state");

                    // Tool input
                    let input = state
                        .and_then(|s| s.get("input"))
                        .map(|v| {
                            if let Some(s) = v.as_str() {
                                truncate_string(s, 500)
                            } else {
                                truncate_string(
                                    &serde_json::to_string_pretty(v).unwrap_or_default(),
                                    500,
                                )
                            }
                        })
                        .unwrap_or_default();

                    messages.push(SessionMessage {
                        role: role.to_string(),
                        content: String::new(),
                        timestamp: timestamp.clone(),
                        message_type: "tool_use".to_string(),
                        tool_use: Some(ToolUseInfo {
                            name: tool_name,
                            input_preview: input,
                        }),
                        tool_result: None,
                    });

                    // Tool output if available
                    let output = state
                        .and_then(|s| s.get("output"))
                        .map(|v| {
                            if let Some(s) = v.as_str() {
                                truncate_string(s, 2000)
                            } else {
                                truncate_string(
                                    &serde_json::to_string_pretty(v).unwrap_or_default(),
                                    2000,
                                )
                            }
                        })
                        .unwrap_or_default();

                    if !output.is_empty() {
                        messages.push(SessionMessage {
                            role: role.to_string(),
                            content: String::new(),
                            timestamp: timestamp.clone(),
                            message_type: "tool_result".to_string(),
                            tool_use: None,
                            tool_result: Some(output),
                        });
                    }
                }
                "reasoning" => {
                    let text = part
                        .get("text")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    if !text.is_empty() {
                        messages.push(SessionMessage {
                            role: role.to_string(),
                            content: format!("*Reasoning:* {}", text),
                            timestamp: timestamp.clone(),
                            message_type: "text".to_string(),
                            tool_use: None,
                            tool_result: None,
                        });
                    }
                }
                // Skip step-start, step-finish and other meta parts
                _ => {}
            }
        }
    }

    Ok(messages)
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- project_name_from_dir ---

    #[test]
    fn project_name_home_prefix() {
        assert_eq!(
            project_name_from_dir("home-user-my-project"),
            "/home/user/my/project"
        );
    }

    #[test]
    fn project_name_no_home_prefix() {
        assert_eq!(project_name_from_dir("some-project"), "/some/project");
    }

    // --- millis_to_rfc3339 ---

    #[test]
    fn millis_to_rfc3339_valid() {
        let result = millis_to_rfc3339(1704067200000); // 2024-01-01T00:00:00Z
        assert!(result.is_some());
        assert!(result.unwrap().starts_with("2024-01-01"));
    }

    #[test]
    fn millis_to_rfc3339_zero() {
        let result = millis_to_rfc3339(0);
        assert!(result.is_some());
        assert!(result.unwrap().contains("1970"));
    }

    // --- dir_size_recursive ---

    #[test]
    fn dir_size_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(dir_size_recursive(dir.path()), 0);
    }

    #[test]
    fn dir_size_with_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "hello").unwrap(); // 5 bytes
        std::fs::write(dir.path().join("b.txt"), "world!").unwrap(); // 6 bytes
        assert_eq!(dir_size_recursive(dir.path()), 11);
    }

    #[test]
    fn dir_size_nonexistent() {
        let path = PathBuf::from("/tmp/nonexistent-opencode-test-dir");
        assert_eq!(dir_size_recursive(&path), 0);
    }

    #[test]
    fn dir_size_nested() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(dir.path().join("a.txt"), "aaa").unwrap(); // 3
        std::fs::write(sub.join("b.txt"), "bbbb").unwrap(); // 4
        assert_eq!(dir_size_recursive(dir.path()), 7);
    }

    // --- info ---

    #[test]
    fn info_empty_dirs() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let info = provider.info();
        assert_eq!(info.id, "opencode");
        assert!(!info.capabilities.has_sessions);
        assert!(!info.capabilities.has_config);
        assert!(!info.capabilities.has_skills);
        assert!(!info.capabilities.has_commands);
    }

    #[test]
    fn info_detects_config() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(config_dir.path().join("opencode.json"), "{}").unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let info = provider.info();
        assert!(info.capabilities.has_config);
    }

    #[test]
    fn info_detects_instructions() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(config_dir.path().join("AGENTS.md"), "# Instructions").unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let info = provider.info();
        assert!(info.capabilities.has_instructions);
    }

    #[test]
    fn info_detects_mcp_servers() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(
            config_dir.path().join("opencode.json"),
            r#"{"mcpServers": {"test": {"command": "echo"}}}"#,
        )
        .unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let info = provider.info();
        assert!(info.capabilities.has_skills);
    }

    // --- list_instructions ---

    #[test]
    fn list_instructions_agents_md() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(config_dir.path().join("AGENTS.md"), "Always use tests.").unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let instructions = provider.list_instructions().unwrap();
        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].name, "AGENTS.md");
        assert!(instructions[0].content.contains("Always use tests"));
    }

    #[test]
    fn list_instructions_empty_file_skipped() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(config_dir.path().join("AGENTS.md"), "   \n  ").unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let instructions = provider.list_instructions().unwrap();
        assert!(instructions.is_empty());
    }

    // --- read_config ---

    #[test]
    fn read_config_exists() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(
            config_dir.path().join("opencode.json"),
            r#"{"model": "gpt-4"}"#,
        )
        .unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let config = provider.read_config().unwrap();
        assert!(config.contains("gpt-4"));
    }

    #[test]
    fn read_config_missing() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let config = provider.read_config().unwrap();
        assert_eq!(config, "{}");
    }

    // --- list_skills ---

    #[test]
    fn list_skills_from_skill_md() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let skills_dir = config_dir.path().join("skills").join("my-skill");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::write(
            skills_dir.join("SKILL.md"),
            "---\nname: my-skill\ndescription: A test\n---\n\n# Content\n",
        )
        .unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "my-skill");
        assert_eq!(skills[0].description.as_deref(), Some("A test"));
    }

    #[test]
    fn list_skills_mcp_from_config() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        std::fs::write(
            config_dir.path().join("opencode.json"),
            r#"{"mcpServers": {"test-server": {"command": "npx", "args": ["-y", "test"]}}}"#,
        )
        .unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "test-server");
        assert!(skills[0].description.as_ref().unwrap().contains("npx"));
    }

    #[test]
    fn list_skills_name_fallback_to_dir() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let skills_dir = config_dir.path().join("skills").join("auto-named");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::write(skills_dir.join("SKILL.md"), "---\n---\nNo name\n").unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "auto-named");
    }

    #[test]
    fn list_skills_empty() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let skills = provider.list_skills().unwrap();
        assert!(skills.is_empty());
    }

    // --- list_commands ---

    #[test]
    fn list_commands_basic() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let commands_dir = config_dir.path().join("commands");
        std::fs::create_dir_all(&commands_dir).unwrap();
        std::fs::write(
            commands_dir.join("deploy.md"),
            "# Deploy App\n\nDeploy steps.",
        )
        .unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let commands = provider.list_commands().unwrap();
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].name, "deploy");
        assert_eq!(commands[0].description.as_deref(), Some("Deploy App"));
    }

    #[test]
    fn list_commands_empty() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let commands = provider.list_commands().unwrap();
        assert!(commands.is_empty());
    }

    // --- list_sessions ---

    #[test]
    fn list_sessions_empty() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let sessions = provider.list_sessions().unwrap();
        assert!(sessions.is_empty());
    }

    #[test]
    fn list_sessions_with_session() {
        let data_dir = tempfile::tempdir().unwrap();
        let config_dir = tempfile::tempdir().unwrap();

        // Create project structure: data/project/home-user-proj/storage/session/info/sess1.json
        let project_dir = data_dir
            .path()
            .join("project")
            .join("home-user-test-project");
        let info_dir = project_dir.join("storage/session/info");
        let msg_dir = project_dir.join("storage/session/message/sess1");
        std::fs::create_dir_all(&info_dir).unwrap();
        std::fs::create_dir_all(&msg_dir).unwrap();

        std::fs::write(
            info_dir.join("sess1.json"),
            r#"{"id": "sess1", "title": "Test Session", "time": {"created": 1704067200000, "updated": 1704067260000}}"#,
        )
        .unwrap();

        let provider = OpenCodeProvider::new(
            data_dir.path().to_path_buf(),
            config_dir.path().to_path_buf(),
        );
        let sessions = provider.list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "sess1");
        assert_eq!(sessions[0].first_message.as_deref(), Some("Test Session"));
        assert!(sessions[0].timestamp.is_some());
    }

    // --- load_session / load_opencode_session ---

    #[test]
    fn load_session_text_messages() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "test-sess";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        // Create user message
        let user_msg_dir = msg_dir.clone();
        std::fs::create_dir_all(&user_msg_dir).unwrap();
        std::fs::write(
            user_msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "user", "time": {"created": 1000}}"#,
        )
        .unwrap();

        // Create part for user message
        let user_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&user_part_dir).unwrap();
        std::fs::write(
            user_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "Hello OpenCode"}"#,
        )
        .unwrap();

        // Create assistant message
        std::fs::write(
            user_msg_dir.join("msg2.json"),
            r#"{"id": "msg2", "role": "assistant", "time": {"created": 2000}}"#,
        )
        .unwrap();
        let asst_part_dir = part_dir.join("msg2");
        std::fs::create_dir_all(&asst_part_dir).unwrap();
        std::fs::write(
            asst_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "Hi there!"}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello OpenCode");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "Hi there!");
    }

    #[test]
    fn load_session_tool_parts() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "test-sess";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "assistant", "time": {"created": 1000}}"#,
        )
        .unwrap();

        let msg_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&msg_part_dir).unwrap();
        std::fs::write(
            msg_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "tool", "tool": "read_file", "state": {"input": "test.rs", "output": "file contents"}}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        assert_eq!(messages.len(), 2); // tool_use + tool_result
        assert_eq!(messages[0].message_type, "tool_use");
        assert_eq!(messages[0].tool_use.as_ref().unwrap().name, "read_file");
        assert_eq!(messages[1].message_type, "tool_result");
        assert!(messages[1]
            .tool_result
            .as_ref()
            .unwrap()
            .contains("file contents"));
    }

    #[test]
    fn load_session_reasoning_part() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "test-sess";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "assistant", "time": {"created": 1000}}"#,
        )
        .unwrap();

        let msg_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&msg_part_dir).unwrap();
        std::fs::write(
            msg_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "reasoning", "text": "Let me think about this"}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        assert_eq!(messages.len(), 1);
        assert!(messages[0].content.contains("Reasoning:"));
        assert!(messages[0].content.contains("Let me think about this"));
    }

    #[test]
    fn load_session_empty() {
        let dir = tempfile::tempdir().unwrap();
        let messages = load_opencode_session(dir.path(), "nonexistent").unwrap();
        assert!(messages.is_empty());
    }

    // --- session search ---

    #[test]
    fn search_finds_matches_in_text_messages() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "sess1";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "user", "time": {"created": 1000}}"#,
        )
        .unwrap();
        let user_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&user_part_dir).unwrap();
        std::fs::write(
            user_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "How do I parse JSON?"}"#,
        )
        .unwrap();

        std::fs::write(
            msg_dir.join("msg2.json"),
            r#"{"id": "msg2", "role": "assistant", "time": {"created": 2000}}"#,
        )
        .unwrap();
        let asst_part_dir = part_dir.join("msg2");
        std::fs::create_dir_all(&asst_part_dir).unwrap();
        std::fs::write(
            asst_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "Use a JSON parser."}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        let result = search_session_messages(&messages, session_id, "json").unwrap();
        assert_eq!(result.session_id, "sess1");
        // "JSON" in the question and "JSON" in the answer, case-insensitive.
        assert_eq!(result.match_count, 2);
        assert!(result.snippet.unwrap().to_lowercase().contains("json"));
    }

    #[test]
    fn search_matches_tool_name_input_and_output() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "sess1";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "assistant", "time": {"created": 1000}}"#,
        )
        .unwrap();
        let msg_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&msg_part_dir).unwrap();
        std::fs::write(
            msg_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "tool", "tool": "read_file", "state": {"input": "config.toml", "output": "key = value"}}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        // Tool name ...
        assert!(search_session_messages(&messages, session_id, "read_file").is_some());
        // ... input preview ...
        assert!(search_session_messages(&messages, session_id, "config.toml").is_some());
        // ... and tool output.
        assert!(search_session_messages(&messages, session_id, "key = value").is_some());
    }

    #[test]
    fn search_returns_none_when_no_match() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "sess1";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "user", "time": {"created": 1000}}"#,
        )
        .unwrap();
        let user_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&user_part_dir).unwrap();
        std::fs::write(
            user_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "Hello there"}"#,
        )
        .unwrap();

        let messages = load_opencode_session(dir.path(), session_id).unwrap();
        assert!(search_session_messages(&messages, session_id, "nonexistent").is_none());
    }

    // --- get_first_user_message ---

    #[test]
    fn first_user_message_found() {
        let dir = tempfile::tempdir().unwrap();
        let session_id = "sess1";
        let msg_dir = dir.path().join("storage/session/message").join(session_id);
        let part_dir = dir.path().join("storage/session/part").join(session_id);

        std::fs::create_dir_all(&msg_dir).unwrap();
        std::fs::write(
            msg_dir.join("msg1.json"),
            r#"{"id": "msg1", "role": "user", "time": {"created": 1000}}"#,
        )
        .unwrap();

        let user_part_dir = part_dir.join("msg1");
        std::fs::create_dir_all(&user_part_dir).unwrap();
        std::fs::write(
            user_part_dir.join("part1.json"),
            r#"{"id": "part1", "type": "text", "text": "My first question"}"#,
        )
        .unwrap();

        let result = get_first_user_message(dir.path(), session_id);
        assert_eq!(result.unwrap(), "My first question");
    }

    #[test]
    fn first_user_message_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let result = get_first_user_message(dir.path(), "nonexistent");
        assert!(result.is_none());
    }
}
