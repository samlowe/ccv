import { invoke } from "@tauri-apps/api/core";
import type {
  ClaudeFolder,
  SessionEntry,
  SessionMessage,
  ContentSearchResult,
  SkillEntry,
  PlanEntry,
  HookConfig,
  CommandEntry,
} from "../types";

export async function getHomeClaudePath(): Promise<string> {
  return invoke<string>("get_home_claude_path");
}

export async function scanClaudeFolder(path: string): Promise<ClaudeFolder> {
  return invoke<ClaudeFolder>("scan_claude_folder", { path });
}

export async function listSessions(path: string): Promise<SessionEntry[]> {
  return invoke<SessionEntry[]>("list_sessions", { path });
}

export async function loadSession(path: string): Promise<SessionMessage[]> {
  return invoke<SessionMessage[]>("load_session", { path });
}

export async function searchSessions(
  path: string,
  query: string,
): Promise<ContentSearchResult[]> {
  return invoke<ContentSearchResult[]>("search_sessions", { path, query });
}

export async function listSkills(path: string): Promise<SkillEntry[]> {
  return invoke<SkillEntry[]>("list_skills", { path });
}

export async function readFileContent(path: string): Promise<string> {
  return invoke<string>("read_file_content", { path });
}

export async function listPlans(path: string): Promise<PlanEntry[]> {
  return invoke<PlanEntry[]>("list_plans", { path });
}

export async function listHooks(path: string): Promise<HookConfig[]> {
  return invoke<HookConfig[]>("list_hooks", { path });
}

export async function listCommands(path: string): Promise<CommandEntry[]> {
  return invoke<CommandEntry[]>("list_commands", { path });
}
