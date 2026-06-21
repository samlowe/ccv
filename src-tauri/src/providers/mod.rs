pub mod claude;
pub mod codex;
pub mod cursor;
pub mod gemini;
pub mod opencode;
pub mod stratacode;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

// --- Shared types used across all providers ---

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub home_path: String,
    pub capabilities: ProviderCapabilities,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProviderCapabilities {
    pub has_sessions: bool,
    pub has_instructions: bool,
    pub has_config: bool,
    pub has_skills: bool,
    pub has_plans: bool,
    pub has_hooks: bool,
    pub has_commands: bool,
    pub has_rules: bool,
    pub has_memories: bool,
    pub has_session_search: bool,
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
pub struct InstructionEntry {
    pub name: String,
    pub path: String,
    pub project: String,
    pub content: String,
    pub scope: String,
    pub description: Option<String>,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillEntry {
    pub name: String,
    pub path: String,
    pub project: String,
    pub description: Option<String>,
    pub content: String,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlanEntry {
    pub name: String,
    pub path: String,
    pub project: String,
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
pub struct ConfigEntry {
    pub name: String,
    pub path: String,
    pub project: String,
    pub content: String,
    pub language: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommandEntry {
    pub name: String,
    pub path: String,
    pub project: String,
    pub content: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RuleEntry {
    pub name: String,
    pub path: String,
    pub content: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MemoryEntry {
    pub name: String,
    pub path: String,
    pub project: String,
    pub content: String,
    pub modified: Option<String>,
    pub description: Option<String>,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillFileEntry {
    pub name: String,
    pub path: String,
    pub content: String,
    pub is_main: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ContentSearchResult {
    pub session_id: String,
    pub match_count: usize,
    pub snippet: Option<String>,
}

/// Summary of a session's metadata, used during session listing.
#[derive(Debug, Default)]
pub(crate) struct SessionSummary {
    pub first_message: Option<String>,
    pub timestamp: Option<String>,
    pub message_count: usize,
}

// --- Provider trait ---

pub trait Provider: Send + Sync {
    fn info(&self) -> ProviderInfo;

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>>;
    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>>;
    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>>;
    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>>;

    fn list_configs(&self) -> Result<Vec<ConfigEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_skills(&self) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_plans(&self) -> Result<Vec<PlanEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_hooks(&self) -> Result<Vec<HookConfig>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_commands(&self) -> Result<Vec<CommandEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_rules(&self) -> Result<Vec<RuleEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn list_memories(&self) -> Result<Vec<MemoryEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
    fn search_sessions(
        &self,
        _query: &str,
    ) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }
}

// --- Shared helpers ---

/// Truncate a string to `max` bytes and append `...` if truncated.
pub(crate) fn truncate_string(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", safe_truncate(s, max))
    } else {
        s.to_string()
    }
}

/// Safely truncate a string at a character boundary.
pub(crate) fn safe_truncate(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Build a context-aware snippet around the first occurrence of `query_lower`
/// (already lowercased) within `text`. Falls back to a plain truncation when the
/// query isn't found. Used by provider session-search implementations.
pub(crate) fn build_search_snippet(text: &str, query_lower: &str) -> String {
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
        snippet.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        safe_truncate(text, 120).to_string()
    }
}

/// Collect the searchable text fragments from a rendered `SessionMessage`:
/// its visible content plus any tool name, tool input, and tool result.
pub(crate) fn message_searchable_text(msg: &SessionMessage) -> Vec<String> {
    let mut texts = Vec::new();
    if !msg.content.is_empty() {
        texts.push(msg.content.clone());
    }
    if let Some(tool_use) = &msg.tool_use {
        if !tool_use.name.is_empty() {
            texts.push(tool_use.name.clone());
        }
        if !tool_use.input_preview.is_empty() {
            texts.push(tool_use.input_preview.clone());
        }
    }
    if let Some(tool_result) = &msg.tool_result {
        if !tool_result.is_empty() {
            texts.push(tool_result.clone());
        }
    }
    texts
}

/// Search a session's rendered messages for `query_lower` (already lowercased),
/// returning the total match count and a snippet around the first match.
///
/// Providers whose sessions are easiest to read through their existing
/// `load_session` rendering (rather than the raw on-disk format) can build their
/// `search_sessions` on top of this.
pub(crate) fn search_session_messages(
    messages: &[SessionMessage],
    session_id: &str,
    query_lower: &str,
) -> Option<ContentSearchResult> {
    let mut match_count: usize = 0;
    let mut first_snippet: Option<String> = None;

    for msg in messages {
        for text in message_searchable_text(msg) {
            let count = text.to_lowercase().matches(query_lower).count();
            if count > 0 {
                match_count += count;
                if first_snippet.is_none() {
                    first_snippet = Some(build_search_snippet(&text, query_lower));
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

/// Parse YAML-style frontmatter delimited by `---` lines.
/// Strips surrounding quotes from values.
pub(crate) fn parse_frontmatter(content: &str) -> (HashMap<String, String>, String) {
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
                let mut value = line[colon_idx + 1..].trim().to_string();
                // Strip surrounding quotes
                if (value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\''))
                {
                    value = value[1..value.len() - 1].to_string();
                }
                frontmatter.insert(key, value);
            }
        }

        return (frontmatter, body.trim_start().to_string());
    }

    (frontmatter, content.to_string())
}

/// Scan a skills directory for SKILL.md files and return SkillEntry items.
/// Each SKILL.md is expected inside a subdirectory: `skills_dir/<name>/SKILL.md`.
pub(crate) fn scan_skill_md_files(
    skills_dir: &Path,
) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let mut skills = Vec::new();

    if !skills_dir.exists() {
        return Ok(skills);
    }

    for entry in WalkDir::new(skills_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.file_name().and_then(|f| f.to_str()) == Some("SKILL.md") {
            let content = std::fs::read_to_string(path)?;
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
                project: String::new(),
                description,
                content,
                frontmatter,
            });
        }
    }

    Ok(skills)
}

/// List all files in a skill's folder (recursively) given the path to the main SKILL.md file.
/// File names use paths relative to the skill root, e.g. `subfolder/script.sh`.
pub fn list_skill_files(
    skill_path: &str,
) -> Result<Vec<SkillFileEntry>, Box<dyn std::error::Error>> {
    let path = Path::new(skill_path);
    let dir = path.parent().ok_or("Cannot determine skill directory")?;

    if !dir.exists() {
        return Ok(vec![]);
    }

    let mut files = Vec::new();
    for entry in WalkDir::new(dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let entry_path = entry.path();
        if !entry_path.is_file() {
            continue;
        }
        let rel = entry_path
            .strip_prefix(dir)
            .unwrap_or(entry_path)
            .to_string_lossy()
            .to_string();
        let content = std::fs::read_to_string(entry_path).unwrap_or_else(|_| {
            format!(
                "(binary file \u{2014} {} bytes)",
                entry_path.metadata().map(|m| m.len()).unwrap_or(0)
            )
        });
        let is_main = rel == "SKILL.md";
        files.push(SkillFileEntry {
            name: rel,
            path: entry_path.to_string_lossy().to_string(),
            content,
            is_main,
        });
    }

    // Sort: SKILL.md first, then alphabetically
    files.sort_by(|a, b| {
        if a.is_main && !b.is_main {
            std::cmp::Ordering::Less
        } else if !a.is_main && b.is_main {
            std::cmp::Ordering::Greater
        } else {
            a.name.cmp(&b.name)
        }
    });

    Ok(files)
}

/// Parse MCP servers from a JSON object (`mcpServers` key) into SkillEntry items.
pub(crate) fn parse_mcp_servers_json(
    mcp_servers: &serde_json::Map<String, serde_json::Value>,
    source_path: &str,
) -> Vec<SkillEntry> {
    let mut skills = Vec::new();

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

        let skill_content = serde_json::to_string_pretty(server_config).unwrap_or_default();

        let mut frontmatter = HashMap::new();
        frontmatter.insert("type".to_string(), "mcp_server".to_string());
        if !command.is_empty() {
            frontmatter.insert("command".to_string(), command);
        }

        skills.push(SkillEntry {
            name: name.clone(),
            path: source_path.to_string(),
            project: String::new(),
            description,
            content: skill_content,
            frontmatter,
        });
    }

    skills
}

/// Extract a description from the first non-empty line of markdown content.
/// Strips leading `#` characters if present.
pub(crate) fn description_from_first_line(content: &str) -> Option<String> {
    content.lines().find(|l| !l.trim().is_empty()).map(|l| {
        let l = l.trim();
        if l.starts_with('#') {
            l.trim_start_matches('#').trim().to_string()
        } else {
            l.to_string()
        }
    })
}

/// Decode an encoded project directory name back to an absolute filesystem path.
///
/// Claude and OpenCode encode project paths by replacing `/` with `-`, e.g.
/// `/home/user/my-project` becomes `home-user-my-project`. This is ambiguous
/// because literal hyphens in directory names are indistinguishable from path
/// separators. We resolve the ambiguity by checking the filesystem: at each `-`,
/// we try treating it as a path separator first, then as a literal hyphen.
pub(crate) fn decode_project_dir_to_path(encoded: &str) -> PathBuf {
    let naive = PathBuf::from(format!("/{}", encoded.replace('-', "/")));
    if naive.exists() {
        return naive;
    }

    // Try to resolve ambiguous hyphens by checking filesystem
    let parts: Vec<&str> = encoded.split('-').collect();
    if let Some(path) = resolve_path_segments(&parts, &PathBuf::from("/")) {
        return path;
    }

    // Fallback to naive decode
    naive
}

/// Recursively try to build a valid filesystem path from hyphen-separated segments.
/// At each step, tries progressively longer hyphenated segments (greedy shortest-first
/// for the path separator interpretation, then falling back to literal hyphens).
fn resolve_path_segments(parts: &[&str], base: &Path) -> Option<PathBuf> {
    if parts.is_empty() {
        return if base.exists() {
            Some(base.to_path_buf())
        } else {
            None
        };
    }

    let mut segment = String::from(parts[0]);
    for i in 0..parts.len() {
        if i > 0 {
            segment.push('-');
            segment.push_str(parts[i]);
        }
        let candidate = base.join(&segment);
        let remaining = &parts[i + 1..];

        if remaining.is_empty() {
            // Last segment \u{2014} check if the full path exists
            if candidate.exists() {
                return Some(candidate);
            }
        } else if candidate.is_dir() {
            // Not the last segment \u{2014} recurse into this directory
            if let Some(result) = resolve_path_segments(remaining, &candidate) {
                return Some(result);
            }
        }
    }

    None
}

/// Discover known project root paths from providers that encode them (Claude, OpenCode).
/// This allows providers that don't track project roots (Codex, Gemini) to find
/// project-level config by checking these discovered roots.
pub(crate) fn discover_known_project_roots() -> Vec<(String, PathBuf)> {
    let mut roots = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let Some(home) = dirs::home_dir() else {
        return roots;
    };

    // From Claude: ~/.claude/projects/<encoded-path>/
    let claude_projects = home.join(".claude").join("projects");
    if claude_projects.exists() {
        if let Ok(entries) = std::fs::read_dir(&claude_projects) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.path().is_dir() {
                    let encoded = entry.file_name().to_string_lossy().to_string();
                    let root = decode_project_dir_to_path(&encoded);
                    if seen.insert(root.clone()) {
                        let label = root.to_string_lossy().to_string();
                        roots.push((label, root));
                    }
                }
            }
        }
    }

    // From OpenCode: ~/.local/share/opencode/project/<encoded-path>/
    let opencode_data = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".local/share"))
        .join("opencode")
        .join("project");
    if opencode_data.exists() {
        if let Ok(entries) = std::fs::read_dir(&opencode_data) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.path().is_dir() {
                    let encoded = entry.file_name().to_string_lossy().to_string();
                    let root = decode_project_dir_to_path(&encoded);
                    if seen.insert(root.clone()) {
                        let label = root.to_string_lossy().to_string();
                        roots.push((label, root));
                    }
                }
            }
        }
    }

    roots
}

