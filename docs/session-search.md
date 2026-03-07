# Session Content Search

Search within session content (not just metadata) to find sessions containing specific text.

## How it works

### Provider trait

The `Provider` trait in `src-tauri/src/providers/mod.rs` defines:

```rust
fn search_sessions(&self, query: &str) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
    Ok(vec![]) // default: no results
}
```

Each `ContentSearchResult` contains:
- `session_id` — matches the `id` field from `list_sessions`, used to highlight matching sessions in the UI
- `match_count` — number of occurrences, used for relevance sorting
- `snippet` — text excerpt around the first match, shown in the session card

### UI integration

The search bar is conditionally rendered based on `has_session_search` in `ProviderCapabilities`. When a provider sets this to `true`, the sessions tab shows a "Search in sessions..." input below the filter bar. Results replace the default session list ordering, showing match counts and snippets on each card.

### Frontend flow

1. User types a query and submits
2. `searchSessions(providerId, query)` calls the Tauri command
3. Results are stored as a `Map<session_id, ContentSearchResult>`
4. The session list is filtered to only show sessions present in the map
5. Each `SessionCard` displays match count and snippet from the map

## Claude implementation

**File:** `src-tauri/src/providers/claude.rs`

Claude sessions are JSONL files at `~/.claude/projects/<project-hash>/<session-id>.jsonl`. Each line is a JSON object with `type: "user"|"assistant"` and a `message.content` field.

The search:

1. Walks all `.jsonl` files under `~/.claude/projects/`
2. For each file, reads line by line (streaming, not loading full file into memory)
3. Skips non-message lines (system events, etc.)
4. Extracts searchable text from `message.content` — this includes:
   - Plain text content (string or `[{type: "text", text: "..."}]` arrays)
   - Tool use names and serialized input
   - Tool result content
5. Does case-insensitive substring matching, counting occurrences
6. Builds a snippet with ~60 chars of context around the first match
7. Returns results sorted by match count descending

## Adding search for another provider

### 1. Implement `search_sessions` on the provider

Override the default in the `Provider` impl. The pattern is:

```rust
fn search_sessions(&self, query: &str) -> Result<Vec<ContentSearchResult>, Box<dyn std::error::Error>> {
    let query_lower = query.to_lowercase();
    let mut results = Vec::new();

    // Walk session files for this provider
    for session_file in /* iterate session files */ {
        let session_id = /* extract session ID from filename */;

        // Search within the file
        let mut match_count = 0;
        let mut first_snippet = None;

        for text in /* extract text content from session */ {
            let text_lower = text.to_lowercase();
            let count = text_lower.matches(&query_lower).count();
            if count > 0 {
                match_count += count;
                if first_snippet.is_none() {
                    first_snippet = Some(/* build snippet around match */);
                }
            }
        }

        if match_count > 0 {
            results.push(ContentSearchResult {
                session_id,
                match_count,
                snippet: first_snippet,
            });
        }
    }

    results.sort_by(|a, b| b.match_count.cmp(&a.match_count));
    Ok(results)
}
```

### 2. Set the capability flag

In the provider's `info()` method, set `has_session_search: true` in the `ProviderCapabilities` struct. This enables the search UI for that provider's tab.

### 3. Provider-specific considerations

| Provider | Session format | Notes |
|----------|---------------|-------|
| **Codex** | JSONL (`~/.codex/sessions/YYYY/MM/DD/*.jsonl`) | Search `event_msg` payloads (`user_message`, `agent_message`) and `response_item` content |
| **Gemini** | JSON (`~/.gemini/tmp/<hash>/chats/*.json`) | Search `messages[].content` (string or array of `{text}`) and `toolCalls[].args` |
| **Cursor** | SQLite (`state.vscdb`) + plain text (`agent-transcripts/*.txt`) | SQLite sessions need `SELECT value FROM ItemTable` then parse JSON; text transcripts can be searched directly |

The snippet-building helper (`build_snippet` in `claude.rs`) is reusable — consider extracting it to `mod.rs` if multiple providers need it.
