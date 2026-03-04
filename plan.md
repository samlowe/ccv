# CCV Multi-Provider Support Plan

## Research Summary

### What Each Provider Stores

#### Claude Code (`~/.claude/`)
```
~/.claude/
├── projects/{project-name}/{sessionId}.jsonl    # Sessions (JSONL)
├── skills/{name}/SKILL.md or {name}.md          # Skills (Markdown + frontmatter)
├── plans/{name}.md                              # Plans (Markdown)
├── commands/{name}.md                           # Commands (Markdown)
├── hooks/*.sh                                   # Hook scripts
├── settings.json                                # Settings + hooks config (JSON)
└── (project root) CLAUDE.md                     # Project instructions
```
- Sessions: JSONL with `{type, timestamp, message: {role, content[{type,text}|{type,name,input}|{type,content}]}}`
- Config: JSON (`settings.json`)
- Instructions: `CLAUDE.md` (plain Markdown)

#### OpenAI Codex CLI (`~/.codex/`)
```
~/.codex/
├── sessions/YYYY/MM/DD/rollout-*.jsonl    # Sessions (JSONL, different schema)
├── config.toml                             # Config (TOML format)
├── AGENTS.md                               # Global instructions (Markdown)
├── AGENTS.override.md                      # Temp override instructions
├── rules/*.rules                           # Exec policy rules (Starlark)
└── log/codex-tui.log                       # Logs
```
- Sessions: JSONL with events like `codex.user_prompt`, `codex.tool_decision`, `codex.tool_result`, containing service/version/model metadata
- Config: TOML (`config.toml`) with model, approval_policy, sandbox_mode, MCP servers, profiles
- Instructions: `AGENTS.md` (standard Markdown, no frontmatter needed)
- Rules: `.rules` files in Starlark format for exec policy

#### Cursor (`~/.config/Cursor/` + `~/.cursor/`)
```
~/.config/Cursor/
└── User/
    ├── settings.json                              # User settings (VS Code JSON)
    ├── globalStorage/state.vscdb                   # Global state (SQLite)
    └── workspaceStorage/{hash}/
        ├── state.vscdb                            # Chat history (SQLite)
        └── workspace.json                         # Maps hash → project path

~/.cursor/
├── extensions/                                    # VS Code extensions
└── mcp.json                                       # MCP server config

(project level)
├── .cursor/rules/*.mdc                            # Project rules (Markdown + frontmatter)
├── .cursorrules                                    # Legacy project rules
└── .cursorignore                                  # Ignore file
```
- Sessions: SQLite key-value store (`ItemTable`), chat data in JSON blobs under keys like `composer.composerData` (new) or `workbench.panel.aichat.view.aichat.chatdata` (legacy)
- Config: `settings.json` (VS Code-style JSON)
- Instructions: `.cursor/rules/*.mdc` files with frontmatter (`description`, `globs`)
- No equivalents to: Skills, Plans, Hooks, Commands

### Feature Mapping Across Providers

