pub mod claude;
pub mod codex;
pub mod cursor;
pub mod gemini;
pub mod opencode;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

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
    pub content: String,
    pub scope: String,
    pub description: Option<String>,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillEntry {
    pub name: String,
    pub path: String,
    pub description: Option<String>,
    pub content: String,
    pub frontmatter: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlanEntry {
    pub name: String,
    pub path: String,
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
pub struct CommandEntry {
    pub name: String,
    pub path: String,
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

// --- Provider trait ---

pub trait Provider: Send + Sync {
    fn info(&self) -> ProviderInfo;

    fn list_sessions(&self) -> Result<Vec<SessionEntry>, Box<dyn std::error::Error>>;
    fn load_session(&self, path: &str) -> Result<Vec<SessionMessage>, Box<dyn std::error::Error>>;
    fn list_instructions(&self) -> Result<Vec<InstructionEntry>, Box<dyn std::error::Error>>;
    fn read_config(&self) -> Result<String, Box<dyn std::error::Error>>;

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
}

// --- Provider discovery ---

pub fn discover_providers() -> Vec<ProviderInfo> {
    let mut providers = Vec::new();

    if let Some(home) = dirs::home_dir() {
        // Claude Code: ~/.claude
        let claude_path = home.join(".claude");
        if claude_path.exists() {
            let provider = claude::ClaudeProvider::new(claude_path);
            providers.push(provider.info());
        }

        // Codex CLI: ~/.codex (or $CODEX_HOME)
        let codex_path = std::env::var("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".codex"));
        if codex_path.exists() {
            let provider = codex::CodexProvider::new(codex_path);
            providers.push(provider.info());
        }

        // Cursor: platform-dependent
        let cursor_data_path = get_cursor_data_path(&home);
        if let Some(ref cursor_path) = cursor_data_path {
            if cursor_path.exists() {
                let provider = cursor::CursorProvider::new(cursor_path.clone());
                providers.push(provider.info());
            }
        }

        // Gemini CLI: ~/.gemini (or $GEMINI_CLI_HOME/.gemini)
        let gemini_base = std::env::var("GEMINI_CLI_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.clone());
        let gemini_path = gemini_base.join(".gemini");
        if gemini_path.exists() {
            let provider = gemini::GeminiProvider::new(gemini_path);
            providers.push(provider.info());
        }

        // OpenCode: ~/.local/share/opencode (data) + ~/.config/opencode (config)
        let opencode_data_path = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".local/share"))
            .join("opencode");
        let opencode_config_path = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".config"))
            .join("opencode");
        if opencode_data_path.exists() || opencode_config_path.exists() {
            let provider =
                opencode::OpenCodeProvider::new(opencode_data_path, opencode_config_path);
            providers.push(provider.info());
        }
    }

    providers
}

pub fn get_provider(id: &str) -> Result<Box<dyn Provider>, String> {
    let home = dirs::home_dir().ok_or("Cannot find home directory")?;

    match id {
        "claude" => {
            let path = home.join(".claude");
            if path.exists() {
                Ok(Box::new(claude::ClaudeProvider::new(path)))
            } else {
                Err("Claude Code directory not found".to_string())
            }
        }
        "codex" => {
            let path = std::env::var("CODEX_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".codex"));
            if path.exists() {
                Ok(Box::new(codex::CodexProvider::new(path)))
            } else {
                Err("Codex CLI directory not found".to_string())
            }
        }
        "cursor" => {
            let path = get_cursor_data_path(&home)
                .ok_or("Cursor data path not found for this platform")?;
            if path.exists() {
                Ok(Box::new(cursor::CursorProvider::new(path)))
            } else {
                Err("Cursor data directory not found".to_string())
            }
        }
        "gemini" => {
            let gemini_base = std::env::var("GEMINI_CLI_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.clone());
            let path = gemini_base.join(".gemini");
            if path.exists() {
                Ok(Box::new(gemini::GeminiProvider::new(path)))
            } else {
                Err("Gemini CLI directory not found".to_string())
            }
        }
        "opencode" => {
            let data_path = std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".local/share"))
                .join("opencode");
            let config_path = std::env::var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home.join(".config"))
                .join("opencode");
            if data_path.exists() || config_path.exists() {
                Ok(Box::new(opencode::OpenCodeProvider::new(
                    data_path,
                    config_path,
                )))
            } else {
                Err("OpenCode data directory not found".to_string())
            }
        }
        _ => Err(format!("Unknown provider: {}", id)),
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
