use super::*;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub struct StratacodeProvider {
    /// The Strata home directory (e.g. `~/.stratacode`).
    path: PathBuf,
}

impl StratacodeProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Provider for StratacodeProvider {
    fn info(&self) -> ProviderInfo {
        let workdirs = self.path.join("workdirs");

        ProviderInfo {
            id: "stratacode".to_string(),
            name: "StrataCode".to_string(),
            home_path: self.path.to_string_lossy().to_string(),
            capabilities: ProviderCapabilities {
                has_sessions: workdirs.exists(),
                has_instructions: false,
                has_config: false,
                has_skills: false,
                has_plans: false,
                has_hooks: false,
                has_commands: false,
                has_rules: false,
                has_memories: false,
                has_session_search: true,
            },
        }
    }

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>> {
        let workdirs = self.path.join("workdirs");
        let mut sessions = Vec::new();

        if !workdirs.exists() {
            return Ok(sessions);
        }

        // Sessions live at workdirs/<encoded-workdir>/sessions/<id>.jsonl
        for workdir in fs::read_dir(&workdirs)?.filter_map(|e| e.ok()) {
            let workdir_path = workdir.path();
            if !workdir_path.is_dir() {
                continue;
            }

            // The directory name is the URL-percent-encoded project root path.
            let encoded = workdir.file_name().to_string_lossy().to_string();
            let project = percent_decode(&encoded);

            let sessions_dir = workdir_path.join("sessions");
            if !sessions_dir.exists() {
                continue;
            }

            for file in fs::read_dir(&sessions_dir)?.filter_map(|e| e.ok()) {
                let file_path = file.path();

                // Only `.jsonl` session files (skips index.json and anything else).
                if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                    continue;
                }

                let session_id = file_path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();

                let size_bytes = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
                let summary = parse_stratacode_session_summary(&file_path).unwrap_or_default();

                sessions.push(SessionEntry {
                    id: session_id,
                    path: file_path.to_string_lossy().to_string(),
                    project: project.clone(),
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
        load_stratacode_session(Path::new(path))
    }

    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>> {
        Ok(vec![])
    }

    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(String::new())
    }

    fn search_sessions(
        &self,
        query: &str,
    ) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
        let workdirs = self.path.join("workdirs");
        let query_lower = query.to_lowercase();

        if !workdirs.exists() || query_lower.is_empty() {
            return Ok(Vec::new());
        }

        // Collect every session file path first, then search them in parallel.
        // Sessions live at workdirs/<encoded-workdir>/sessions/<id>.jsonl.
        let mut session_files: Vec<(PathBuf, String)> = Vec::new();
        for workdir in fs::read_dir(&workdirs)?.filter_map(|e| e.ok()) {
            let sessions_dir = workdir.path().join("sessions");
            if !sessions_dir.is_dir() {
                continue;
            }
            for file in fs::read_dir(&sessions_dir)?.filter_map(|e| e.ok()) {
                let file_path = file.path();
                if file_path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                    continue;
                }
                let session_id = file_path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                session_files.push((file_path, session_id));
            }
        }

        let mut results: Vec<ContentSearchResult> = session_files
            .par_iter()
            .filter_map(|(path, session_id)| {
                search_stratacode_session_file(path, session_id, &query_lower)
            })
            .collect();

        results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
        Ok(results)
    }
}

// --- Strata-specific helpers ---

