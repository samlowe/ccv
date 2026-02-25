export interface ClaudeFolder {
  path: string;
  has_sessions: boolean;
  has_skills: boolean;
  has_plans: boolean;
  has_hooks: boolean;
  has_commands: boolean;
  has_settings: boolean;
  settings_path: string | null;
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

export interface SkillEntry {
  name: string;
  path: string;
  description: string | null;
  content: string;
  frontmatter: Record<string, string>;
}

export interface PlanEntry {
  name: string;
  path: string;
  content: string;
  modified: string | null;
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
  content: string;
  description: string | null;
}

export interface ContentSearchResult {
  session_id: string;
  match_count: number;
  snippet: string | null;
}

export type TabType = "sessions" | "skills" | "plans" | "hooks" | "commands";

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
  claudePath: string;
  activeTab: TabType;
}
