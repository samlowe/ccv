use super::*;
use rusqlite::Connection;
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

    fn db_path(&self) -> PathBuf {
        self.data_path.join("opencode.db")
    }

    fn open_db(&self) -> Result<Connection, Box<dyn std::error::Error>> {
        let db_path = self.db_path();
        let conn = Connection::open_with_flags(
            &db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Ok(conn)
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
}

impl Provider for OpenCodeProvider {
    fn info(&self) -> ProviderInfo {
        let db_exists = self.db_path().exists();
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
                has_sessions: db_exists,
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

        if !self.db_path().exists() {
            return Ok(sessions);
        }

        let conn = self.open_db()?;

        // Query sessions from the session table
        // The schema may vary between versions, so be flexible
        let mut stmt = conn.prepare(
            "SELECT id, title, time_updated, parent_id \
             FROM session \
             WHERE parent_id IS NULL \
             ORDER BY time_updated DESC \
             LIMIT 500",
        )?;

        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let title: String = row.get::<_, String>(1).unwrap_or_default();
            let time_updated: f64 = row.get::<_, f64>(2).unwrap_or(0.0);
            Ok((id, title, time_updated))
        })?;

        for row in rows {
            let (id, title, time_updated) = match row {
                Ok(r) => r,
                Err(_) => continue,
            };

            // Convert timestamp (seconds since epoch) to RFC3339
            let timestamp = if time_updated > 0.0 {
                let secs = time_updated as i64;
                let nanos = ((time_updated - secs as f64) * 1_000_000_000.0) as u32;
                chrono::DateTime::from_timestamp(secs, nanos)
                    .map(|dt| dt.to_rfc3339())
            } else {
                None
            };

            // Count messages for this session
            let message_count: usize = conn
                .query_row(
                    "SELECT COUNT(*) FROM message WHERE session_id = ?1",
                    [&id],
                    |row| row.get::<_, usize>(0),
                )
                .unwrap_or(0);

            // Get first user message
            let first_message = get_first_user_message(&conn, &id);

            let display_title = if title.is_empty() || title.starts_with("New session") {
                first_message.clone()
            } else {
                Some(title)
            };

            sessions.push(SessionEntry {
                id: id.clone(),
                path: id, // Use session ID as path for SQLite-based sessions
                project: "opencode".to_string(),
                timestamp,
                first_message: display_title,
                message_count,
                size_bytes: 0,
            });
        }

        Ok(sessions)
    }

    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
        if !self.db_path().exists() {
            return Ok(vec![]);
        }

        let conn = self.open_db()?;
        load_opencode_session(&conn, path)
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
            let name = skill_path
                .parent()
                .and_then(|p| p.file_name())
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

            let mut frontmatter = HashMap::new();
            frontmatter.insert("type".to_string(), "skill".to_string());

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

// --- OpenCode-specific helpers ---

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

fn truncate_message(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", safe_truncate(s, max))
    } else {
        s.to_string()
    }
}

fn get_first_user_message(conn: &Connection, session_id: &str) -> Option<String> {
    let mut stmt = conn
        .prepare(
            "SELECT data FROM message WHERE session_id = ?1 \
             ORDER BY time_created ASC LIMIT 20",
        )
        .ok()?;

    let rows = stmt
        .query_map([session_id], |row| row.get::<_, String>(0))
        .ok()?;

    for row in rows {
        let data_str = match row {
            Ok(s) => s,
            Err(_) => continue,
        };

        let data: serde_json::Value = match serde_json::from_str(&data_str) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let role = data.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if role != "user" {
            continue;
        }

        // Try to extract text from parts
        if let Some(text) = extract_message_text(&data) {
            if !text.is_empty() {
                return Some(truncate_message(&text, 200));
            }
        }
    }

    None
}

fn extract_message_text(data: &serde_json::Value) -> Option<String> {
    // Try parts array first (OpenCode MessageV2 format)
    if let Some(parts) = data.get("parts").and_then(|p| p.as_array()) {
        let texts: Vec<String> = parts
            .iter()
            .filter_map(|part| {
                let part_type = part.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if part_type == "text" {
                    part.get("text").and_then(|t| t.as_str()).map(String::from)
                } else {
                    None
                }
            })
            .collect();
        if !texts.is_empty() {
            return Some(texts.join("\n"));
        }
    }

    // Try content array (standard AI message format)
    if let Some(content) = data.get("content") {
        if let Some(arr) = content.as_array() {
            let texts: Vec<String> = arr
                .iter()
                .filter_map(|item| {
                    let item_type = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    if item_type == "text" {
                        item.get("text").and_then(|t| t.as_str()).map(String::from)
                    } else {
                        None
                    }
                })
                .collect();
            if !texts.is_empty() {
                return Some(texts.join("\n"));
            }
        } else if let Some(s) = content.as_str() {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }

    // Try direct text field
    if let Some(text) = data.get("text").and_then(|t| t.as_str()) {
        if !text.is_empty() {
            return Some(text.to_string());
        }
    }

    None
}

fn load_opencode_session(
    conn: &Connection,
    session_id: &str,
) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let mut messages = Vec::new();

    let mut stmt = conn.prepare(
        "SELECT data, time_created FROM message \
         WHERE session_id = ?1 \
         ORDER BY time_created ASC",
    )?;

    let rows = stmt.query_map([session_id], |row| {
        let data: String = row.get(0)?;
        let time_created: f64 = row.get::<_, f64>(1).unwrap_or(0.0);
        Ok((data, time_created))
    })?;

    for row in rows {
        let (data_str, time_created) = match row {
            Ok(r) => r,
            Err(_) => continue,
        };

        let data: serde_json::Value = match serde_json::from_str(&data_str) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let timestamp = if time_created > 0.0 {
            let secs = time_created as i64;
            let nanos = ((time_created - secs as f64) * 1_000_000_000.0) as u32;
            chrono::DateTime::from_timestamp(secs, nanos).map(|dt| dt.to_rfc3339())
        } else {
            None
        };

        let role = data
            .get("role")
            .and_then(|r| r.as_str())
            .unwrap_or("unknown");

        // Process parts if available (OpenCode MessageV2 format)
        if let Some(parts) = data.get("parts").and_then(|p| p.as_array()) {
            for part in parts {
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
                    _ => {}
                }
            }
        } else {
            // Fallback: try standard content format
            if let Some(text) = extract_message_text(&data) {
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
        }
    }

    Ok(messages)
}