// --- Provider resolution ---

struct ResolvedProvider {
    provider: Box<dyn Provider>,
    exists: bool,
}

fn resolve_claude(home: &Path) -> ResolvedProvider {
    let path = home.join(".claude");
    let exists = path.exists();
    ResolvedProvider {
        provider: Box::new(claude::ClaudeProvider::new(path)),
        exists,
    }
}

fn resolve_codex(home: &Path) -> ResolvedProvider {
    let path = std::env::var("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".codex"));
    let exists = path.exists();
    ResolvedProvider {
        provider: Box::new(codex::CodexProvider::new(path)),
        exists,
    }
}

fn resolve_cursor(home: &Path) -> Option<ResolvedProvider> {
    let path = get_cursor_data_path(home)?;
    let exists = path.exists();
    Some(ResolvedProvider {
        provider: Box::new(cursor::CursorProvider::new(path)),
        exists,
    })
}

fn resolve_gemini(home: &Path) -> ResolvedProvider {
    let gemini_base = std::env::var("GEMINI_CLI_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.to_path_buf());
    let path = gemini_base.join(".gemini");
    let exists = path.exists();
    ResolvedProvider {
        provider: Box::new(gemini::GeminiProvider::new(path)),
        exists,
    }
}

fn resolve_stratacode(home: &Path) -> ResolvedProvider {
    let path = std::env::var("STRATACODE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".stratacode"));
    let exists = path.exists();
    ResolvedProvider {
        provider: Box::new(stratacode::StratacodeProvider::new(path)),
        exists,
    }
}

fn resolve_opencode(home: &Path) -> ResolvedProvider {
    let data_path = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".local/share"))
        .join("opencode");
    let config_path = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".config"))
        .join("opencode");
    let exists = data_path.exists() || config_path.exists();
    ResolvedProvider {
        provider: Box::new(opencode::OpenCodeProvider::new(data_path, config_path)),
        exists,
    }
}

