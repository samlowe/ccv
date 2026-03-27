use super::*;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct ClaudeProvider {
    path: PathBuf,
}

impl ClaudeProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Provider for ClaudeProvider {
    fn info(&self) -> ProviderInfo {
        let projects_dir = self.path.join("projects");
        let skills_dir = self.path.join("skills");
        let plans_dir = self.path.join("plans");
        let commands_dir = self.path.join("commands");
        let settings_file = self.path.join("settings.json");

        let has_hooks = if settings_file.exists() {
            let content = fs::read_to_string(&settings_file).unwrap_or_default();
            content.contains("\"hooks\"")
        } else {
            false
        };

        let has_memories = projects_dir.exists() && has_memory_dirs(&projects_dir);

        // Check project-level .claude/ dirs for skills/commands separately
        let has_project_skills =
            projects_dir.exists() && has_project_claude_dirs(&projects_dir, &["skills"]);
        let has_project_commands =
            projects_dir.exists() && has_project_claude_dirs(&projects_dir, &["commands"]);
        let has_skills = skills_dir.exists() || has_project_skills;
        let has_commands = commands_dir.exists() || has_project_commands;

        ProviderInfo {
            id: "claude".to_string(),
            name: "Claude Code".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: projects_dir.exists(),
                has_instructions: true,
                has_config: settings_file.exists(),
                has_skills,
                has_plans: plans_dir.exists(),
                has_hooks,
                has_commands,
                has_rules: false,
                has_memories,
                has_session_search: true,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let projects_dir = self.path.join("projects");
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

            let encoded = project_entry.file_name().to_string_lossy().to_string();
            let project_name = decode_project_dir_to_path(&encoded)
                .to_string_lossy()
                .to_string();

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

                let summary = parse_claude_session_summary(&file_path).unwrap_or_default();

                sessions.push(SessionEntry {
                    id: session_id,
                    path: file_path.to_string_lossy().to_string(),
                    project: project_name.clone(),
                    timestamp: summary.timestamp,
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
        load_claude_session(Path::new(path))
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        let mut instructions = Vec::new();

        // Global instruction files in ~/.claude/
        for filename in &["CLAUDE.md", "AGENT.md", "AGENTS.md"] {
            let md_path = self.path.join(filename);
            if md_path.exists() {
                let content = fs::read_to_string(&md_path)?;
                let (frontmatter, _body) = parse_frontmatter(&content);
                instructions.push(InstructionEntry {
                    name: filename.to_string(),
                    path: md_path.to_string_lossy().to_string(),
                    project: String::new(),
                    content,
                    scope: "global".to_string(),
                    description: Some(format!("Global {}", filename)),
                    frontmatter,
                });
            }
        }

        // Project-level instruction files in each repo's root and .claude/
        let projects_dir = self.path.join("projects");
        if projects_dir.exists() {
            for project_entry in fs::read_dir(&projects_dir)?.filter_map(|e| e.ok()) {
                if !project_entry.path().is_dir() {
                    continue;
                }
                let encoded = project_entry.file_name().to_string_lossy().to_string();
                let repo_root = decode_project_dir_to_path(&encoded);
                let project_label = repo_root.to_string_lossy().to_string();

                // Check for CLAUDE.md, AGENT.md, and AGENTS.md in repo root and .claude/
                let search_dirs: Vec<PathBuf> = vec![repo_root.clone(), repo_root.join(".claude")];
                for dir in &search_dirs {
                    for filename in &["CLAUDE.md", "AGENT.md", "AGENTS.md"] {
                        let md_path = dir.join(filename);
                        if md_path.exists() {
                            let content = fs::read_to_string(&md_path)?;
                            let (frontmatter, _body) = parse_frontmatter(&content);
                            instructions.push(InstructionEntry {
                                name: filename.to_string(),
                                path: md_path.to_string_lossy().to_string(),
                                project: project_label.clone(),
                                content,
                                scope: "project".to_string(),
                                description: None,
                                frontmatter,
                            });
                        }
                    }
                }
            }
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

    fn list_configs(&self) -> Result<Vec<ConfigEntry>, Box<dyn std::error::Error>> {
        let mut configs = Vec::new();

        // Home-level settings.json
        let settings_path = self.path.join("settings.json");
        if settings_path.exists() {
            configs.push(ConfigEntry {
                name: "settings.json".to_string(),
                path: settings_path.to_string_lossy().to_string(),
                project: String::new(),
                content: fs::read_to_string(&settings_path)?,
                language: "json".to_string(),
            });
        }

        // Project-level .claude/settings.json in each repo
        let projects_dir = self.path.join("projects");
        if projects_dir.exists() {
            for project_entry in fs::read_dir(&projects_dir)?.filter_map(|e| e.ok()) {
                if !project_entry.path().is_dir() {
                    continue;
                }
                let encoded = project_entry.file_name().to_string_lossy().to_string();
                let repo_root = decode_project_dir_to_path(&encoded);
                let project_label = repo_root.to_string_lossy().to_string();

                let project_settings = repo_root.join(".claude").join("settings.json");
                if project_settings.exists() {
                    configs.push(ConfigEntry {
                        name: "settings.json".to_string(),
                        path: project_settings.to_string_lossy().to_string(),
                        project: project_label,
                        content: fs::read_to_string(&project_settings)?,
                        language: "json".to_string(),
                    });
                }
            }
        }

        Ok(configs)
    }

    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        // Home-level skills
        let skills_dir = self.path.join("skills");
        let mut skills = scan_claude_skills_dir(&skills_dir, "")?;

        // Project-level skills
        let projects_dir = self.path.join("projects");
        if projects_dir.exists() {
            for project_entry in fs::read_dir(&projects_dir)?.filter_map(|e| e.ok()) {
                if !project_entry.path().is_dir() {
                    continue;
                }
                let encoded = project_entry.file_name().to_string_lossy().to_string();
                let repo_root = decode_project_dir_to_path(&encoded);
                let project_label = repo_root.to_string_lossy().to_string();
                let project_skills_dir = repo_root.join(".claude").join("skills");
                skills.extend(scan_claude_skills_dir(&project_skills_dir, &project_label)?);
            }
        }

        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }

    fn list_plans(&self) -> Result<Vec<PlanEntry>, Box<dyn std::error::Error>> {
        let mut plans = Vec::new();

        // Home-level plans in ~/.claude/plans/
        let plans_dir = self.path.join("plans");
        scan_plans_dir(&plans_dir, "", &mut plans);

        // Project-level plans in ~/.claude/projects/<encoded>/plans/
        let projects_dir = self.path.join("projects");
        if projects_dir.exists() {
            for project_entry in fs::read_dir(&projects_dir)?.filter_map(|e| e.ok()) {
                let project_path = project_entry.path();
                if !project_path.is_dir() {
                    continue;
                }
                let encoded = project_entry.file_name().to_string_lossy().to_string();
                let repo_root = decode_project_dir_to_path(&encoded);
                let project_label = repo_root.to_string_lossy().to_string();
                // Plans stored inside Claude's own project dir
                let project_plans_dir = project_path.join("plans");
                scan_plans_dir(&project_plans_dir, &project_label, &mut plans);
            }
        }

        plans.sort_by(|a, b| b.modified.cmp(&a.modified));
        Ok(plans)
    }

    fn list_hooks(&self) -> Result<Vec<HookConfig>, Box<dyn std::error::Error>> {
        let mut hooks = Vec::new();

        let settings_path = self.path.join("settings.json");
        if settings_path.exists() {
            let content = fs::read_to_string(&settings_path)?;
            let settings: serde_json::Value = serde_json::from_str(&content)?;
            extract_hooks_from_settings(&settings, &settings_path, &mut hooks);
        }

        let hooks_dir = self.path.join("hooks");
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

        for entry in fs::read_dir(&self.path)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("sh") {
                let name = path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                if !hooks.iter().any(|h| h.command == *path.to_string_lossy()) {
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

    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        let commands_dir = self.path.join("commands");
        let mut commands = Vec::new();

        // Scan home-level commands
        if commands_dir.exists() {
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

                    commands.push(CommandEntry {
                        name,
                        path: path.to_string_lossy().to_string(),
                        project: String::new(),
                        description: description_from_first_line(&content),
                        content,
                    });
                }
            }
        }

        // Scan project directories for project-level commands
        let projects_dir = self.path.join("projects");
        if projects_dir.exists() {
            for project_entry in fs::read_dir(&projects_dir)?.filter_map(|e| e.ok()) {
                let project_path = project_entry.path();
                if !project_path.is_dir() {
                    continue;
                }
                let encoded = project_entry.file_name().to_string_lossy().to_string();
                let repo_root = decode_project_dir_to_path(&encoded);
                let project_name = repo_root.to_string_lossy().to_string();
                let project_commands_dir = repo_root.join(".claude").join("commands");

                if !project_commands_dir.exists() {
                    continue;
                }

                for entry in WalkDir::new(&project_commands_dir)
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

    fn list_memories(&self) -> Result<Vec<MemoryEntry>, Box<dyn std::error::Error>> {
        let projects_dir = self.path.join("projects");
        let mut memories = Vec::new();

        if !projects_dir.exists() {
            return Ok(memories);
        }

        for project_entry in fs::read_dir(&projects_dir)? {
            let project_entry = project_entry?;
            let project_path = project_entry.path();

            if !project_path.is_dir() {
                continue;
            }

            let encoded = project_entry.file_name().to_string_lossy().to_string();
            let project_name = decode_project_dir_to_path(&encoded)
                .to_string_lossy()
                .to_string();

            let memory_dir = project_path.join("memory");
            if !memory_dir.exists() || !memory_dir.is_dir() {
                continue;
            }

            for file_entry in fs::read_dir(&memory_dir)? {
                let file_entry = file_entry?;
                let file_path = file_entry.path();

                if !file_path.is_file() {
                    continue;
                }
                if file_path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }

                let content = fs::read_to_string(&file_path).unwrap_or_default();
                let (frontmatter, body) = parse_frontmatter(&content);

                let name = file_path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                let modified = fs::metadata(&file_path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .map(|t| {
                        let datetime: chrono::DateTime<chrono::Utc> = t.into();
                        datetime.to_rfc3339()
                    });

                let description = description_from_first_line(&body);

                memories.push(MemoryEntry {
                    name,
                    path: file_path.to_string_lossy().to_string(),
                    project: project_name.clone(),
                    content,
                    modified,
                    description,
                    frontmatter,
                });
            }
        }

        memories.sort_by(|a, b| b.modified.cmp(&a.modified));
        Ok(memories)
    }

    fn search_sessions(
        &self,
        query: &str,
    ) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
        let projects_dir = self.path.join("projects");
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

        results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
        Ok(results)
    }
}

// --- Helper functions ---

fn extract_hooks_from_settings(
    settings: &serde_json::Value,
    settings_path: &Path,
    hooks: &mut Vec<HookConfig>,
) {
    let hooks_obj = match settings.get("hooks").and_then(|h| h.as_object()) {
        Some(obj) => obj,
        None => return,
    };

    for (event, matchers) in hooks_obj {
        for matcher_entry in matchers.as_array().into_iter().flatten() {
            let matcher = matcher_entry
                .get("matcher")
                .and_then(|m| m.as_str())
                .unwrap_or("")
                .to_string();

            for hook in matcher_entry
                .get("hooks")
                .and_then(|h| h.as_array())
                .into_iter()
                .flatten()
            {
                hooks.push(HookConfig {
                    event: event.clone(),
                    matcher: matcher.clone(),
                    hook_type: hook
                        .get("type")
                        .and_then(|t| t.as_str())
                        .unwrap_or("command")
                        .to_string(),
                    command: hook
                        .get("command")
                        .and_then(|c| c.as_str())
                        .unwrap_or("")
                        .to_string(),
                    source: settings_path.to_string_lossy().to_string(),
                });
            }
        }
    }
}

/// Scan a Claude skills directory: SKILL.md files (via walkdir) + loose .md files at the top level.
/// Sets the `project` field on all returned entries.
/// Scan a directory for plan files, appending to `plans`.
fn scan_plans_dir(dir: &Path, project: &str, plans: &mut Vec<PlanEntry>) {
    if !dir.exists() {
        return;
    }
    for entry in WalkDir::new(dir)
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
                project: project.to_string(),
                content,
                modified,
            });
        }
    }
}

fn scan_claude_skills_dir(
    skills_dir: &Path,
    project: &str,
) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let mut skills = scan_skill_md_files(skills_dir)?;
    for skill in &mut skills {
        skill.project = project.to_string();
    }

    // Claude also supports loose .md files at the top level of skills/
    if skills_dir.exists() {
        for entry in fs::read_dir(skills_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file()
                && path.extension().and_then(|e| e.to_str()) == Some("md")
                && path.file_name().and_then(|f| f.to_str()) != Some("SKILL.md")
            {
                let content = fs::read_to_string(&path)?;
                let (frontmatter, _body) = parse_frontmatter(&content);
                let name = frontmatter.get("name").cloned().unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|f| f.to_str())
                        .unwrap_or("unknown")
                        .to_string()
                });
                let description = frontmatter.get("description").cloned();
                skills.push(SkillEntry {
                    name,
                    path: path.to_string_lossy().to_string(),
                    project: project.to_string(),
                    description,
                    content,
                    frontmatter,
                });
            }
        }
    }

    Ok(skills)
}

