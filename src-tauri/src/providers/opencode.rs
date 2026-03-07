use super::*;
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

    /// Find skills from .opencode/skills/*/SKILL.md
    fn find_skill_files(&self) -> Vec<PathBuf> {
        let mut skill_files = Vec::new();

        // Check ~/.opencode/skills/ and ~/.config/opencode/skills/
        let skill_dirs = [
            self.config_path.join("skills"),
            dirs::home_dir()
                .map(|h| h.join(".opencode").join("skills"))
                .unwrap_or_default(),
        ];

        for skills_dir in &skill_dirs {
            if !skills_dir.exists() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(skills_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let skill_md = entry.path().join("SKILL.md");
                    if skill_md.exists() {
                        skill_files.push(skill_md);
                    }
                }
            }
        }

        skill_files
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
/// human-readable project path by replacing leading path separators with "/".
fn project_name_from_dir(dir_name: &str) -> String {
    // OpenCode uses the absolute path with "/" replaced by "-" as directory name.
    // Reconstruct a readable path: "home-user-project" -> "/home/user/project"
    // We detect the pattern by checking if it starts with "home-" or similar.
    if dir_name.starts_with("home-") {
        format!("/{}", dir_name.replace('-', "/"))
    } else {
        dir_name.replace('-', "/")
    }
}

/// Convert milliseconds-since-epoch to RFC3339 string.
fn millis_to_rfc3339(millis: i64) -> Option<String> {
    let secs = millis / 1000;
    let nanos = ((millis % 1000) * 1_000_000) as u32;
    chrono::DateTime::from_timestamp(secs, nanos).map(|dt| dt.to_rfc3339())
}

fn truncate_message(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", safe_truncate(s, max))
    } else {
        s.to_string()
    }
}

impl Provider for OpenCodeProvider {
    fn info(&self) -> ProviderInfo {
        let has_sessions = self.has_any_sessions();
        let config_file = self.find_config_file();
        let agents_files = self.find_agents_md_files();
        let skill_files = self.find_skill_files();
        let command_files = self.find_command_files();

        // Check for MCP servers in config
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

        ProviderInfo {
            id: "opencode".to_string(),
            name: "OpenCode".to_string(),
            home_path: self.data_path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions,
                has_instructions: !agents_files.is_empty(),
                has_config: config_file.is_some(),
                has_skills: !skill_files.is_empty() || has_mcp,
                has_plans: false,
                has_hooks: false,
                has_commands: !command_files.is_empty(),
                has_rules: false,
                has_session_search: false,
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
                                    e.path()
                                        .extension()
                                        .and_then(|ext| ext.to_str())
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
                let session_path = project_dir
                    .join(&session_id)
                    .to_string_lossy()
                    .to_string();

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
        let project_dir = path_buf
            .parent()
            .ok_or("Invalid session path")?;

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

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        let mut skills = Vec::new();

        // Skill files: .opencode/skills/*/SKILL.md
        for skill_path in self.find_skill_files() {
            let content = fs::read_to_string(&skill_path).unwrap_or_default();
            let (frontmatter, _body) = parse_frontmatter(&content);

            let name = frontmatter.get("name").cloned().unwrap_or_else(|| {
                skill_path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string()
            });

            let description = frontmatter.get("description").cloned();

            skills.push(SkillEntry {
                name,
                path: skill_path.to_string_lossy().to_string(),
                description,
                content,
                frontmatter,
            });
        }

        // MCP servers from config
        if let Some(config_path) = self.find_config_file() {
            if let Ok(content) = fs::read_to_string(&config_path) {
                if let Ok(config) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(mcp_servers) =
                        config.get("mcpServers").and_then(|v| v.as_object())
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
                                path: config_path.to_string_lossy().to_string(),
                                description,
                                content: skill_content,
                                frontmatter,
                            });
                        }
                    }
                }
            }
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }

    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        let mut commands = Vec::new();

        for cmd_path in self.find_command_files() {
            let content = fs::read_to_string(&cmd_path).unwrap_or_default();
            let name = cmd_path
                .file_stem()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown")
                .to_string();

            let description = content.lines().find(|l| !l.trim().is_empty()).map(|l| {
                let l = l.trim();
                if l.starts_with('#') {
                    l.trim_start_matches('#').trim().to_string()
                } else {
                    l.to_string()
                }
            });

            commands.push(CommandEntry {
                name,
                path: cmd_path.to_string_lossy().to_string(),
                content,
                description,
            });
        }

        commands.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(commands)
    }
}

// --- OpenCode file-based helpers ---

/// Recursively compute the total size of files in a directory.
fn dir_size_recursive(path: &PathBuf) -> u64 {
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
    let msg_dir = project_dir
        .join("storage/session/message")
        .join(session_id);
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
                            return Some(truncate_message(text, 200));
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
    let msg_dir = project_dir
        .join("storage/session/message")
        .join(session_id);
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
                                truncate_message(s, 500)
                            } else {
                                truncate_message(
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
                                truncate_message(s, 2000)
                            } else {
                                truncate_message(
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