/// URL-percent-decode an encoded workdir directory name back to its path.
///
/// Strata encodes the project root with every non-alphanumeric byte (including
/// `/`) `%`-escaped, e.g. `/home/user/proj` -> `%2Fhome%2Fuser%2Fproj`. Bytes
/// that are not part of a valid `%XX` escape are passed through unchanged.
fn percent_decode(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Strip a provider namespace prefix from a tool name: the display name is
/// everything after the first `:` (e.g. `functions:read_file` -> `read_file`).
fn display_tool_name(name: &str) -> String {
    match name.split_once(':') {
        Some((_, rest)) if !rest.is_empty() => rest.to_string(),
        _ => name.to_string(),
    }
}

/// Format a tool call's `args` object as a readable, truncated preview.
fn tool_args_preview(args: Option<&serde_json::Value>) -> String {
    match args {
        Some(v) if v.is_string() => truncate_string(v.as_str().unwrap_or(""), 500),
        Some(v) => truncate_string(&serde_json::to_string_pretty(v).unwrap_or_default(), 500),
        None => String::new(),
    }
}

/// Extract human-readable text from a tool_result's arbitrary `result` JSON.
///
/// Handles the common Strata shapes (string, `{content}` for file reads,
/// `{stdout, stderr, exit_code}` for shell commands, `{error}`) and the
/// synthetic-cancellation marker, falling back to pretty-printed JSON.
fn extract_result_text(result: Option<&serde_json::Value>) -> String {
    let Some(r) = result else {
        return String::new();
    };

    if r.pointer("/_stratakit_meta/synthetic_cancelled_tool_call")
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        return "⚠ Tool call was cancelled.".to_string();
    }

    if let Some(s) = r.as_str() {
        return s.to_string();
    }

    if let Some(content) = r.get("content").and_then(|c| c.as_str()) {
        return content.to_string();
    }

    let stdout = r.get("stdout").and_then(|v| v.as_str());
    let stderr = r.get("stderr").and_then(|v| v.as_str());
    if stdout.is_some() || stderr.is_some() {
        let mut parts = Vec::new();
        if let Some(o) = stdout.filter(|s| !s.is_empty()) {
            parts.push(o.to_string());
        }
        if let Some(e) = stderr.filter(|s| !s.is_empty()) {
            parts.push(format!("[stderr]\n{}", e));
        }
        let mut joined = parts.join("\n");
        if let Some(code) = r.get("exit_code").and_then(|c| c.as_i64()) {
            if code != 0 {
                joined = format!("{}\n(exit {})", joined, code);
            }
        }
        return joined;
    }

    if let Some(err) = r.get("error").and_then(|e| e.as_str()) {
        return format!("Error: {}", err);
    }

    serde_json::to_string_pretty(r).unwrap_or_default()
}

/// Read just enough of a session to summarize it for the session list.
fn parse_stratacode_session_summary(
    path: &Path,
) -> Result<SessionSummary, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut summary = SessionSummary::default();

    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        // Skip leaf-pointer control lines; they are not conversation entries.
        if value.get("__leaf__").is_some() {
            continue;
        }

        summary.message_count += 1;

        if summary.timestamp.is_none() {
            if let Some(ts) = value.get("ts").and_then(|t| t.as_str()) {
                if !ts.is_empty() {
                    summary.timestamp = Some(ts.to_string());
                }
            }
        }

        if summary.first_message.is_none()
            && value.get("kind").and_then(|k| k.as_str()) == Some("user_message")
        {
            if let Some(text) = value.pointer("/entry/text").and_then(|t| t.as_str()) {
                if !text.is_empty() {
                    summary.first_message = Some(truncate_string(text, 200));
                }
            }
        }
    }

    Ok(summary)
}

/// Load a Strata session and reconstruct the active transcript.
///
/// Strata stores a conversation tree (linked by `parent_id`) plus `__leaf__`
/// control lines marking the active tip. The transcript shown is the path from
/// the root to the current leaf (last valid `__leaf__`, else the last node).
fn load_stratacode_session(path: &Path) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);

    let mut nodes: Vec<serde_json::Value> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut leaf_candidates: Vec<String> = Vec::new();

    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if let Some(leaf) = value.get("__leaf__").and_then(|l| l.as_str()) {
            leaf_candidates.push(leaf.to_string());
            continue;
        }

        if let Some(id) = value.get("id").and_then(|i| i.as_str()) {
            index.insert(id.to_string(), nodes.len());
            nodes.push(value);
        }
    }

    // The current leaf is the last __leaf__ whose target exists, else the last
    // node line.
    let leaf_id = leaf_candidates
        .iter()
        .rev()
        .find(|l| index.contains_key(*l))
        .cloned()
        .or_else(|| {
            nodes
                .last()
                .and_then(|n| n.get("id").and_then(|i| i.as_str()))
                .map(String::from)
        });

    // Walk parent links from the leaf back to the root, guarding against cycles.
    let mut chain: Vec<usize> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut current = leaf_id;

    while let Some(id) = current {
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(&idx) = index.get(&id) else {
            break;
        };
        chain.push(idx);
        current = nodes[idx]
            .get("parent_id")
            .and_then(|p| p.as_str())
            .map(String::from);
    }

    chain.reverse();

    let mut messages = Vec::new();
    for &idx in &chain {
        render_stratacode_node(&nodes[idx], &mut messages);
    }

    Ok(messages)
}

