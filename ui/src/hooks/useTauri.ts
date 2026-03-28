import { invoke } from "@tauri-apps/api/core";
import type {
  ProviderInfo,
  SessionEntry,
  SessionMessage,
  InstructionEntry,
  ContentSearchResult,
  SkillEntry,
  SkillFileEntry,
  PlanEntry,
  HookConfig,
  CommandEntry,
  RuleEntry,
  MemoryEntry,
  ConfigEntry,
} from "../types";

export async function discoverProviders(): Promise<ProviderInfo[]> {
  return invoke<ProviderInfo[]>("discover_providers");
}

export async function scanProvider(providerId: string): Promise<ProviderInfo> {
  return invoke<ProviderInfo>("scan_provider", { providerId });
}

export async function listSessions(providerId: string): Promise<SessionEntry[]> {
  return invoke<SessionEntry[]>("list_sessions", { providerId });
}

export async function loadSession(providerId: string, path: string): Promise<SessionMessage[]> {
  return invoke<SessionMessage[]>("load_session", { providerId, path });
}

export async function listInstructions(providerId: string): Promise<InstructionEntry[]> {
  return invoke<InstructionEntry[]>("list_instructions", { providerId });
}

export async function searchSessions(
  providerId: string,
  query: string
): Promise<ContentSearchResult[]> {
  return invoke<ContentSearchResult[]>("search_sessions", { providerId, query });
}

export async function listSkills(providerId: string): Promise<SkillEntry[]> {
  return invoke<SkillEntry[]>("list_skills", { providerId });
}

export async function listSkillFiles(skillPath: string): Promise<SkillFileEntry[]> {
  return invoke<SkillFileEntry[]>("list_skill_files", { skillPath });
}

export async function readFileContent(path: string): Promise<string> {
  return invoke<string>("read_file_content", { path });
}

export async function listPlans(providerId: string): Promise<PlanEntry[]> {
  return invoke<PlanEntry[]>("list_plans", { providerId });
}

export async function listHooks(providerId: string): Promise<HookConfig[]> {
  return invoke<HookConfig[]>("list_hooks", { providerId });
}

export async function listCommands(providerId: string): Promise<CommandEntry[]> {
  return invoke<CommandEntry[]>("list_commands", { providerId });
}

export async function listRules(providerId: string): Promise<RuleEntry[]> {
  return invoke<RuleEntry[]>("list_rules", { providerId });
}

export async function listMemories(providerId: string): Promise<MemoryEntry[]> {
  return invoke<MemoryEntry[]>("list_memories", { providerId });
}

export async function readConfig(providerId: string): Promise<string> {
  return invoke<string>("read_config", { providerId });
}

export async function listConfigs(providerId: string): Promise<ConfigEntry[]> {
  return invoke<ConfigEntry[]>("list_configs", { providerId });
}
