mod archive;

use log::{error, info, warn};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, Emitter};

struct WatcherState {
    watcher: std::sync::Mutex<Option<notify::RecommendedWatcher>>,
    mute_until: Arc<AtomicU64>,
}

fn mute_watcher(state: &tauri::State<'_, WatcherState>) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    state.mute_until.store(now + 1500, Ordering::SeqCst);
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ThemeSegment {
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub opacity: Option<u8>,
    #[serde(default)]
    pub blur: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default)]
    pub box_shadow: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ThemeConfig {
    pub mode: String,
    #[serde(default = "default_atmosphere")]
    pub atmosphere: String,
    #[serde(default = "default_accent")]
    pub accent_hex: String,
    #[serde(default = "default_font_mods")]
    pub font_family_mods: String,
    #[serde(default)]
    pub is_compact: bool,
    #[serde(default)]
    pub hero_banner_path: Option<String>,
    #[serde(default)]
    pub sidebar_image: Option<String>,
    #[serde(default)]
    pub surface_opacity: Option<u8>,
    #[serde(default)]
    pub backdrop_blur: Option<String>,
    #[serde(default)]
    pub ui_rounding: Option<String>,
    #[serde(default)]
    pub border_thickness: Option<String>,
    #[serde(default)]
    pub neon_intensity: Option<String>,
    #[serde(default)]
    pub group_background_style: Option<String>,
    
    // Modular Theme Segments
    #[serde(default)]
    pub sidebar: Option<ThemeSegment>,
    #[serde(default)]
    pub header: Option<ThemeSegment>,
    #[serde(default)]
    pub footer: Option<ThemeSegment>,
    #[serde(default)]
    pub canvas: Option<ThemeSegment>,
    #[serde(default)]
    pub drawer: Option<ThemeSegment>,
}

fn default_atmosphere() -> String { "graphite".to_string() }
fn default_accent() -> String { "#76B900".to_string() }
fn default_font_mods() -> String { "\"Cascadia Code\", \"Consolas\", monospace".to_string() }

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            mode: "dark".to_string(),
            atmosphere: default_atmosphere(),
            accent_hex: default_accent(),
            font_family_mods: default_font_mods(),
            is_compact: true,
            hero_banner_path: None,
            sidebar_image: None,
            surface_opacity: None,
            backdrop_blur: None,
            ui_rounding: None,
            border_thickness: None,
            neon_intensity: None,
            group_background_style: None,
            sidebar: None,
            header: None,
            footer: None,
            canvas: None,
            drawer: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub target_game_path: String,
    pub active_tab: String,
    pub show_conflict_summary: bool,
    #[serde(default)]
    pub window_width: Option<f64>,
    #[serde(default)]
    pub window_height: Option<f64>,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default)]
    pub recent_days_threshold: Option<u32>,
    #[serde(default)]
    pub new_mods_hours: Option<u32>,
    #[serde(default)]
    pub show_new_mods: Option<bool>,
    #[serde(default)]
    pub custom_text_editor_path: Option<String>,
    #[serde(default)]
    pub custom_photo_path: Option<String>,
    #[serde(default)]
    pub custom_launch_path: Option<String>,
    #[serde(default)]
    pub enable_organizer_view: Option<bool>,
    #[serde(default)]
    pub show_category_labels_in_load_order: Option<bool>,
    #[serde(default)]
    pub organizer_columns: Option<String>,
    #[serde(default)]
    pub nexus_api_key: Option<String>,
    pub theme: ThemeConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            target_game_path: "".to_string(),
            active_tab: "archive".to_string(),
            show_conflict_summary: true,
            window_width: Some(1600.0),
            window_height: Some(1000.0),
            window_x: None,
            window_y: None,
            recent_days_threshold: Some(30),
            new_mods_hours: Some(6),
            show_new_mods: Some(false),
            custom_text_editor_path: None,
            custom_photo_path: None,
            custom_launch_path: None,
            enable_organizer_view: Some(false),
            show_category_labels_in_load_order: Some(true),
            organizer_columns: Some("auto".to_string()),
            nexus_api_key: None,
            theme: ThemeConfig::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MultiLinkMember {
    pub mod_type: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MultiLinkCluster {
    pub id: String,
    pub name: String,
    pub members: Vec<MultiLinkMember>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NexusLink {
    pub nexus_id: String,
    pub baseline_timestamp: u64,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ModCheckRequest {
    pub mod_name: String,
    pub nexus_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ModUpdateStatus {
    pub is_update_available: bool,
    pub nexus_timestamp: u64,
    pub local_anchor_timestamp: u64,
    pub anchor_path: String,
}

fn get_app_config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("r4-mod-toolbox").join("config.json")
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile).join("AppData").join("Roaming").join("r4-mod-toolbox").join("config.json")
    } else {
        PathBuf::from("config.json")
    }
}

fn get_ledger_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("r4-mod-toolbox").join("mod_history.json")
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile).join("AppData").join("Roaming").join("r4-mod-toolbox").join("mod_history.json")
    } else {
        PathBuf::from("mod_history.json")
    }
}

fn get_notes_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("r4-mod-toolbox").join("r4_notes.json")
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile).join("AppData").join("Roaming").join("r4-mod-toolbox").join("r4_notes.json")
    } else {
        PathBuf::from("r4_notes.json")
    }
}

fn get_multilinks_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("r4-mod-toolbox").join("r4_multilinks.json")
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile).join("AppData").join("Roaming").join("r4-mod-toolbox").join("r4_multilinks.json")
    } else {
        PathBuf::from("r4_multilinks.json")
    }
}

