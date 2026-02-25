mod scanner;

use scanner::{
    ClaudeFolder, CommandEntry, ContentSearchResult, HookConfig, PlanEntry, SessionEntry,
    SessionMessage, SkillEntry,
};
use std::path::PathBuf;
use tauri::async_runtime;

#[tauri::command]
fn get_home_claude_path() -> Result<String, String> {
    let home = dirs::home_dir().ok_or("Cannot find home directory")?;
    let claude_path = home.join(".claude");
    Ok(claude_path.to_string_lossy().to_string())
}

#[tauri::command]
fn scan_claude_folder(path: String) -> Result<ClaudeFolder, String> {
    let path = PathBuf::from(&path);
    if !path.exists() {
        return Err(format!("Path does not exist: {}", path.display()));
    }
    scanner::scan_claude_folder(&path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_sessions(path: String) -> Result<Vec<SessionEntry>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::list_sessions(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_session(path: String) -> Result<Vec<SessionMessage>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::load_session(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_skills(path: String) -> Result<Vec<SkillEntry>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::list_skills(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn read_file_content(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to read {}: {}", path, e))
}

#[tauri::command]
async fn list_plans(path: String) -> Result<Vec<PlanEntry>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::list_plans(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_hooks(path: String) -> Result<Vec<HookConfig>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::list_hooks(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_commands(path: String) -> Result<Vec<CommandEntry>, String> {
    let path = PathBuf::from(&path);
    async_runtime::spawn_blocking(move || scanner::list_commands(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn search_sessions(path: String, query: String) -> Result<Vec<ContentSearchResult>, String> {
    let path = PathBuf::from(&path);
    scanner::search_sessions(&path, &query).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            get_home_claude_path,
            scan_claude_folder,
            list_sessions,
            load_session,
            list_skills,
            read_file_content,
            list_plans,
            list_hooks,
            list_commands,
            search_sessions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