/// Check if any project's repo root has a `.claude/` dir with any of the given subdirectories.
fn has_project_claude_dirs(projects_dir: &Path, subdirs: &[&str]) -> bool {
    let Ok(entries) = fs::read_dir(projects_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let encoded = entry.file_name().to_string_lossy().to_string();
        let repo_root = decode_project_dir_to_path(&encoded);
        let claude_dir = repo_root.join(".claude");
        for subdir in subdirs {
            if claude_dir.join(subdir).exists() {
                return true;
            }
        }
    }
    false
}

fn has_memory_dirs(projects_dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(projects_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if entry.path().is_dir() && entry.path().join("memory").is_dir() {
            return true;
        }
    }
    false
}

/// Extract plain text from a Claude message content field (string or array of content blocks).
fn extract_content_text(content: &serde_json::Value) -> String {
    if let Some(s) = content.as_str() {
        return s.to_string();
    }
    if let Some(arr) = content.as_array() {
        return arr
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
    }
    String::new()
}

fn parse_claude_session_summary(path: &Path) -> Result<SessionSummary, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut summary = SessionSummary::default();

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
            summary.message_count += 1;
        }

        if summary.timestamp.is_none() {
            if let Some(ts) = value.get("timestamp").and_then(|t| t.as_str()) {
                summary.timestamp = Some(ts.to_string());
            }
        }

        if summary.first_message.is_none() && msg_type == "user" {
            if let Some(content) = value.get("message").and_then(|m| m.get("content")) {
                let text = extract_content_text(content);
                if !text.is_empty() {
                    summary.first_message = Some(truncate_string(&text, 200));
                }
            }
        }

        if summary.message_count > 50 && summary.first_message.is_some() {
            break;
        }
    }

    Ok(summary)
}