fn get_nexus_links_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("r4-mod-toolbox").join("r4_nexus_links.json")
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile).join("AppData").join("Roaming").join("r4-mod-toolbox").join("r4_nexus_links.json")
    } else {
        PathBuf::from("r4_nexus_links.json")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LedgerEntry {
    pub name: String,
    pub mod_type: String,
    pub path: String,
    pub first_seen: u64,
    #[serde(default)]
    pub os_created: u64,
    #[serde(default)]
    pub os_modified: u64,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub extension: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScanResult {
    pub is_valid_game_path: bool,
    pub game_version: String,
    pub archive_active: usize,
    pub archive_total: usize,
    pub cet_active: usize,
    pub cet_total: usize,
    pub red4ext_active: usize,
    pub red4ext_total: usize,
    pub redscript_active: usize,
    pub redscript_total: usize,
    pub r6tweaks_active: usize,
    pub r6tweaks_total: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CetPluginItem {
    pub name: String,
    pub path: String,
    pub has_init: bool,
    pub size_bytes: u64,
    pub file_count: usize,
    pub enabled: bool,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub created_at_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Red4extPluginItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub enabled: bool,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub created_at_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RedScriptItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub enabled: bool,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub created_at_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct R6TweaksItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub enabled: bool,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub created_at_ms: Option<u64>,
}

fn calculate_dir_size(path: &Path) -> u64 {
    let mut total: u64 = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += calculate_dir_size(&p);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

fn count_all_files(path: &Path) -> usize {
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                count += count_all_files(&p);
            } else {
                count += 1;
            }
        }
    }
    count
}

fn prune_logs(app: &tauri::App) {
    if let Ok(log_dir) = app.path().app_log_dir() {
        if let Ok(entries) = std::fs::read_dir(&log_dir) {
            let mut logs = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().map_or(false, |ext| ext == "log") {
                    if let Ok(meta) = entry.metadata() {
                        if let Ok(modified) = meta.modified() {
                            logs.push((path, modified));
                        }
                    }
                }
            }
            logs.sort_by(|a, b| b.1.cmp(&a.1));
            for (path, _) in logs.into_iter().skip(5) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[tauri::command]
fn load_app_config() -> Result<AppConfig, String> {
    let path = get_app_config_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(config) = serde_json::from_str::<AppConfig>(&content) {
                return Ok(config);
            }
        }
    }
    Ok(AppConfig::default())
}

#[tauri::command]
fn save_app_config(config: AppConfig) -> Result<(), String> {
    let path = get_app_config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let serialized = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(&path, serialized).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_notes_config() -> Result<std::collections::HashMap<String, String>, String> {
    let path = get_notes_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(notes) = serde_json::from_str(&content) {
                return Ok(notes);
            }
        }
    }
    Ok(std::collections::HashMap::new())
}

#[tauri::command]
fn save_notes_config(notes: std::collections::HashMap<String, String>) -> Result<(), String> {
    let path = get_notes_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let serialized = serde_json::to_string_pretty(&notes).map_err(|e| e.to_string())?;
    fs::write(&path, serialized).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_multilinks_config() -> Result<Vec<MultiLinkCluster>, String> {
    let path = get_multilinks_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(clusters) = serde_json::from_str(&content) {
                return Ok(clusters);
            }
        }
    }
    Ok(Vec::new())
}

#[tauri::command]
fn save_multilinks_config(clusters: Vec<MultiLinkCluster>) -> Result<(), String> {
    let path = get_multilinks_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let serialized = serde_json::to_string_pretty(&clusters).map_err(|e| e.to_string())?;
    fs::write(&path, serialized).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_nexus_links() -> Result<std::collections::HashMap<String, NexusLink>, String> {
    let path = get_nexus_links_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(links) = serde_json::from_str(&content) {
                return Ok(links);
            }
        }
    }
    Ok(std::collections::HashMap::new())
}

#[tauri::command]
fn save_nexus_links(links: std::collections::HashMap<String, NexusLink>) -> Result<(), String> {
    let path = get_nexus_links_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let serialized = serde_json::to_string_pretty(&links).map_err(|e| e.to_string())?;
    fs::write(&path, serialized).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Deserialize)]
struct NexusModResponse {
    updated_timestamp: u64,
}

#[tauri::command]
async fn check_nexus_updates(api_key: String, mod_ids: Vec<String>) -> Result<std::collections::HashMap<String, u64>, String> {
    let client = reqwest::Client::new();
    let mut results = std::collections::HashMap::new();

    for id in mod_ids {
        let url = format!("https://api.nexusmods.com/v1/games/cyberpunk2077/mods/{}.json", id);
        let res = client.get(&url)
            .header("apikey", &api_key)
            .header("User-Agent", "R4-Mod-Manager/0.46.0")
            .header("accept", "application/json")
            .send()
            .await;

        match res {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    match response.json::<NexusModResponse>().await {
                        Ok(data) => {
                            results.insert(id, data.updated_timestamp);
                        }
                        Err(e) => {
                            warn!("Failed to parse Nexus JSON response for mod {}: {}", id, e);
                        }
                    }
                } else {
                    error!("Nexus API returned error status for mod {}: HTTP {}", id, status);
                }
            }
            Err(e) => {
                error!("Network request to Nexus API failed for mod {}: {}", id, e);
            }
        }
    }
    Ok(results)
}

fn resolve_anchor(game_path: &Path, mod_name: &str) -> Option<PathBuf> {
    // 1. Archive
    let archive_path = game_path.join("archive").join("pc").join("mod").join(mod_name);
    if archive_path.exists() && archive_path.is_file() {
        return Some(archive_path);
    }
    // 2. CET
    let cet_dir = game_path.join("bin").join("x64").join("plugins").join("cyber_engine_tweaks").join("mods").join(mod_name);
    if cet_dir.exists() && cet_dir.is_dir() {
        let init_lua = cet_dir.join("init.lua");
        if init_lua.exists() { return Some(init_lua); }
        return Some(cet_dir); // fallback
    }
    // 3. RED4ext
    let r4e_path = game_path.join("red4ext").join("plugins").join(mod_name);
    if r4e_path.exists() {
        if r4e_path.is_file() { return Some(r4e_path); }
        if let Ok(entries) = fs::read_dir(&r4e_path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && p.extension().map_or(false, |e| e == "dll") {
                    return Some(p);
                }
            }
        }
        return Some(r4e_path); // fallback
    }
    // 4. Redscript
    let rs_path = game_path.join("r6").join("scripts").join(mod_name);
    if rs_path.exists() {
        if rs_path.is_file() { return Some(rs_path); }
        if let Ok(entries) = fs::read_dir(&rs_path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && p.extension().map_or(false, |e| e == "reds") {
                    return Some(p);
                }
            }
        }
        return Some(rs_path); // fallback
    }
    // 5. R6Tweaks
    let tw_path = game_path.join("r6").join("tweaks").join(mod_name);
    if tw_path.exists() {
        if tw_path.is_file() { return Some(tw_path); }
        if let Ok(entries) = fs::read_dir(&tw_path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && (p.extension().map_or(false, |e| e == "yaml" || e == "tweak")) {
                    return Some(p);
                }
            }
        }
        return Some(tw_path); // fallback
    }
    None
}

