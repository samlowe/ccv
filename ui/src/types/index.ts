export type ProviderId = "claude" | "codex" | "cursor" | "gemini" | "opencode" | "stratacode";

export interface ProviderInfo {
  id: ProviderId;
  name: string;
  home_path: string;
  capabilities: ProviderCapabilities;
}

export interface ProviderCapabilities {
  has_sessions: boolean;
  has_instructions: boolean;
  has_config: boolean;
  has_skills: boolean;
  has_plans: boolean;
  has_hooks: boolean;
  has_commands: boolean;
  has_rules: boolean;
  has_memories: boolean;
  has_session_search: boolean;
}

export interface SessionEntry {
  id: string;
  path: string;
  project: string;
  timestamp: string | null;
  first_message: string | null;
  message_count: number;
  size_bytes: number;
}

export interface SessionMessage {
  role: string;
  content: string;
  timestamp: string | null;
  message_type: string;
  tool_use: ToolUseInfo | null;
  tool_result: string | null;
}

export interface ToolUseInfo {
  name: string;
  input_preview: string;
}

export interface InstructionEntry {
  name: string;
  path: string;
  project: string;
  content: string;
  scope: string;
  description: string | null;
  frontmatter: Record<string, string>;
}

export interface SkillEntry {
  name: string;
  path: string;
  project: string;
  description: string | null;
  content: string;
  frontmatter: Record<string, string>;
}

export interface SkillFileEntry {
  name: string;
  path: string;
  content: string;
  is_main: boolean;
}

export interface PlanEntry {
  name: string;
  path: string;
  project: string;
  content: string;
  modified: string | null;
}

export interface ConfigEntry {
  name: string;
  path: string;
  project: string;
  content: string;
  language: string;
}

export interface HookConfig {
  event: string;
  matcher: string;
  hook_type: string;
  command: string;
  source: string;
}

export interface CommandEntry {
  name: string;
  path: string;
  project: string;
  content: string;
  description: string | null;
}

export interface RuleEntry {
  name: string;
  path: string;
  content: string;
  description: string | null;
}

export interface MemoryEntry {
  name: string;
  path: string;
  project: string;
  content: string;
  modified: string | null;
  description: string | null;
  frontmatter: Record<string, string>;
}

export interface ContentSearchResult {
  session_id: string;
  match_count: number;
  snippet: string | null;
}

export type TabType =
  | "sessions"
  | "instructions"
  | "skills"
  | "plans"
  | "hooks"
  | "commands"
  | "rules"
  | "memories"
  | "config";

export type ThemeName =
  | "github-light"
  | "github-dark"
  | "vs-code-light"
  | "vs-code-dark"
  | "monokai"
  | "tokyo-night"
  | "seti-black";

export interface AppState {
  theme: ThemeName;
  zoom: number;
  providerId: ProviderId;
  activeTab: TabType;
}