fn load_claude_session(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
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
        if msg_type != "user" && msg_type != "assistant" {
            continue;
        }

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

        let content = match value.get("message").and_then(|m| m.get("content")) {
            Some(c) => c,
            None => continue,
        };

        if let Some(text) = content.as_str() {
            if !text.trim().is_empty() {
                messages.push(SessionMessage {
                    role,
                    content: text.to_string(),
                    timestamp,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
            continue;
        }

        if let Some(arr) = content.as_array() {
            extract_content_array_messages(arr, &role, &timestamp, &mut messages);
        }
    }

    Ok(messages)
}

/// Process a Claude content array into session messages (text, tool_use, tool_result).
fn extract_content_array_messages(
    arr: &[serde_json::Value],
    role: &str,
    timestamp: &Option<String>,
    messages: &mut Vec<SessionMessage>,
) {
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
                let input_preview = item
                    .get("input")
                    .map(|input| {
                        truncate_string(
                            &serde_json::to_string_pretty(input).unwrap_or_default(),
                            500,
                        )
                    })
                    .unwrap_or_default();
                tool_uses.push(ToolUseInfo {
                    name,
                    input_preview,
                });
            }
            "tool_result" => {
                let result_content = extract_tool_result_text(item);
                if !result_content.is_empty() {
                    messages.push(SessionMessage {
                        role: role.to_string(),
                        content: String::new(),
                        timestamp: timestamp.clone(),
                        message_type: "tool_result".to_string(),
                        tool_use: None,
                        tool_result: Some(truncate_string(&result_content, 1000)),
                    });
                }
            }
            _ => {}
        }
    }

    if !text_parts.is_empty() {
        messages.push(SessionMessage {
            role: role.to_string(),
            content: text_parts.join("\n"),
            timestamp: timestamp.clone(),
            message_type: "text".to_string(),
            tool_use: None,
            tool_result: None,
        });
    }

    for tu in tool_uses {
        messages.push(SessionMessage {
            role: role.to_string(),
            content: String::new(),
            timestamp: timestamp.clone(),
            message_type: "tool_use".to_string(),
            tool_use: Some(tu),
            tool_result: None,
        });
    }
}