fn get_anchor_timestamp_secs(path: &Path) -> u64 {
    let mut c = 0;
    let mut m = 0;
    if let Ok(meta) = fs::metadata(path) {
        if let Ok(created) = meta.created() {
            c = created.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        }
        if let Ok(modified) = meta.modified() {
            m = modified.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        }
    }
    c.max(m)
}

#[tauri::command]
fn get_local_anchor_timestamps(game_path: String, mod_names: Vec<String>) -> Result<std::collections::HashMap<String, u64>, String> {
    let mut results = std::collections::HashMap::new();
    let root = PathBuf::from(&game_path);
    for name in mod_names {
        let ts = match resolve_anchor(&root, &name) {
            Some(p) => get_anchor_timestamp_secs(&p),
            None => 0,
        };
        results.insert(name, ts);
    }
    Ok(results)
}

#[tauri::command]
async fn triage_mod_updates(
    game_path: String,
    api_key: String,
    mods: Vec<ModCheckRequest>
) -> Result<std::collections::HashMap<String, ModUpdateStatus>, String> {
    let client = reqwest::Client::new();
    let mut results = std::collections::HashMap::new();
    let root = PathBuf::from(&game_path);

    for req in mods {
        // 1. Resolve Anchor
        let anchor_path_buf = resolve_anchor(&root, &req.mod_name);
        let (local_anchor_timestamp, anchor_path_str) = match anchor_path_buf {
            Some(p) => (get_anchor_timestamp_secs(&p), p.to_string_lossy().to_string()),
            None => (0, String::new()),
        };

        // 2. Fetch Nexus Timestamp
        let url = format!("https://api.nexusmods.com/v1/games/cyberpunk2077/mods/{}.json", req.nexus_id);
        let mut nexus_timestamp = 0;
        
        let res = client.get(&url)
            .header("apikey", &api_key)
            .header("User-Agent", "R4-Mod-Manager/0.46.0")
            .header("accept", "application/json")
            .send()
            .await;

        match res {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    if let Ok(data) = response.json::<NexusModResponse>().await {
                        nexus_timestamp = data.updated_timestamp;
                    }
                } else {
                    error!("Nexus API returned error status for mod {}: HTTP {}", req.nexus_id, status);
                }
            }
            Err(e) => {
                error!("Network request to Nexus API failed for mod {}: {}", req.nexus_id, e);
            }
        }

        // 3. Compare
        let is_update_available = nexus_timestamp > local_anchor_timestamp && local_anchor_timestamp > 0;

        results.insert(req.mod_name, ModUpdateStatus {
            is_update_available,
            nexus_timestamp,
            local_anchor_timestamp,
            anchor_path: anchor_path_str,
        });
    }

    Ok(results)
}

fn resolve_game_root(candidate: &Path) -> Option<PathBuf> {
    if candidate.join("bin").join("x64").join("Cyberpunk2077.exe").exists() {
        return Some(candidate.to_path_buf());
    }
    if candidate.join("Cyberpunk2077.exe").exists() {
        if let Some(parent) = candidate.parent() {
            if let Some(grandparent) = parent.parent() {
                if grandparent.join("bin").join("x64").join("Cyberpunk2077.exe").exists() {
                    return Some(grandparent.to_path_buf());
                }
            }
        }
    }
    if candidate.join("x64").join("Cyberpunk2077.exe").exists() {
        if let Some(parent) = candidate.parent() {
            if parent.join("bin").join("x64").join("Cyberpunk2077.exe").exists() {
                return Some(parent.to_path_buf());
            }
        }
    }
    None
}

#[tauri::command]
fn validate_and_resolve_game_path(candidate_path: String) -> Result<Option<String>, String> {
    let trimmed = candidate_path.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(trimmed);
    let resolved = resolve_game_root(&path).map(|p| p.to_string_lossy().to_string());
    Ok(resolved)
}

fn get_os_timestamps(path: &str) -> (u64, u64) {
    let mut c = 0;
    let mut m = 0;
    if let Ok(meta) = fs::metadata(path) {
        if let Ok(created) = meta.created() {
            c = created.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        }
        if let Ok(modified) = meta.modified() {
            m = modified.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        }
    }
    (c, m)
}