// --- Provider discovery ---

pub fn discover_providers() -> Vec<ProviderInfo> {
    let mut providers = Vec::new();

    let Some(home) = dirs::home_dir() else {
        return providers;
    };

    let resolvers: Vec<Option<ResolvedProvider>> = vec![
        Some(resolve_claude(&home)),
        Some(resolve_codex(&home)),
        resolve_cursor(&home),
        Some(resolve_gemini(&home)),
        Some(resolve_opencode(&home)),
        Some(resolve_stratacode(&home)),
    ];

    for resolved in resolvers.into_iter().flatten() {
        if resolved.exists {
            providers.push(resolved.provider.info());
        }
    }

    providers
}

pub fn get_provider(id: &str) -> Result<Box<dyn Provider>, String> {
    let home = dirs::home_dir().ok_or("Cannot find home directory")?;

    let resolved = match id {
        "claude" => Some(resolve_claude(&home)),
        "codex" => Some(resolve_codex(&home)),
        "cursor" => resolve_cursor(&home),
        "gemini" => Some(resolve_gemini(&home)),
        "opencode" => Some(resolve_opencode(&home)),
        "stratacode" => Some(resolve_stratacode(&home)),
        _ => return Err(format!("Unknown provider: {}", id)),
    };

    match resolved {
        Some(r) if r.exists => Ok(r.provider),
        Some(_) => Err(format!("{} directory not found", id)),
        None => Err(format!("{} not available on this platform", id)),
    }
}