| ccv Concept      | Claude Code              | Codex CLI                  | Cursor                          |
|------------------|--------------------------|----------------------------|---------------------------------|
| **Sessions**     | projects/*.jsonl         | sessions/rollout-*.jsonl   | SQLite state.vscdb              |
| **Instructions** | CLAUDE.md                | AGENTS.md                  | .cursor/rules/*.mdc             |
| **Config**       | settings.json (JSON)     | config.toml (TOML)         | settings.json (VS Code JSON)    |
| **Skills**       | skills/*.md              | —                          | —                               |
| **Plans**        | plans/*.md               | —                          | —                               |
| **Hooks**        | settings.json + hooks/   | —                          | —                               |
| **Commands**     | commands/*.md            | —                          | —                               |
| **Rules**        | —                        | rules/*.rules (Starlark)   | .cursor/rules/*.mdc (via globs) |
| **MCP Config**   | (in settings.json)       | (in config.toml)           | ~/.cursor/mcp.json              |

---

## Architecture Proposal

### Design Principles

1. **Provider trait in Rust** — each provider implements a common interface
2. **Dynamic capabilities** — UI tabs appear/disappear based on what a provider supports
3. **Normalize to common types** — Sessions, Instructions, Config all use shared output types that the UI already knows how to render
4. **Provider-specific tabs preserved** — Skills/Plans/Hooks/Commands stay as Claude-specific; Rules stays as Codex-specific
5. **Provider discovery** — auto-detect installed providers at startup by checking known paths

### Backend Changes (Rust)

#### New file structure:
```
src-tauri/src/
├── lib.rs                  # Tauri commands (updated for multi-provider)
├── providers/
│   ├── mod.rs              # Provider trait, ProviderCapabilities, discovery
│   ├── claude.rs           # Claude Code provider (refactored from scanner.rs)
│   ├── codex.rs            # OpenAI Codex CLI provider (NEW)
│   └── cursor.rs           # Cursor provider (NEW)
├── types.rs                # Shared types (extracted from scanner.rs)
└── scanner.rs              # REMOVED — logic moves to providers/claude.rs
```

#### Provider trait:
```rust
pub struct ProviderInfo {
    pub id: String,           // "claude", "codex", "cursor"
    pub name: String,         // "Claude Code", "Codex CLI", "Cursor"
    pub home_path: String,    // detected path
    pub capabilities: ProviderCapabilities,
}

pub struct ProviderCapabilities {
    pub has_sessions: bool,
    pub has_instructions: bool,
    pub has_config: bool,
    pub has_skills: bool,
    pub has_plans: bool,
    pub has_hooks: bool,
    pub has_commands: bool,
    pub has_rules: bool,
}

pub trait Provider {
    fn info(&self) -> ProviderInfo;
    fn scan(&self) -> Result<ProviderInfo>;

    // Common features (return empty Vec if unsupported)
    fn list_sessions(&self) -> Result<Vec<SessionEntry>>;
    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>>;
    fn list_instructions(&self) -> Result<Vec<InstructionEntry>>;
    fn read_config(&self) -> Result<String>;  // raw config content

    // Provider-specific (default to empty)
    fn list_skills(&self) -> Result<Vec<SkillEntry>> { Ok(vec![]) }
    fn list_plans(&self) -> Result<Vec<PlanEntry>> { Ok(vec![]) }
    fn list_hooks(&self) -> Result<Vec<HookConfig>> { Ok(vec![]) }
    fn list_commands(&self) -> Result<Vec<CommandEntry>> { Ok(vec![]) }
    fn list_rules(&self) -> Result<Vec<RuleEntry>> { Ok(vec![]) }
}
```

#### New shared type — InstructionEntry:
```rust
pub struct InstructionEntry {
    pub name: String,          // "CLAUDE.md", "AGENTS.md", "auth-rules.mdc"
    pub path: String,          // absolute path
    pub content: String,       // markdown content
    pub scope: String,         // "global", "project"
    pub description: Option<String>,
    pub frontmatter: HashMap<String, String>,
}
```

#### New shared type — RuleEntry (for Codex exec policy rules):
```rust
pub struct RuleEntry {
    pub name: String,
    pub path: String,
    pub content: String,
    pub description: Option<String>,
}
```

#### Tauri command changes:
```rust
// NEW: discover all available providers
#[tauri::command]
fn discover_providers() -> Result<Vec<ProviderInfo>, String>

// CHANGED: all data commands now take provider_id instead of path
#[tauri::command]
fn scan_provider(provider_id: String) -> Result<ProviderInfo, String>

#[tauri::command]
async fn list_sessions(provider_id: String) -> Result<Vec<SessionEntry>, String>

#[tauri::command]
async fn load_session(provider_id: String, path: String) -> Result<Vec<SessionMessage>, String>

// NEW
#[tauri::command]
async fn list_instructions(provider_id: String) -> Result<Vec<InstructionEntry>, String>

// Keep existing but route through provider
#[tauri::command]
async fn list_skills(provider_id: String) -> Result<Vec<SkillEntry>, String>
// ... etc for plans, hooks, commands, rules
```

#### Provider implementations:

**Claude provider** (`providers/claude.rs`):
- Direct refactor of current `scanner.rs` — same logic, wrapped in Provider trait
- Instructions: scan for CLAUDE.md files in known project paths
- All current features preserved

**Codex provider** (`providers/codex.rs`):
- Sessions: Walk `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`
  - Parse JSONL events, normalize `codex.user_prompt` → role="user", `codex.tool_result` → tool_result, etc.
  - Extract project from session metadata if available
- Instructions: Read `~/.codex/AGENTS.md` and `~/.codex/AGENTS.override.md`
- Config: Read and return `~/.codex/config.toml` as raw text
- Rules: Walk `~/.codex/rules/*.rules` files

**Cursor provider** (`providers/cursor.rs`):
- Sessions: Find `state.vscdb` files in `~/.config/Cursor/User/workspaceStorage/*/`
  - Open SQLite (read-only) via `rusqlite`
  - Query `ItemTable` for keys: `composer.composerData`, `workbench.panel.aichat.view.aichat.chatdata`
  - Parse JSON blobs and normalize tabs/bubbles into SessionEntry/SessionMessage
  - Use `workspace.json` in each hash dir to map back to project path
- Instructions: Find `.cursor/rules/*.mdc` files in known project paths and/or recent workspaces
- Config: Read `~/.config/Cursor/User/settings.json`
- New dependency: `rusqlite` crate

### Frontend Changes (TypeScript)

#### Updated types:
```typescript
type ProviderId = "claude" | "codex" | "cursor";

interface ProviderInfo {
  id: ProviderId;
  name: string;
  home_path: string;
  capabilities: ProviderCapabilities;
}

interface ProviderCapabilities {
  has_sessions: boolean;
  has_instructions: boolean;
  has_config: boolean;
  has_skills: boolean;
  has_plans: boolean;
  has_hooks: boolean;
  has_commands: boolean;
  has_rules: boolean;
}

interface InstructionEntry {
  name: string;
  path: string;
  content: string;
  scope: string;
  description: string | null;
  frontmatter: Record<string, string>;
}

interface RuleEntry {
  name: string;
  path: string;
  content: string;
  description: string | null;
}
```

#### UI changes:

1. **Provider selector** in top bar (replaces or augments FolderSelector):
   - Dropdown showing detected providers with icons: Claude Code, Codex CLI, Cursor
   - Selected provider determines which tabs appear
   - Provider icon/branding shown

2. **Dynamic tabs** based on `capabilities`:
   - Sessions tab — shown for all 3 providers
   - Instructions tab (NEW) — shown for all 3 (CLAUDE.md / AGENTS.md / .cursor rules)
   - Skills tab — Claude only
   - Plans tab — Claude only
   - Hooks tab — Claude only
   - Commands tab — Claude only
   - Rules tab — Codex only
   - Config tab (NEW) — shown for all 3 (raw config viewer)

3. **New InstructionsTab component**:
   - List of instruction files with scope badges (global/project)
   - MarkdownViewer for content (reuses existing component)
   - Works for all 3 providers

4. **SessionsTab** — already provider-agnostic since data is normalized to SessionEntry/SessionMessage

5. **App title/branding**: Change from "Claude Code Viewer" → "Code Assistant Viewer" or similar, with subtitle showing active provider

### New Dependencies

- `rusqlite` (Rust crate) — for reading Cursor's SQLite databases
- `toml` (Rust crate) — for parsing Codex config.toml (optional; could just display raw text)

### Migration Strategy

This can be done incrementally:

**Phase 1: Refactor** (no new features)
- Extract scanner.rs → providers/claude.rs
- Introduce Provider trait with Claude as only implementation
- Update Tauri commands to route through provider
- No UI changes yet — existing behavior preserved

**Phase 2: Add Codex CLI support**
- Implement providers/codex.rs
- Add provider discovery and selector to UI
- Add Instructions tab
- Dynamic tab visibility

**Phase 3: Add Cursor support**
- Add rusqlite dependency
- Implement providers/cursor.rs (SQLite reading)
- Handle workspace → project path mapping

**Phase 4: Polish**
- Provider icons/branding
- Config viewer tab
- Rename app title
- Handle edge cases (missing providers, permissions, etc.)

### Risk Areas

1. **Cursor SQLite format changes frequently** — version-dependent keys, legacy vs new format
2. **Codex session JSONL schema** — not formally documented, may evolve
3. **Cross-platform paths** — Cursor stores data in different locations per OS (Linux vs macOS vs Windows)
4. **rusqlite bundling** — adds native dependency complexity to Tauri build
5. **No Cursor/Codex on this machine** — can't test against real data during development here