fn update_ledger(game_path: &str) {
    let mut current_mods: Vec<LedgerEntry> = Vec::new();

    if let Ok(report) = archive::scan_archives(game_path) {
        for item in report.archives {
            if !item.is_delimiter {
                let (c, m) = get_os_timestamps(&item.path);
                current_mods.push(LedgerEntry {
                    name: item.file_name.clone(),
                    mod_type: "archive".to_string(),
                    path: item.path.clone(),
                    first_seen: 0,
                    os_created: c,
                    os_modified: m,
                    enabled: item.enabled,
                });
                for xl in item.associated_xls {
                    let (xc, xm) = get_os_timestamps(&xl.path);
                    current_mods.push(LedgerEntry {
                        name: xl.file_name,
                        mod_type: "archive".to_string(),
                        path: xl.path,
                        first_seen: 0,
                        os_created: xc,
                        os_modified: xm,
                        enabled: xl.enabled,
                    });
                }
            }
        }
        for xl in report.unassociated_xl {
            let (xc, xm) = get_os_timestamps(&xl.path);
            current_mods.push(LedgerEntry {
                name: xl.file_name,
                mod_type: "archive".to_string(),
                path: xl.path,
                first_seen: 0,
                os_created: xc,
                os_modified: xm,
                enabled: xl.enabled,
            });
        }
    }

    if let Ok(cet_list) = get_cet_details(game_path.to_string()) {
        for item in cet_list {
            let (c, m) = get_os_timestamps(&item.path);
            current_mods.push(LedgerEntry {
                name: item.name,
                mod_type: "cet".to_string(),
                path: item.path,
                first_seen: 0,
                os_created: c,
                os_modified: m,
                enabled: item.enabled,
            });
        }
    }

    if let Ok(r4e_list) = get_red4ext_details(game_path.to_string()) {
        for item in r4e_list {
            let (c, m) = get_os_timestamps(&item.path);
            current_mods.push(LedgerEntry {
                name: item.name,
                mod_type: "red4ext".to_string(),
                path: item.path,
                first_seen: 0,
                os_created: c,
                os_modified: m,
                enabled: item.enabled,
            });
        }
    }

    if let Ok(rs_list) = get_redscript_details(game_path.to_string()) {
        for item in rs_list {
            let (c, m) = get_os_timestamps(&item.path);
            current_mods.push(LedgerEntry {
                name: item.name,
                mod_type: "redscript".to_string(),
                path: item.path,
                first_seen: 0,
                os_created: c,
                os_modified: m,
                enabled: item.enabled,
            });
        }
    }

    if let Ok(tw_list) = get_r6tweaks_details(game_path.to_string()) {
        for item in tw_list {
            let (c, m) = get_os_timestamps(&item.path);
            current_mods.push(LedgerEntry {
                name: item.name,
                mod_type: "r6tweaks".to_string(),
                path: item.path,
                first_seen: 0,
                os_created: c,
                os_modified: m,
                enabled: item.enabled,
            });
        }
    }

    let old_ledger = get_ledger_data();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let mut new_ledger = Vec::new();

    for mut cmod in current_mods {
        if let Some(existing) = old_ledger.iter().find(|e| e.name == cmod.name && e.mod_type == cmod.mod_type) {
            cmod.first_seen = existing.first_seen;
        } else {
            cmod.first_seen = now;
        }
        new_ledger.push(cmod);
    }

    let _ = save_ledger_data(&new_ledger);
}