/// Extract text from a tool_result content block (string or array of text items).
fn extract_tool_result_text(item: &serde_json::Value) -> String {
    if let Some(c) = item.get("content").and_then(|c| c.as_str()) {
        return c.to_string();
    }
    if let Some(arr) = item.get("content").and_then(|c| c.as_array()) {
        return arr
            .iter()
            .filter_map(|i| i.get("text").and_then(|t| t.as_str()).map(String::from))
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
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
                    let result_text = extract_tool_result_text(item);
                    if !result_text.is_empty() {
                        texts.push(result_text);
                    }
                }
                _ => {}
            }
        }
    }

    texts
}

fn build_snippet(text: &str, query_lower: &str) -> String {
    let text_lower = text.to_lowercase();
    if let Some(pos) = text_lower.find(query_lower) {
        let context_chars = 60;
        let start = if pos > context_chars {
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
        snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
        snippet
    } else {
        safe_truncate(text, 120).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_jsonl_file(lines: &[&str]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::with_suffix(".jsonl").unwrap();
        for line in lines {
            writeln!(f, "{}", line).unwrap();
        }
        f.flush().unwrap();
        f
    }

    // --- Session summary ---

    #[test]
    fn summary_basic() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "timestamp": "2026-01-01T00:00:00Z", "message": {"role": "user", "content": "Hello Claude"}}"#,
            r#"{"type": "assistant", "timestamp": "2026-01-01T00:00:01Z", "message": {"role": "assistant", "content": "Hi!"}}"#,
        ]);
        let summary = parse_claude_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "Hello Claude");
        assert_eq!(summary.timestamp.unwrap(), "2026-01-01T00:00:00Z");
        assert_eq!(summary.message_count, 2);
    }

    #[test]
    fn summary_content_array() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "timestamp": "2026-01-01T00:00:00Z", "message": {"role": "user", "content": [{"type": "text", "text": "part one"}, {"type": "text", "text": "part two"}]}}"#,
        ]);
        let summary = parse_claude_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "part one part two");
        assert_eq!(summary.message_count, 1);
    }

    #[test]
    fn summary_skips_non_message_types() {
        let f = write_jsonl_file(&[
            r#"{"type": "system", "timestamp": "2026-01-01T00:00:00Z"}"#,
            r#"{"type": "user", "timestamp": "2026-01-01T00:00:01Z", "message": {"role": "user", "content": "Hello"}}"#,
        ]);
        let summary = parse_claude_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "Hello");
        assert_eq!(summary.timestamp.unwrap(), "2026-01-01T00:00:00Z");
        assert_eq!(summary.message_count, 1);
    }

    #[test]
    fn summary_empty_file() {
        let f = write_jsonl_file(&[]);
        let summary = parse_claude_session_summary(f.path()).unwrap();
        assert!(summary.first_message.is_none());
        assert!(summary.timestamp.is_none());
        assert_eq!(summary.message_count, 0);
    }

    // --- Session loading ---

    #[test]
    fn load_text_messages() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "timestamp": "2026-01-01T00:00:00Z", "message": {"role": "user", "content": "Hello"}}"#,
            r#"{"type": "assistant", "timestamp": "2026-01-01T00:00:01Z", "message": {"role": "assistant", "content": "Hi there!"}}"#,
        ]);
        let messages = load_claude_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[0].message_type, "text");
        assert_eq!(
            messages[0].timestamp.as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[1].content, "Hi there!");
    }

    #[test]
    fn load_tool_use_and_result() {
        let f = write_jsonl_file(&[
            r#"{"type": "assistant", "timestamp": "2026-01-01T00:00:00Z", "message": {"role": "assistant", "content": [{"type": "text", "text": "Let me check."}, {"type": "tool_use", "name": "Read", "input": {"path": "test.rs"}}, {"type": "tool_result", "content": "file contents"}]}}"#,
        ]);
        let messages = load_claude_session(f.path()).unwrap();
        // Should produce: text, tool_result, then tool_use
        assert_eq!(messages.len(), 3);

        // tool_result comes first (inline in content array processing)
        assert_eq!(messages[0].message_type, "tool_result");
        assert_eq!(messages[0].tool_result.as_deref(), Some("file contents"));

        // Then text
        assert_eq!(messages[1].message_type, "text");
        assert_eq!(messages[1].content, "Let me check.");

        // Then tool_use
        assert_eq!(messages[2].message_type, "tool_use");
        let tu = messages[2].tool_use.as_ref().unwrap();
        assert_eq!(tu.name, "Read");
        assert!(tu.input_preview.contains("test.rs"));
    }

    #[test]
    fn load_skips_sidechain() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "timestamp": "2026-01-01T00:00:00Z", "message": {"role": "user", "content": "Hello"}}"#,
            r#"{"type": "assistant", "timestamp": "2026-01-01T00:00:01Z", "isSidechain": true, "message": {"role": "assistant", "content": "subagent work"}}"#,
            r#"{"type": "assistant", "timestamp": "2026-01-01T00:00:02Z", "message": {"role": "assistant", "content": "Main response"}}"#,
        ]);
        let messages = load_claude_session(f.path()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[1].content, "Main response");
    }

    #[test]
    fn load_skips_non_message_types() {
        let f = write_jsonl_file(&[
            r#"{"type": "system", "message": {"content": "system stuff"}}"#,
            r#"{"type": "user", "message": {"role": "user", "content": "Hello"}}"#,
        ]);
        let messages = load_claude_session(f.path()).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].content, "Hello");
    }

    #[test]
    fn load_empty_session() {
        let f = write_jsonl_file(&[]);
        let messages = load_claude_session(f.path()).unwrap();
        assert!(messages.is_empty());
    }

    // --- Skills ---

    #[test]
    fn list_skills_skill_md() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("skills").join("my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: my-skill\ndescription: \"Test skill\"\n---\n\n# My Skill\n",
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "my-skill");
        assert_eq!(skills[0].description.as_deref(), Some("Test skill"));
    }

    #[test]
    fn list_skills_loose_md() {
        let dir = tempfile::tempdir().unwrap();
        let skills_dir = dir.path().join("skills");
        std::fs::create_dir_all(&skills_dir).unwrap();
        std::fs::write(
            skills_dir.join("refactor.md"),
            "---\nname: refactor\ndescription: Refactoring helper\n---\n\nContent\n",
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "refactor");
    }

    #[test]
    fn list_skills_name_from_dir() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("skills").join("auto-named");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\n---\n\nNo name in frontmatter\n",
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "auto-named");
    }

    #[test]
    fn list_skills_empty() {
        let dir = tempfile::tempdir().unwrap();
        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let skills = provider.list_skills().unwrap();
        assert!(skills.is_empty());
    }

    // --- Plans ---

    #[test]
    fn list_plans_basic() {
        let dir = tempfile::tempdir().unwrap();
        let plans_dir = dir.path().join("plans");
        std::fs::create_dir_all(&plans_dir).unwrap();
        std::fs::write(
            plans_dir.join("migration.md"),
            "# Migration Plan\n\nSteps here.",
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let plans = provider.list_plans().unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].name, "migration");
        assert!(plans[0].content.contains("Migration Plan"));
        assert!(plans[0].modified.is_some());
    }

    // --- Hooks ---

    #[test]
    fn list_hooks_from_settings() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo check"}]}]}}"#,
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let hooks = provider.list_hooks().unwrap();
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].event, "PreToolUse");
        assert_eq!(hooks[0].matcher, "Bash");
        assert_eq!(hooks[0].command, "echo check");
    }

    // --- Commands ---

    #[test]
    fn list_commands_basic() {
        let dir = tempfile::tempdir().unwrap();
        let commands_dir = dir.path().join("commands");
        std::fs::create_dir_all(&commands_dir).unwrap();
        std::fs::write(
            commands_dir.join("deploy.md"),
            "# Deploy\n\nDeploy the app.",
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let commands = provider.list_commands().unwrap();
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].name, "deploy");
        assert_eq!(commands[0].description.as_deref(), Some("Deploy"));
    }

    // --- Instructions ---

    #[test]
    fn list_instructions_claude_md() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("CLAUDE.md"), "Always use Rust.\n").unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let instructions = provider.list_instructions().unwrap();
        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].name, "CLAUDE.md");
        assert!(instructions[0].content.contains("Always use Rust"));
    }

    #[test]
    fn list_instructions_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let instructions = provider.list_instructions().unwrap();
        assert!(instructions.is_empty());
    }

    // --- Info ---

    #[test]
    fn info_detects_capabilities() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("projects")).unwrap();
        std::fs::create_dir_all(dir.path().join("skills")).unwrap();
        std::fs::create_dir_all(dir.path().join("plans")).unwrap();
        std::fs::create_dir_all(dir.path().join("commands")).unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"hooks": {"PreToolUse": []}}"#,
        )
        .unwrap();

        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(info.capabilities.has_sessions);
        assert!(info.capabilities.has_skills);
        assert!(info.capabilities.has_plans);
        assert!(info.capabilities.has_commands);
        assert!(info.capabilities.has_config);
        assert!(info.capabilities.has_hooks);
        assert!(info.capabilities.has_instructions); // always true
    }

    #[test]
    fn info_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        let provider = ClaudeProvider::new(dir.path().to_path_buf());
        let info = provider.info();
        assert!(!info.capabilities.has_sessions);
        assert!(!info.capabilities.has_skills);
        assert!(!info.capabilities.has_plans);
        assert!(!info.capabilities.has_commands);
        assert!(!info.capabilities.has_config);
        assert!(!info.capabilities.has_hooks);
    }

    // --- extract_searchable_text ---

    #[test]
    fn searchable_text_from_string() {
        let content: serde_json::Value = serde_json::from_str(r#""hello world""#).unwrap();
        let texts = extract_searchable_text(&content);
        assert_eq!(texts, vec!["hello world"]);
    }

    #[test]
    fn searchable_text_from_content_array() {
        let content: serde_json::Value = serde_json::from_str(
            r#"[{"type": "text", "text": "first"}, {"type": "tool_use", "name": "Read", "input": {"path": "test.rs"}}, {"type": "tool_result", "content": "result here"}]"#,
        )
        .unwrap();
        let texts = extract_searchable_text(&content);
        assert!(texts.contains(&"first".to_string()));
        assert!(texts.contains(&"Read".to_string()));
        assert!(texts.contains(&"result here".to_string()));
        // tool_use input should be serialized
        assert!(texts.iter().any(|t| t.contains("test.rs")));
    }

    #[test]
    fn searchable_text_tool_result_array() {
        let content: serde_json::Value = serde_json::from_str(
            r#"[{"type": "tool_result", "content": [{"text": "line1"}, {"text": "line2"}]}]"#,
        )
        .unwrap();
        let texts = extract_searchable_text(&content);
        assert!(texts.iter().any(|t| t.contains("line1")));
        assert!(texts.iter().any(|t| t.contains("line2")));
    }

    // --- build_snippet ---

    #[test]
    fn snippet_contains_match() {
        let text = "The quick brown fox jumps over the lazy dog";
        let snippet = build_snippet(text, "fox");
        assert!(snippet.contains("fox"));
    }

    #[test]
    fn snippet_no_match() {
        let text = "Hello world";
        let snippet = build_snippet(text, "xyz");
        // Falls back to truncation
        assert_eq!(snippet, "Hello world");
    }

    // --- search_session_file ---

    #[test]
    fn search_finds_matches() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "message": {"role": "user", "content": "How do I use Rust?"}}"#,
            r#"{"type": "assistant", "message": {"role": "assistant", "content": "Rust is a systems programming language."}}"#,
        ]);
        let result = search_session_file(f.path(), "test-session", "rust");
        assert!(result.is_some());
        let hit = result.unwrap();
        assert_eq!(hit.session_id, "test-session");
        assert_eq!(hit.match_count, 2); // "Rust" appears in both messages
        assert!(hit.snippet.is_some());
    }

    #[test]
    fn search_no_matches() {
        let f = write_jsonl_file(&[
            r#"{"type": "user", "message": {"role": "user", "content": "Hello"}}"#,
        ]);
        let result = search_session_file(f.path(), "test-session", "python");
        assert!(result.is_none());
    }
}
