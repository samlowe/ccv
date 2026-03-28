mod providers;

use providers::{
    CommandEntry, ContentSearchResult, HookConfig, InstructionEntry, MemoryEntry, PlanEntry,
    ProviderInfo, RuleEntry, SessionEntry, SessionMessage, SkillEntry, SkillFileEntry,
};
use tauri::async_runtime;

// --- Provider-aware commands ---

#[tauri::command]
fn discover_providers() -> Result<Vec<ProviderInfo>, String> {
    Ok(providers::discover_providers())
}

#[tauri::command]
fn scan_provider(provider_id: String) -> Result<ProviderInfo, String> {
    let provider = providers::get_provider(&provider_id)?;
    Ok(provider.info())
}

#[tauri::command]
async fn list_sessions(provider_id: String) -> Result<Vec<SessionEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_sessions().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_session(provider_id: String, path: String) -> Result<Vec<SessionMessage>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.load_session(&path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_instructions(provider_id: String) -> Result<Vec<InstructionEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_instructions().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_skills(provider_id: String) -> Result<Vec<SkillEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_skills().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_plans(provider_id: String) -> Result<Vec<PlanEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_plans().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_hooks(provider_id: String) -> Result<Vec<HookConfig>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_hooks().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_commands(provider_id: String) -> Result<Vec<CommandEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_commands().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_memories(provider_id: String) -> Result<Vec<MemoryEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_memories().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_rules(provider_id: String) -> Result<Vec<RuleEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_rules().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn read_config(provider_id: String) -> Result<String, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.read_config().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_configs(provider_id: String) -> Result<Vec<providers::ConfigEntry>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.list_configs().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_skill_files(skill_path: String) -> Result<Vec<SkillFileEntry>, String> {
    providers::list_skill_files(&skill_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| format!("Failed to open {}: {}", path, e))
}

#[tauri::command]
fn read_file_content(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to read {}: {}", path, e))
}

#[tauri::command]
async fn search_sessions(
    provider_id: String,
    query: String,
) -> Result<Vec<ContentSearchResult>, String> {
    async_runtime::spawn_blocking(move || {
        let provider = providers::get_provider(&provider_id)?;
        provider.search_sessions(&query).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            discover_providers,
            scan_provider,
            list_sessions,
            load_session,
            list_instructions,
            list_skills,
            list_skill_files,
            open_path,
            read_file_content,
            list_plans,
            list_hooks,
            list_commands,
            list_rules,
            list_memories,
            read_config,
            list_configs,
            search_sessions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