#[tauri::command]
fn scan_game_directory(game_path: String) -> Result<ScanResult, String> {
    info!("Initiating full game directory scan at: {}", game_path);
    if game_path.trim().is_empty() {
        return Ok(ScanResult {
            is_valid_game_path: false,
            game_version: "2.31".to_string(),
            archive_active: 0, archive_total: 0,
            cet_active: 0, cet_total: 0,
            red4ext_active: 0, red4ext_total: 0,
            redscript_active: 0, redscript_total: 0,
            r6tweaks_active: 0, r6tweaks_total: 0,
        });
    }

    let root = PathBuf::from(&game_path);
    let exe_path = root.join("bin").join("x64").join("Cyberpunk2077.exe");
    let is_valid = exe_path.exists();

    update_ledger(&game_path);

    let archive_dir = root.join("archive").join("pc").join("mod");
    let mut archive_active = 0;
    let mut archive_total = 0;
    if archive_dir.exists() {
        if let Ok(entries) = fs::read_dir(&archive_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("[CAT] ") || name.starts_with("[DIR] ") { continue; }
                if name.ends_with(".archive") {
                    archive_active += 1;
                    archive_total += 1;
                } else if name.ends_with(".archive.disabled") {
                    archive_total += 1;
                }
            }
        }
    }

    let cet_dir = root.join("bin").join("x64").join("plugins").join("cyber_engine_tweaks").join("mods");
    let cet_disabled_dir = root.join("Disabled_Mods").join("cet");
    let cet_active = if cet_dir.exists() { fs::read_dir(&cet_dir).map(|e| e.flatten().filter(|e| e.path().is_dir()).count()).unwrap_or(0) } else { 0 };
    let cet_disabled = if cet_disabled_dir.exists() { fs::read_dir(&cet_disabled_dir).map(|e| e.flatten().filter(|e| e.path().is_dir()).count()).unwrap_or(0) } else { 0 };
    let cet_total = cet_active + cet_disabled;

    let red4ext_dir = root.join("red4ext").join("plugins");
    let red4ext_disabled_dir = root.join("Disabled_Mods").join("red4ext");
    let red4ext_active = if red4ext_dir.exists() { fs::read_dir(&red4ext_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let red4ext_disabled = if red4ext_disabled_dir.exists() { fs::read_dir(&red4ext_disabled_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let red4ext_total = red4ext_active + red4ext_disabled;

    let redscript_dir = root.join("r6").join("scripts");
    let redscript_disabled_dir = root.join("Disabled_Mods").join("redscript");
    let redscript_active = if redscript_dir.exists() { fs::read_dir(&redscript_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let redscript_disabled = if redscript_disabled_dir.exists() { fs::read_dir(&redscript_disabled_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let redscript_total = redscript_active + redscript_disabled;

    let r6tweaks_dir = root.join("r6").join("tweaks");
    let r6tweaks_disabled_dir = root.join("Disabled_Mods").join("r6tweaks");
    let r6tweaks_active = if r6tweaks_dir.exists() { fs::read_dir(&r6tweaks_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let r6tweaks_disabled = if r6tweaks_disabled_dir.exists() { fs::read_dir(&r6tweaks_disabled_dir).map(|e| e.flatten().count()).unwrap_or(0) } else { 0 };
    let r6tweaks_total = r6tweaks_active + r6tweaks_disabled;

    Ok(ScanResult {
        is_valid_game_path: is_valid,
        game_version: "2.31".to_string(),
        archive_active, archive_total,
        cet_active, cet_total,
        red4ext_active, red4ext_total,
        redscript_active, redscript_total,
        r6tweaks_active, r6tweaks_total,
    })
}

#[tauri::command]
fn get_archive_details(game_path: String) -> Result<archive::ArchiveScanReport, String> {
    archive::scan_archives(&game_path)
}

#[tauri::command]
fn toggle_mod_state(state: tauri::State<'_, WatcherState>, game_path: String, mod_name: String, enable: bool) -> Result<(), String> {
    mute_watcher(&state);
    archive::toggle_mod(&game_path, &mod_name, enable)
}

#[tauri::command]
fn save_load_order(state: tauri::State<'_, WatcherState>, game_path: String, load_order: Vec<String>) -> Result<archive::ArchiveScanReport, String> {
    mute_watcher(&state);
    archive::save_modlist(&game_path, load_order)
}

#[tauri::command]
fn save_categories_config(game_path: String, config_json: String) -> Result<(), String> {
    archive::save_categories(&game_path, config_json)
}

#[tauri::command]
fn load_categories_config(game_path: String) -> Result<String, String> {
    archive::load_categories(&game_path)
}

#[tauri::command]
fn load_labels_config(game_path: String) -> Result<archive::LabelsConfig, String> {
    archive::load_labels(&game_path)
}

#[tauri::command]
fn save_labels_config(game_path: String, config: archive::LabelsConfig) -> Result<(), String> {
    archive::save_labels(&game_path, config)
}

#[tauri::command]
fn create_physical_folder(state: tauri::State<'_, WatcherState>, game_path: String, folder_name: String) -> Result<archive::ArchiveScanReport, String> {
    mute_watcher(&state);
    archive::create_physical_folder(&game_path, &folder_name)
}

#[tauri::command]
fn delete_physical_folder(state: tauri::State<'_, WatcherState>, game_path: String, folder_file_name: String) -> Result<archive::ArchiveScanReport, String> {
    mute_watcher(&state);
    archive::delete_physical_folder(&game_path, &folder_file_name)
}

#[tauri::command]
fn rename_physical_folder(state: tauri::State<'_, WatcherState>, game_path: String, old_file_name: String, new_folder_name: String) -> Result<archive::ArchiveScanReport, String> {
    mute_watcher(&state);
    archive::rename_physical_folder(&game_path, &old_file_name, &new_folder_name)
}

#[tauri::command]
fn link_xl_to_archive(game_path: String, xl_name: String, archive_name: String) -> Result<archive::ArchiveScanReport, String> {
    archive::link_xl_to_archive(&game_path, &xl_name, &archive_name)
}

#[tauri::command]
fn unlink_xl_from_archive(game_path: String, xl_name: String) -> Result<archive::ArchiveScanReport, String> {
    archive::unlink_xl_from_archive(&game_path, &xl_name)
}

fn is_valid_mod_event(event: &notify::Event) -> bool {
    use notify::EventKind;
    use notify::event::ModifyKind;

    // Ignore access events completely
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }

    for path in &event.paths {
        if let Some(ext_os) = path.extension() {
            let ext = ext_os.to_string_lossy().to_lowercase();
            let valid_exts = [
                "archive", "disabled", "xl", "tweak", "yaml", 
                "lua", "reds", "dll", "txt"
            ];
            
            if valid_exts.contains(&ext.as_str()) {
                // Exclude R4 state files explicitly
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    let ignored_names = [
                        "r4_loadorder.txt", "modlist.txt", "r4_labels.json", 
                        "modcategories.json", "modxl_associations.json", 
                        "mod_history.json", "r4_notes.json", "config.json",
                        "r4_multilinks.json", "r4_nexus_links.json"
                    ];
                    if ignored_names.contains(&name) {
                        continue;
                    }
                }
                return true;
            }
        } else {
            // No extension. Likely a directory.
            // We only care about Create, Remove, or Rename (Name change) for directories.
            match event.kind {
                EventKind::Create(_) | EventKind::Remove(_) => return true,
                EventKind::Modify(ModifyKind::Name(_)) => return true,
                _ => {} // Ignore metadata/data changes on extension-less paths (the mtime trap)
            }
        }
    }
    false
}

#[tauri::command]
fn start_directory_watcher(
    app: tauri::AppHandle,
    state: tauri::State<'_, WatcherState>,
    game_path: String,
) -> Result<(), String> {
    use notify::{Watcher, RecursiveMode};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    let root = PathBuf::from(&game_path);
    
    let dirs_to_watch = vec![
        root.join("archive").join("pc").join("mod"),
        root.join("bin").join("x64").join("plugins").join("cyber_engine_tweaks").join("mods"),
        root.join("red4ext").join("plugins"),
        root.join("r6").join("scripts"),
        root.join("r6").join("tweaks"),
        root.join("Disabled_Mods"),
    ];

    let (tx, rx) = channel();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    }).map_err(|e| e.to_string())?;

    let mut watching_any = false;
    for dir in dirs_to_watch {
        if dir.exists() {
            if let Err(e) = watcher.watch(&dir, RecursiveMode::Recursive) {
                warn!("Failed to watch directory {:?}: {}", dir, e);
            } else {
                watching_any = true;
            }
        }
    }

    if !watching_any {
        return Ok(());
    }

    *state.watcher.lock().unwrap() = Some(watcher);
    let mute_until = state.mute_until.clone();

    std::thread::spawn(move || {
        let debounce_duration = Duration::from_millis(500);
        
        loop {
            match rx.recv() {
                Ok(event_res) => {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
                    if now < mute_until.load(Ordering::SeqCst) {
                        continue;
                    }

                    if let Ok(event) = event_res {
                        if !is_valid_mod_event(&event) {
                            continue;
                        }
                    }

                    // We got a valid event. Now debounce.
                    loop {
                        match rx.recv_timeout(debounce_duration) {
                            Ok(sub_event_res) => {
                                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
                                if now < mute_until.load(Ordering::SeqCst) {
                                    continue;
                                }
                                if let Ok(sub_event) = sub_event_res {
                                    if is_valid_mod_event(&sub_event) {
                                        // Another valid event resets the timer.
                                        continue;
                                    }
                                }
                            },
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
                                if now < mute_until.load(Ordering::SeqCst) {
                                    break; // Muted during debounce, abort emit
                                }
                                info!("Directory change debounced, emitting event to frontend.");
                                let _ = app.emit("directory-changed", ());
                                break;
                            }
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                }
                Err(_) => return,
            }
        }
    });

    Ok(())
}

#[tauri::command]
fn get_cet_details(game_path: String) -> Result<Vec<CetPluginItem>, String> {
    let root = PathBuf::from(&game_path);
    let active_dir = root.join("bin").join("x64").join("plugins").join("cyber_engine_tweaks").join("mods");
    let disabled_dir = root.join("Disabled_Mods").join("cet");

    let mut list = Vec::new();

    if active_dir.exists() && active_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&active_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let has_init = p.join("init.lua").exists();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(CetPluginItem {
                    name, path: p.to_string_lossy().to_string(), has_init, size_bytes, file_count, enabled: true, is_dir, created_at_ms,
                });
            }
        }
    }

    if disabled_dir.exists() && disabled_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&disabled_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let has_init = p.join("init.lua").exists();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(CetPluginItem {
                    name, path: p.to_string_lossy().to_string(), has_init, size_bytes, file_count, enabled: false, is_dir, created_at_ms,
                });
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(list)
}

#[tauri::command]
fn get_red4ext_details(game_path: String) -> Result<Vec<Red4extPluginItem>, String> {
    let root = PathBuf::from(&game_path);
    let active_dir = root.join("red4ext").join("plugins");
    let disabled_dir = root.join("Disabled_Mods").join("red4ext");

    let mut list = Vec::new();

    if active_dir.exists() && active_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&active_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(Red4extPluginItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: true, is_dir, created_at_ms,
                });
            }
        }
    }

    if disabled_dir.exists() && disabled_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&disabled_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(Red4extPluginItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: false, is_dir, created_at_ms,
                });
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(list)
}