/// Convert a single conversation-tree node into zero or more display messages.
fn render_stratacode_node(node: &serde_json::Value, messages: &mut Vec<SessionMessage>) {
    let kind = node.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    let timestamp = node
        .get("ts")
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let entry = node.get("entry");

    match kind {
        "system_instruction" => {
            let text = entry
                .and_then(|e| e.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            if !text.is_empty() {
                messages.push(SessionMessage {
                    role: "system".to_string(),
                    content: text.to_string(),
                    timestamp,
                    message_type: "system".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
        }
        "user_message" => {
            let text = entry
                .and_then(|e| e.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            if !text.is_empty() {
                messages.push(SessionMessage {
                    role: "user".to_string(),
                    content: text.to_string(),
                    timestamp,
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }
        }
        "model_response" => {
            // Reasoning/thinking segments, surfaced as their own filterable turn.
            let thoughts = entry
                .and_then(|e| e.get("thoughts"))
                .and_then(|t| t.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| t.as_str())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n")
                })
                .unwrap_or_default();
            if !thoughts.is_empty() {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: thoughts,
                    timestamp: timestamp.clone(),
                    message_type: "thinking".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }

            let text = entry
                .and_then(|e| e.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            if !text.is_empty() {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: text.to_string(),
                    timestamp: timestamp.clone(),
                    message_type: "text".to_string(),
                    tool_use: None,
                    tool_result: None,
                });
            }

            if let Some(tool_calls) = entry
                .and_then(|e| e.get("tool_calls"))
                .and_then(|t| t.as_array())
            {
                for call in tool_calls {
                    let name = call
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(display_tool_name)
                        .unwrap_or_else(|| "tool".to_string());
                    messages.push(SessionMessage {
                        role: "assistant".to_string(),
                        content: String::new(),
                        timestamp: timestamp.clone(),
                        message_type: "tool_use".to_string(),
                        tool_use: Some(ToolUseInfo {
                            name,
                            input_preview: tool_args_preview(call.get("args")),
                        }),
                        tool_result: None,
                    });
                }
            }
        }
        "tool_result" => {
            let text = extract_result_text(entry.and_then(|e| e.get("result")));
            if !text.is_empty() {
                messages.push(SessionMessage {
                    role: "assistant".to_string(),
                    content: String::new(),
                    timestamp,
                    message_type: "tool_result".to_string(),
                    tool_use: None,
                    tool_result: Some(truncate_string(&text, 2000)),
                });
            }
        }
        "summarization" => {
            messages.push(SessionMessage {
                role: "system".to_string(),
                content: "Context compacted (conversation summarized).".to_string(),
                timestamp,
                message_type: "summary".to_string(),
                tool_use: None,
                tool_result: None,
            });
        }
        _ => {}
    }
}

/// Search a single Strata session file for `query_lower` (already lowercased).
///
/// Every conversation node is searched (not just the active leaf chain), so
/// matches in rewound/abandoned branches are still found. Returns the total
/// match count and a snippet around the first match, or `None` if nothing hit.
fn search_stratacode_session_file(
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

        // Skip leaf-pointer control lines; they are not conversation entries.
        if value.get("__leaf__").is_some() {
            continue;
        }

        for text in extract_stratacode_searchable_text(&value) {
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

/// Collect the searchable text fragments from one conversation-tree node,
/// mirroring what `render_stratacode_node` surfaces in the transcript.
fn extract_stratacode_searchable_text(node: &serde_json::Value) -> Vec<String> {
    let mut texts = Vec::new();
    let kind = node.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    let entry = node.get("entry");

    match kind {
        "system_instruction" | "user_message" => {
            if let Some(text) = entry.and_then(|e| e.get("text")).and_then(|t| t.as_str()) {
                if !text.is_empty() {
                    texts.push(text.to_string());
                }
            }
        }
        "model_response" => {
            if let Some(text) = entry.and_then(|e| e.get("text")).and_then(|t| t.as_str()) {
                if !text.is_empty() {
                    texts.push(text.to_string());
                }
            }
            if let Some(thoughts) = entry
                .and_then(|e| e.get("thoughts"))
                .and_then(|t| t.as_array())
            {
                for thought in thoughts.iter().filter_map(|t| t.as_str()) {
                    if !thought.is_empty() {
                        texts.push(thought.to_string());
                    }
                }
            }
            if let Some(tool_calls) = entry
                .and_then(|e| e.get("tool_calls"))
                .and_then(|t| t.as_array())
            {
                for call in tool_calls {
                    if let Some(name) = call.get("name").and_then(|n| n.as_str()) {
                        texts.push(display_tool_name(name));
                    }
                    if let Some(args) = call.get("args") {
                        texts.push(tool_args_preview(Some(args)));
                    }
                }
            }
        }
        "tool_result" => {
            let text = extract_result_text(entry.and_then(|e| e.get("result")));
            if !text.is_empty() {
                texts.push(text);
            }
        }
        _ => {}
    }

    texts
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

    #[test]
    fn percent_decode_roundtrip() {
        assert_eq!(percent_decode("%2Fhome%2Fuser%2Fproj"), "/home/user/proj");
        // Bytes outside a valid escape pass through unchanged.
        assert_eq!(percent_decode("plain-name"), "plain-name");
        assert_eq!(percent_decode("a%2"), "a%2");
    }

    #[test]
    fn display_tool_name_strips_namespace() {
        assert_eq!(display_tool_name("functions:read_file"), "read_file");
        assert_eq!(display_tool_name("read_file"), "read_file");
        assert_eq!(display_tool_name("weird:"), "weird:");
    }

    #[test]
    fn summary_extracts_first_user_message() {
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"system_instruction","entry":{"entry_type":"system_instruction","entry_id":"a","text":"You are helpful."}}"#,
            r#"{"id":"b","parent_id":"a","ts":"2026-06-13T16:00:12+00:00","kind":"user_message","entry":{"entry_type":"user_message","entry_id":"b","text":"What files are here?"}}"#,
            r#"{"__leaf__":"b"}"#,
        ]);
        let summary = parse_stratacode_session_summary(f.path()).unwrap();
        assert_eq!(summary.first_message.unwrap(), "What files are here?");
        assert_eq!(summary.timestamp.unwrap(), "2026-06-13T16:00:09+00:00");
        // Two node lines; the __leaf__ control line is excluded.
        assert_eq!(summary.message_count, 2);
    }

    #[test]
    fn load_session_walks_root_to_leaf() {
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"system_instruction","entry":{"entry_id":"a","text":"You are helpful."}}"#,
            r#"{"id":"b","parent_id":"a","ts":"2026-06-13T16:00:12+00:00","kind":"user_message","entry":{"entry_id":"b","text":"List the repo root."}}"#,
            r#"{"id":"c","parent_id":"b","ts":"2026-06-13T16:00:14+00:00","kind":"model_response","entry":{"entry_id":"c","text":"Listing.","thoughts":["Let me think."],"tool_calls":[{"name":"functions:list_dir","args":{"path":"."},"call_id":"call_1"}]}}"#,
            r#"{"id":"d","parent_id":"c","ts":"2026-06-13T16:00:15+00:00","kind":"tool_result","entry":{"entry_id":"d","tool_call":{"name":"functions:list_dir","call_id":"call_1"},"result":["README.md","src"]}}"#,
            r#"{"id":"e","parent_id":"d","ts":"2026-06-13T16:00:16+00:00","kind":"model_response","entry":{"entry_id":"e","text":"Root has README.md and src.","thoughts":[],"tool_calls":[]}}"#,
            r#"{"__leaf__":"e"}"#,
        ]);
        let messages = load_stratacode_session(f.path()).unwrap();
        // system, user, thinking, assistant text, tool_use, tool_result, assistant text
        assert_eq!(messages.len(), 7);
        assert_eq!(messages[0].role, "system");
        assert_eq!(messages[0].message_type, "system");
        assert_eq!(messages[1].role, "user");
        assert_eq!(messages[2].message_type, "thinking");
        assert_eq!(messages[2].content, "Let me think.");
        assert_eq!(messages[3].message_type, "text");
        assert_eq!(messages[3].content, "Listing.");
        assert_eq!(messages[4].message_type, "tool_use");
        assert_eq!(messages[4].tool_use.as_ref().unwrap().name, "list_dir");
        assert!(messages[4]
            .tool_use
            .as_ref()
            .unwrap()
            .input_preview
            .contains("path"));
        assert_eq!(messages[5].message_type, "tool_result");
        assert!(messages[5]
            .tool_result
            .as_ref()
            .unwrap()
            .contains("README.md"));
        assert_eq!(messages[6].content, "Root has README.md and src.");
    }

    #[test]
    fn load_session_excludes_abandoned_branch() {
        // b has two children (c and the rewound c2); the leaf points at c2's
        // child, so c must be excluded from the transcript.
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"user_message","entry":{"entry_id":"a","text":"first"}}"#,
            r#"{"id":"b","parent_id":"a","ts":"2026-06-13T16:00:10+00:00","kind":"user_message","entry":{"entry_id":"b","text":"anchor"}}"#,
            r#"{"id":"c","parent_id":"b","ts":"2026-06-13T16:00:11+00:00","kind":"user_message","entry":{"entry_id":"c","text":"abandoned"}}"#,
            r#"{"id":"c2","parent_id":"b","ts":"2026-06-13T16:00:12+00:00","kind":"user_message","entry":{"entry_id":"c2","text":"kept"}}"#,
            r#"{"__leaf__":"c"}"#,
            r#"{"__leaf__":"c2"}"#,
        ]);
        let messages = load_stratacode_session(f.path()).unwrap();
        let texts: Vec<&str> = messages.iter().map(|m| m.content.as_str()).collect();
        assert_eq!(texts, vec!["first", "anchor", "kept"]);
    }

    #[test]
    fn search_finds_matches_across_node_kinds() {
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"user_message","entry":{"entry_id":"a","text":"How do I parse JSON in Rust?"}}"#,
            r#"{"id":"b","parent_id":"a","ts":"2026-06-13T16:00:12+00:00","kind":"model_response","entry":{"entry_id":"b","text":"Use serde_json to parse JSON.","thoughts":["They want JSON parsing."],"tool_calls":[]}}"#,
            r#"{"__leaf__":"b"}"#,
        ]);
        let result = search_stratacode_session_file(f.path(), "sess1", "json").unwrap();
        assert_eq!(result.session_id, "sess1");
        // Case-insensitive "json" hits: once in the user text, twice in the
        // response text ("serde_json" and "JSON."), once in the thought.
        assert_eq!(result.match_count, 4);
        assert!(result.snippet.unwrap().to_lowercase().contains("json"));
    }

    #[test]
    fn search_returns_none_when_no_match() {
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"user_message","entry":{"entry_id":"a","text":"Hello there."}}"#,
            r#"{"__leaf__":"a"}"#,
        ]);
        assert!(search_stratacode_session_file(f.path(), "sess1", "nonexistent").is_none());
    }

    #[test]
    fn search_matches_tool_call_names_and_args() {
        let f = write_jsonl_file(&[
            r#"{"id":"a","parent_id":null,"ts":"2026-06-13T16:00:09+00:00","kind":"model_response","entry":{"entry_id":"a","text":"","thoughts":[],"tool_calls":[{"name":"functions:read_file","args":{"path":"src/main.rs"},"call_id":"c1"}]}}"#,
            r#"{"__leaf__":"a"}"#,
        ]);
        // Matches the tool name (read_file) ...
        assert!(search_stratacode_session_file(f.path(), "s", "read_file").is_some());
        // ... and text inside the args preview.
        assert!(search_stratacode_session_file(f.path(), "s", "main.rs").is_some());
    }

    #[test]
    fn extract_result_text_handles_shapes() {
        // String result.
        assert_eq!(
            extract_result_text(Some(&serde_json::json!("hello"))),
            "hello"
        );
        // File-read content object.
        assert_eq!(
            extract_result_text(Some(&serde_json::json!({"content": "file body"}))),
            "file body"
        );
        // Shell command with non-zero exit.
        let shell = serde_json::json!({"stdout": "out", "stderr": "bad", "exit_code": 1});
        let text = extract_result_text(Some(&shell));
        assert!(text.contains("out"));
        assert!(text.contains("[stderr]"));
        assert!(text.contains("(exit 1)"));
        // Cancelled tool call.
        let cancelled = serde_json::json!({
            "error": "Tool call was cancelled.",
            "_stratakit_meta": {"synthetic_cancelled_tool_call": true}
        });
        assert!(extract_result_text(Some(&cancelled)).contains("cancelled"));
    }
}