fn get_cursor_data_path(home: &std::path::Path) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library/Application Support/Cursor/User"))
    }
    #[cfg(target_os = "linux")]
    {
        Some(home.join(".config/Cursor/User"))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var("APPDATA")
            .ok()
            .map(|appdata| PathBuf::from(appdata).join("Cursor/User"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- safe_truncate ---

    #[test]
    fn safe_truncate_short_string() {
        assert_eq!(safe_truncate("hello", 10), "hello");
    }

    #[test]
    fn safe_truncate_exact_length() {
        assert_eq!(safe_truncate("hello", 5), "hello");
    }

    #[test]
    fn safe_truncate_truncates() {
        assert_eq!(safe_truncate("hello world", 5), "hello");
    }

    #[test]
    fn safe_truncate_empty() {
        assert_eq!(safe_truncate("", 5), "");
    }

    #[test]
    fn safe_truncate_multibyte_char_boundary() {
        // "caf\u{00e9}" = 5 bytes (\u{00e9} is 2 bytes), truncating at 4 should not split \u{00e9}
        let s = "caf\u{00e9}";
        assert_eq!(s.len(), 5);
        let result = safe_truncate(s, 4);
        assert_eq!(result, "caf");
    }

    #[test]
    fn safe_truncate_emoji() {
        let s = "hi \u{1f389} there";
        // \u{1f389} is 4 bytes, starts at byte 3
        let result = safe_truncate(s, 5);
        assert_eq!(result, "hi ");
    }

    // --- parse_frontmatter ---

    #[test]
    fn parse_frontmatter_no_frontmatter() {
        let content = "Just some content\nwith lines";
        let (fm, body) = parse_frontmatter(content);
        assert!(fm.is_empty());
        assert_eq!(body, content);
    }

    #[test]
    fn parse_frontmatter_basic() {
        let content = "---\nname: my-skill\ndescription: A test skill\n---\n\n# Body here";
        let (fm, body) = parse_frontmatter(content);
        assert_eq!(fm.get("name").unwrap(), "my-skill");
        assert_eq!(fm.get("description").unwrap(), "A test skill");
        assert_eq!(body, "# Body here");
    }

    #[test]
    fn parse_frontmatter_strips_double_quotes() {
        let content = "---\nname: \"my-skill\"\ndescription: \"A quoted description\"\n---\nBody";
        let (fm, _body) = parse_frontmatter(content);
        assert_eq!(fm.get("name").unwrap(), "my-skill");
        assert_eq!(fm.get("description").unwrap(), "A quoted description");
    }

    #[test]
    fn parse_frontmatter_strips_single_quotes() {
        let content = "---\nname: 'my-skill'\n---\nBody";
        let (fm, _body) = parse_frontmatter(content);
        assert_eq!(fm.get("name").unwrap(), "my-skill");
    }

    #[test]
    fn parse_frontmatter_preserves_inner_quotes() {
        let content = "---\nname: it's a \"test\"\n---\nBody";
        let (fm, _body) = parse_frontmatter(content);
        // Mismatched quotes \u{2014} not stripped
        assert_eq!(fm.get("name").unwrap(), "it's a \"test\"");
    }

    #[test]
    fn parse_frontmatter_value_with_colon() {
        let content = "---\ndescription: MCP Server: npx foo\n---\nBody";
        let (fm, _body) = parse_frontmatter(content);
        assert_eq!(fm.get("description").unwrap(), "MCP Server: npx foo");
    }

    #[test]
    fn parse_frontmatter_empty_value() {
        let content = "---\nname:\n---\nBody";
        let (fm, _body) = parse_frontmatter(content);
        assert_eq!(fm.get("name").unwrap(), "");
    }

    #[test]
    fn parse_frontmatter_unclosed() {
        let content = "---\nname: test\nno closing delimiter";
        let (fm, body) = parse_frontmatter(content);
        assert!(fm.is_empty());
        assert_eq!(body, content);
    }

    // --- truncate_string ---

    #[test]
    fn truncate_string_short() {
        assert_eq!(truncate_string("hello", 10), "hello");
    }

    #[test]
    fn truncate_string_over_limit() {
        assert_eq!(truncate_string("hello world", 5), "hello...");
    }

    #[test]
    fn truncate_string_exact_limit() {
        assert_eq!(truncate_string("hello", 5), "hello");
    }

    #[test]
    fn truncate_string_empty() {
        assert_eq!(truncate_string("", 5), "");
    }

    // --- get_cursor_data_path ---

    #[test]
    fn cursor_data_path_returns_some() {
        let home = PathBuf::from("/home/testuser");
        let result = get_cursor_data_path(&home);
        // On linux, should return Some path containing "Cursor"
        #[cfg(target_os = "linux")]
        assert!(result.unwrap().to_string_lossy().contains("Cursor"));
        #[cfg(target_os = "macos")]
        assert!(result.unwrap().to_string_lossy().contains("Cursor"));
        // On unsupported platforms, may be None
        let _ = result;
    }

    // --- scan_skill_md_files ---

    #[test]
    fn scan_skill_md_files_finds_skills() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: my-skill\ndescription: A test\n---\n\n# Content\n",
        )
        .unwrap();

        let skills = scan_skill_md_files(dir.path()).unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "my-skill");
        assert_eq!(skills[0].description.as_deref(), Some("A test"));
    }

    #[test]
    fn scan_skill_md_files_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        let skills = scan_skill_md_files(dir.path()).unwrap();
        assert!(skills.is_empty());
    }

    #[test]
    fn scan_skill_md_files_nonexistent_dir() {
        let skills = scan_skill_md_files(Path::new("/tmp/nonexistent-skills-test")).unwrap();
        assert!(skills.is_empty());
    }

    #[test]
    fn scan_skill_md_files_name_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("auto-named");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "---\n---\nNo name\n").unwrap();

        let skills = scan_skill_md_files(dir.path()).unwrap();
        assert_eq!(skills[0].name, "auto-named");
    }

    // --- parse_mcp_servers_json ---

    #[test]
    fn parse_mcp_servers_json_basic() {
        let json: serde_json::Value =
            serde_json::from_str(r#"{"test-server": {"command": "npx", "args": ["-y", "test"]}}"#)
                .unwrap();
        let servers = json.as_object().unwrap();
        let skills = parse_mcp_servers_json(servers, "/path/to/config.json");
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "test-server");
        assert!(skills[0].description.as_ref().unwrap().contains("npx"));
        assert_eq!(skills[0].path, "/path/to/config.json");
    }

    #[test]
    fn parse_mcp_servers_json_no_command() {
        let json: serde_json::Value =
            serde_json::from_str(r#"{"srv": {"url": "http://localhost"}}"#).unwrap();
        let servers = json.as_object().unwrap();
        let skills = parse_mcp_servers_json(servers, "/config.json");
        assert_eq!(skills[0].description.as_deref(), Some("MCP Server"));
    }

    // --- description_from_first_line ---

    #[test]
    fn description_heading() {
        assert_eq!(
            description_from_first_line("# My Heading\n\nBody").as_deref(),
            Some("My Heading")
        );
    }

    #[test]
    fn description_plain_text() {
        assert_eq!(
            description_from_first_line("Plain line\nMore").as_deref(),
            Some("Plain line")
        );
    }

    #[test]
    fn description_empty() {
        assert!(description_from_first_line("").is_none());
    }

    #[test]
    fn description_skips_empty_lines() {
        assert_eq!(
            description_from_first_line("\n\n  \n# Title").as_deref(),
            Some("Title")
        );
    }

    // --- list_skill_files ---

    #[test]
    fn list_skill_files_multiple_files() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "---\nname: test\n---\n# Skill").unwrap();
        std::fs::write(skill_dir.join("helper.sh"), "#!/bin/bash\necho hi").unwrap();
        std::fs::write(skill_dir.join("README.md"), "# README").unwrap();

        let skill_path = skill_dir.join("SKILL.md");
        let files = list_skill_files(skill_path.to_str().unwrap()).unwrap();

        assert_eq!(files.len(), 3);
        // SKILL.md should be first
        assert_eq!(files[0].name, "SKILL.md");
        assert!(files[0].is_main);
        // Remaining sorted alphabetically
        assert_eq!(files[1].name, "README.md");
        assert!(!files[1].is_main);
        assert_eq!(files[2].name, "helper.sh");
        assert!(!files[2].is_main);
    }

    #[test]
    fn list_skill_files_single_file() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("solo");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "# Solo skill").unwrap();

        let skill_path = skill_dir.join("SKILL.md");
        let files = list_skill_files(skill_path.to_str().unwrap()).unwrap();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "SKILL.md");
        assert!(files[0].is_main);
        assert_eq!(files[0].content, "# Solo skill");
    }

    #[test]
    fn list_skill_files_nonexistent_dir() {
        let files = list_skill_files("/tmp/nonexistent-skill-dir-test/SKILL.md").unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn list_skill_files_includes_nested_files() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("with-subdir");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "# Main").unwrap();
        std::fs::create_dir_all(skill_dir.join("subdir")).unwrap();
        std::fs::write(skill_dir.join("subdir").join("nested.txt"), "nested").unwrap();

        let skill_path = skill_dir.join("SKILL.md");
        let files = list_skill_files(skill_path.to_str().unwrap()).unwrap();

        assert_eq!(files.len(), 2);
        assert_eq!(files[0].name, "SKILL.md");
        assert!(files[0].is_main);
        assert_eq!(files[1].name, "subdir/nested.txt");
        assert!(!files[1].is_main);
        assert_eq!(files[1].content, "nested");
    }

    #[test]
    fn list_skill_files_reads_content() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("content-test");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "# Main skill").unwrap();
        std::fs::write(
            skill_dir.join("setup.sh"),
            "#!/bin/bash\nset -e\necho setup",
        )
        .unwrap();

        let skill_path = skill_dir.join("SKILL.md");
        let files = list_skill_files(skill_path.to_str().unwrap()).unwrap();

        let script = files.iter().find(|f| f.name == "setup.sh").unwrap();
        assert_eq!(script.content, "#!/bin/bash\nset -e\necho setup");
    }
}