#[tauri::command]
fn get_redscript_details(game_path: String) -> Result<Vec<RedScriptItem>, String> {
    let root = PathBuf::from(&game_path);
    let active_dir = root.join("r6").join("scripts");
    let disabled_dir = root.join("Disabled_Mods").join("redscript");

    let mut list = Vec::new();

    if active_dir.exists() && active_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&active_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(RedScriptItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: true, is_dir, created_at_ms,
                });
            }
        }
    }

    if disabled_dir.exists() && disabled_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&disabled_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(RedScriptItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: false, is_dir, created_at_ms,
                });
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(list)
}

#[tauri::command]
fn get_r6tweaks_details(game_path: String) -> Result<Vec<R6TweaksItem>, String> {
    let root = PathBuf::from(&game_path);
    let active_dir = root.join("r6").join("tweaks");
    let disabled_dir = root.join("Disabled_Mods").join("r6tweaks");

    let mut list = Vec::new();

    if active_dir.exists() && active_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&active_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(R6TweaksItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: true, is_dir, created_at_ms,
                });
            }
        }
    }

    if disabled_dir.exists() && disabled_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&disabled_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_dir = p.is_dir();
                let name = entry.file_name().to_string_lossy().to_string();
                let (file_count, size_bytes) = if is_dir {
                    (count_all_files(&p), calculate_dir_size(&p))
                } else {
                    (1, entry.metadata().map(|m| m.len()).unwrap_or(0))
                };
                let created_at_ms = archive::get_path_timestamp_ms(&p);
                list.push(R6TweaksItem {
                    name, path: p.to_string_lossy().to_string(), size_bytes, file_count, enabled: false, is_dir, created_at_ms,
                });
            }
        }
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(list)
}

#[tauri::command]
fn get_recent_mods(_game_path: String, hours: u32) -> Result<Vec<LedgerEntry>, String> {
    let ledger = get_ledger_data();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let cutoff_ms = hours as u64 * 60 * 60 * 1000;
    
    let mut recent_mods: Vec<LedgerEntry> = ledger.into_iter()
        .filter(|e| now.saturating_sub(e.first_seen) <= cutoff_ms)
        .collect();
    
    recent_mods.sort_by(|a, b| b.first_seen.cmp(&a.first_seen));
    Ok(recent_mods)
}

fn get_ledger_data() -> Vec<LedgerEntry> {
    let path = get_ledger_path();
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(ledger) = serde_json::from_str::<Vec<LedgerEntry>>(&content) {
                return ledger;
            }
        }
    }
    Vec::new()
}

fn save_ledger_data(ledger: &Vec<LedgerEntry>) -> Result<(), String> {
    let path = get_ledger_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let serialized = serde_json::to_string_pretty(ledger).map_err(|e| e.to_string())?;
    fs::write(&path, serialized).map_err(|e| e.to_string())?;
    Ok(())
}

fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> std::io::Result<()> {
    fs::create_dir_all(&dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn rename_or_merge(source: &Path, target: &Path) -> std::io::Result<()> {
    match fs::rename(source, target) {
        Ok(_) => Ok(()),
        Err(_) => {
            if target.is_dir() && fs::remove_dir(target).is_ok() {
                return fs::rename(source, target);
            }
            copy_dir_all(source, target)?;
            fs::remove_dir_all(source)?;
            Ok(())
        }
    }
}

fn toggle_plugin_logic(
    game_path: &str,
    mod_type: &str,
    mod_name: &str,
    enable: bool,
) -> Result<(), String> {
    let root = PathBuf::from(game_path);

    let (active_base, disabled_base) = match mod_type {
        "cet" => (
            root.join("bin").join("x64").join("plugins").join("cyber_engine_tweaks").join("mods"),
            root.join("Disabled_Mods").join("cet"),
        ),
        "red4ext" => (
            root.join("red4ext").join("plugins"),
            root.join("Disabled_Mods").join("red4ext"),
        ),
        "redscript" => (
            root.join("r6").join("scripts"),
            root.join("Disabled_Mods").join("redscript"),
        ),
        "r6tweaks" => (
            root.join("r6").join("tweaks"),
            root.join("Disabled_Mods").join("r6tweaks"),
        ),
        _ => return Err(format!("Unsupported mod type: {}", mod_type)),
    };

    let (source, target) = if enable {
        (disabled_base.join(mod_name), active_base.join(mod_name))
    } else {
        (active_base.join(mod_name), disabled_base.join(mod_name))
    };

    if !source.exists() {
        return Err(format!("Source path does not exist: {:?}", source));
    }

    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }

    rename_or_merge(&source, &target).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn toggle_plugin_state(
    state: tauri::State<'_, WatcherState>,
    game_path: String,
    mod_type: String,
    mod_name: String,
    enable: bool,
) -> Result<(), String> {
    mute_watcher(&state);
    toggle_plugin_logic(&game_path, &mod_type, &mod_name, enable)
}

#[tauri::command]
fn toggle_multilink_cluster(
    state: tauri::State<'_, WatcherState>,
    game_path: String,
    cluster: MultiLinkCluster,
    enable: bool,
) -> Result<(), String> {
    mute_watcher(&state);
    let mut success_list = Vec::new();

    for member in &cluster.members {
        let res = if member.mod_type == "archive" {
            archive::toggle_mod(&game_path, &member.name, enable)
        } else {
            toggle_plugin_logic(&game_path, &member.mod_type, &member.name, enable)
        };

        match res {
            Ok(_) => success_list.push(member.clone()),
            Err(e) => {
                // Transactional Rollback
                for success_member in success_list {
                    if success_member.mod_type == "archive" {
                        let _ = archive::toggle_mod(&game_path, &success_member.name, !enable);
                    } else {
                        let _ = toggle_plugin_logic(&game_path, &success_member.mod_type, &success_member.name, !enable);
                    }
                }
                return Err(format!("Failed to toggle {}: {}. Transaction rolled back.", member.name, e));
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn bulk_toggle_mod_type(state: tauri::State<'_, WatcherState>, game_path: String, mod_type: String, enable: bool) -> Result<(), String> {
    mute_watcher(&state);
    info!("Bulk toggling {} to {}", mod_type, enable);
    if mod_type == "archive" {
        if let Ok(report) = archive::scan_archives(&game_path) {
            for item in report.archives {
                if !item.is_delimiter && item.enabled != enable {
                    let _ = archive::toggle_mod(&game_path, &item.file_name, enable);
                }
            }
        }
    } else {
        let items = match mod_type.as_str() {
            "cet" => get_cet_details(game_path.clone()).map(|v| v.into_iter().map(|i| (i.name, i.enabled)).collect::<Vec<_>>())?,
            "red4ext" => get_red4ext_details(game_path.clone()).map(|v| v.into_iter().map(|i| (i.name, i.enabled)).collect::<Vec<_>>())?,
            "redscript" => get_redscript_details(game_path.clone()).map(|v| v.into_iter().map(|i| (i.name, i.enabled)).collect::<Vec<_>>())?,
            "r6tweaks" => get_r6tweaks_details(game_path.clone()).map(|v| v.into_iter().map(|i| (i.name, i.enabled)).collect::<Vec<_>>())?,
            _ => return Err("Unknown mod type".to_string()),
        };
        for (name, is_enabled) in items {
            if is_enabled != enable {
                let _ = toggle_plugin_logic(&game_path, &mod_type, &name, enable);
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn get_folder_contents(folder_path: String) -> Result<Vec<FileNode>, String> {
    let path = PathBuf::from(&folder_path);
    if !path.exists() || !path.is_dir() {
        return Err("Invalid folder path".to_string());
    }

    let mut list = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_dir = p.is_dir();
            let name = entry.file_name().to_string_lossy().to_string();
            let size_bytes = if is_dir { 0 } else { entry.metadata().map(|m| m.len()).unwrap_or(0) };
            let extension = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();

            list.push(FileNode { name, path: p.to_string_lossy().to_string(), size_bytes, is_dir, extension });
        }
    }
    
    list.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(list)
}

#[tauri::command]
fn open_in_text_editor(file_path: String, editor_path: Option<String>) -> Result<(), String> {
    let path = PathBuf::from(&file_path);
    if !path.exists() || path.is_dir() {
        return Err("Invalid file path".to_string());
    }

    let with = editor_path.filter(|s| !s.trim().is_empty());
    tauri_plugin_opener::open_path(&path, with).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn open_log_folder(app: tauri::AppHandle) -> Result<(), String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    if !log_dir.exists() {
        std::fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    }
    
    tauri_plugin_opener::open_path(&log_dir, None::<&str>).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn clear_user_log(app: tauri::AppHandle) -> Result<(), String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    if log_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&log_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().map_or(false, |ext| ext == "log") {
                    if std::fs::remove_file(&path).is_err() {
                        let _ = std::fs::File::create(&path);
                    }
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn launch_game(game_path: String, custom_launch_path: Option<String>) -> Result<(), String> {
    let target = if let Some(custom) = custom_launch_path.filter(|s| !s.trim().is_empty()) {
        PathBuf::from(custom)
    } else {
        PathBuf::from(&game_path).join("bin").join("x64").join("Cyberpunk2077.exe")
    };
    
    tauri_plugin_opener::open_path(&target, None::<&str>).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn open_custom_folder(folder_path: String) -> Result<(), String> {
    let path = PathBuf::from(&folder_path);
    if !path.exists() || !path.is_dir() {
        return Err("Invalid folder path".to_string());
    }
    
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())?;
    
    Ok(())
}

#[tauri::command]
fn export_mod_list(game_path: String, export_path: String) -> Result<(), String> {
    let mut output = String::new();
    output.push_str("R4 Mod Manager - Exported Mod List\r\n");
    output.push_str("==================================\r\n\r\n");

    // Archive
    output.push_str("[ ARCHIVE MODS ]\r\n");
    if let Ok(report) = archive::scan_archives(&game_path) {
        let mut archives: Vec<_> = report.archives.into_iter().filter(|a| !a.is_delimiter).collect();
        archives.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
        for a in archives {
            let status = if a.enabled { "[ACTIVE]  " } else { "[DISABLED]" };
            output.push_str(&format!("{} {}\r\n", status, a.file_name));
        }
    }
    output.push_str("\r\n");

    // CET
    output.push_str("[ CET PLUGINS ]\r\n");
    if let Ok(mut cet) = get_cet_details(game_path.clone()) {
        cet.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for a in cet {
            let status = if a.enabled { "[ACTIVE]  " } else { "[DISABLED]" };
            output.push_str(&format!("{} {}\r\n", status, a.name));
        }
    }
    output.push_str("\r\n");

    // RED4ext
    output.push_str("[ RED4EXT PLUGINS ]\r\n");
    if let Ok(mut r4e) = get_red4ext_details(game_path.clone()) {
        r4e.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for a in r4e {
            let status = if a.enabled { "[ACTIVE]  " } else { "[DISABLED]" };
            output.push_str(&format!("{} {}\r\n", status, a.name));
        }
    }
    output.push_str("\r\n");

    // Redscript
    output.push_str("[ R6\\SCRIPTS ]\r\n");
    if let Ok(mut rs) = get_redscript_details(game_path.clone()) {
        rs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for a in rs {
            let status = if a.enabled { "[ACTIVE]  " } else { "[DISABLED]" };
            output.push_str(&format!("{} {}\r\n", status, a.name));
        }
    }
    output.push_str("\r\n");

    // R6Tweaks
    output.push_str("[ R6\\TWEAKS ]\r\n");
    if let Ok(mut tw) = get_r6tweaks_details(game_path.clone()) {
        tw.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for a in tw {
            let status = if a.enabled { "[ACTIVE]  " } else { "[DISABLED]" };
            output.push_str(&format!("{} {}\r\n", status, a.name));
        }
    }
    output.push_str("\r\n");

    fs::write(export_path, output).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn import_theme_pack(app: tauri::AppHandle, file_path: String) -> Result<ThemeConfig, String> {
    use std::io::Read;
    
    let file = fs::File::open(&file_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;

    let theme_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("themes");
    fs::create_dir_all(&theme_dir).map_err(|e| e.to_string())?;

    let mut theme_config: Option<ThemeConfig> = None;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let outpath = match file.enclosed_name() {
            Some(path) => path.to_owned(),
            None => continue,
        };

        let file_name = outpath.file_name().unwrap_or_default().to_string_lossy().to_string();
        
        if file_name == "theme.json" {
            let mut contents = String::new();
            file.read_to_string(&mut contents).map_err(|e| e.to_string())?;
            theme_config = Some(serde_json::from_str(&contents).map_err(|e| e.to_string())?);
        } else if file.is_file() {
            let target_path = theme_dir.join(&file_name);
            let mut outfile = fs::File::create(&target_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
        }
    }

    let mut config = theme_config.ok_or("theme.json not found in pack")?;

    if let Some(banner_name) = config.hero_banner_path.as_ref() {
        if !Path::new(banner_name).is_absolute() {
            let banner_path = theme_dir.join(banner_name);
            config.hero_banner_path = Some(banner_path.to_string_lossy().to_string());
        }
    }
    if let Some(sidebar_name) = config.sidebar_image.as_ref() {
        if !Path::new(sidebar_name).is_absolute() {
            let sidebar_path = theme_dir.join(sidebar_name);
            config.sidebar_image = Some(sidebar_path.to_string_lossy().to_string());
        }
    }

    Ok(config)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for("tao", log::LevelFilter::Error)
                .level_for("wry", log::LevelFilter::Error)
                .level_for("tauri", log::LevelFilter::Warn)
                .max_file_size(50 * 1024)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepAll)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage(WatcherState {
                watcher: std::sync::Mutex::new(None),
                mute_until: Arc::new(AtomicU64::new(0)),
            });
            prune_logs(app);
            if let Some(window) = app.get_webview_window("main") {
                let config = load_app_config().unwrap_or_default();
                let width = config.window_width.unwrap_or(1600.0);
                let height = config.window_height.unwrap_or(1000.0);
                let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
                let _ = window.set_min_size(Some(tauri::Size::Logical(tauri::LogicalSize { width: 1000.0, height: 650.0 })));
                if let (Some(x), Some(y)) = (config.window_x, config.window_y) {
                    let _ = window.set_position(tauri::Position::Logical(tauri::LogicalPosition { x: x as f64, y: y as f64 }));
                } else {
                    let _ = window.center();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                if let Ok(is_maximized) = window.is_maximized() {
                    if !is_maximized {
                        if let (Ok(size), Ok(pos)) = (window.inner_size(), window.outer_position()) {
                            let scale = window.scale_factor().unwrap_or(1.0);
                            let logical_size = size.to_logical::<f64>(scale);
                            let logical_pos = pos.to_logical::<f64>(scale);
                            
                            if logical_pos.x >= -1000.0 && logical_pos.y >= -1000.0 {
                                let mut config = load_app_config().unwrap_or_default();
                                config.window_width = Some(logical_size.width);
                                config.window_height = Some(logical_size.height);
                                config.window_x = Some(logical_pos.x as i32);
                                config.window_y = Some(logical_pos.y as i32);
                                let _ = save_app_config(config);
                            }
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_app_config,
            save_app_config,
            load_notes_config,
            save_notes_config,
            load_multilinks_config,
            save_multilinks_config,
            load_nexus_links,
            save_nexus_links,
            check_nexus_updates,
            get_local_anchor_timestamps,
            triage_mod_updates,
            validate_and_resolve_game_path,
            scan_game_directory,
            get_archive_details,
            toggle_mod_state,
            save_load_order,
            save_categories_config,
            load_categories_config,
            load_labels_config,
            save_labels_config,
            create_physical_folder,
            delete_physical_folder,
            rename_physical_folder,
            link_xl_to_archive,
            unlink_xl_from_archive,
            start_directory_watcher,
            get_cet_details,
            get_red4ext_details,
            get_redscript_details,
            get_r6tweaks_details,
            get_recent_mods,
            toggle_plugin_state,
            toggle_multilink_cluster,
            bulk_toggle_mod_type,
            get_folder_contents,
            open_in_text_editor,
            open_log_folder,
            clear_user_log,
            launch_game,
            open_custom_folder,
            export_mod_list,
            import_theme_pack
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}