//! Typed Tauri v2 IPC commands wrapping `thaiw3-core`.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

use thaiw3_core::assets::{
    dev_preview_ref_image, font_files, layout_background, preview_image, PREVIEW_SCENES,
};
use thaiw3_core::compat::{compat_mods, CompatMod, PatchStatus, Step};
use thaiw3_core::custom::{cached_stats, download_custom, parse_sheet_id};
use thaiw3_core::game_detect::{find_games, identify, GameInfo};
use thaiw3_core::installer::{
    check_coverage as core_check_coverage, export as core_export,
    export_patch_zip as core_export_patch_zip, export_zip as core_export_zip,
    foreign_thai_mods, install_cancellable, installed_patches_for_precheck, legacy_mods,
    renamed_our_mods, status as core_status, uninstall as core_uninstall, InstallReport, Status,
};
use thaiw3_core::options::{
    delete_profile as core_delete_profile, load_options as core_load_options,
    load_profiles as core_load_profiles, save_options as core_save_options, upsert_profile,
    CustomSheetConfig, FontMix, InstallOptions, SettingsProfile, FONTS, LAYOUT_BGS,
};
use thaiw3_core::osutil::{open_folder as core_open_folder, MACOS};
use thaiw3_core::progress::noop;
use thaiw3_core::report::{
    collect_details as core_collect_details, compose_report, format_contact, send_report,
};
use thaiw3_core::report_guide::{
    categories as core_categories, diagnose_quick_fixes as core_diagnose_quick_fixes, format_size,
    prepare_attachment, validate_report_input, Attachment, Category, QuickFixHint,
    ValidationResult,
};
use thaiw3_core::search::{
    build_search_index as core_build_search_index, SearchFilter, SearchPage,
};
use thaiw3_core::survey::{
    fetch_state as core_fetch_survey_state, mark_seen as core_mark_survey_seen,
    submit_vote as core_submit_survey_vote, SurveyStateDto, SURVEY_ID,
};
use thaiw3_core::swf_font::{
    best_font, export_font_family_atlas, export_glyph_atlas, load_fonts, FontFamilyAtlas,
    FontGlyphAtlas,
};
use thaiw3_core::update::{check_for_update_for_install, is_newer, ReleaseInfo};
use thaiw3_core::{paths, APP_NAME, APP_TITLE, VERSION};

use crate::state::{AppState, OperationGuard};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
    pub name: &'static str,
    pub title: &'static str,
    pub version: &'static str,
    pub data_dir: String,
    pub assets_dir: String,
    pub is_portable: bool,
    pub is_macos: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub fraction: f32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInfoDto {
    pub path: String,
    pub edition: String,
    pub store: String,
    pub label: &'static str,
    pub supported: bool,
    pub notes: Vec<String>,
    pub version: String,
    pub stale_content: Vec<String>,
    pub loose_content: Vec<String>,
}

impl From<GameInfo> for GameInfoDto {
    fn from(g: GameInfo) -> Self {
        let supported = g.supported();
        let label = g.label();
        Self {
            path: g.path.to_string_lossy().into_owned(),
            edition: g.edition,
            store: g.store,
            label,
            supported,
            notes: g.notes,
            version: g.version,
            stale_content: g.stale_content,
            loose_content: g.loose_content,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepDto {
    pub text: String,
    pub states: Vec<&'static str>,
}

impl From<&Step> for StepDto {
    fn from(s: &Step) -> Self {
        Self {
            text: s.text.clone(),
            states: s.states.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatModDto {
    pub key: &'static str,
    pub label: &'static str,
    pub prefix: &'static str,
    pub patch: &'static str,
    pub url: &'static str,
    pub zip_name: String,
    pub direct_steps: Vec<StepDto>,
    pub manager_steps: Vec<StepDto>,
}

impl From<&CompatMod> for CompatModDto {
    fn from(m: &CompatMod) -> Self {
        Self {
            key: m.key,
            label: m.label,
            prefix: m.prefix,
            patch: m.patch,
            url: m.url,
            zip_name: m.zip_name(),
            direct_steps: m.direct_steps.iter().map(StepDto::from).collect(),
            manager_steps: m.manager_steps.iter().map(StepDto::from).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchStatusDto {
    pub key: &'static str,
    pub label: &'static str,
    pub patch_name: String,
    pub mod_patch_default: &'static str,
    pub state: &'static str,
    pub short_text: &'static str,
    pub message: String,
    pub tone: &'static str,
    pub parts: Vec<String>,
    pub ahead: Vec<String>,
    pub next_title: &'static str,
    pub next_body: String,
    pub next_action: Option<&'static str>,
    pub active_direct_step: Option<usize>,
    pub active_manager_step: Option<usize>,
}

impl From<PatchStatus> for PatchStatusDto {
    fn from(ps: PatchStatus) -> Self {
        let short_text = ps.short();
        let message = ps.message();
        let tone = ps.tone();
        let (next_title, next_body, next_action) = ps.next_action();
        let active_direct_step = ps.step(Some(&ps.mod_def.direct_steps));
        let active_manager_step = ps.step(Some(&ps.mod_def.manager_steps));
        Self {
            key: ps.mod_def.key,
            label: ps.mod_def.label,
            patch_name: ps.patch,
            mod_patch_default: ps.mod_def.patch,
            state: ps.state,
            short_text,
            message,
            tone,
            parts: ps.parts,
            ahead: ps.ahead,
            next_title,
            next_body,
            next_action,
            active_direct_step,
            active_manager_step,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub installed: bool,
    pub version: String,
    pub options: Option<InstallOptions>,
    pub installed_at: String,
    pub percent: f64,
    pub mods: Vec<String>,
    pub legacy_mods: Vec<String>,
    pub foreign_mods: Vec<String>,
    pub modified: Vec<String>,
    pub compat: Vec<PatchStatusDto>,
    pub game_version: String,
    pub game_updated: bool,
}

impl From<Status> for StatusDto {
    fn from(st: Status) -> Self {
        Self {
            installed: st.installed,
            version: st.version,
            options: st.options,
            installed_at: st.installed_at,
            percent: st.percent,
            mods: st.mods,
            legacy_mods: st.legacy_mods,
            foreign_mods: st.foreign_mods,
            modified: st.modified,
            compat: st.compat.into_iter().map(PatchStatusDto::from).collect(),
            game_version: st.game_version,
            game_updated: st.game_updated,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontChoiceDto {
    pub key: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontsMetaDto {
    pub fonts: Vec<FontChoiceDto>,
    pub layout_backgrounds: Vec<&'static str>,
    pub background_data_urls: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSceneAssetDto {
    pub id: &'static str,
    pub clean_data_url: Option<String>,
    pub ref_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewAssetsDto {
    pub is_dev: bool,
    pub scenes: BTreeMap<String, PreviewSceneAssetDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetStatsDto {
    pub sheet_id: String,
    pub tab: String,
    pub count: Option<usize>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPrecheckDto {
    pub legacy_mods: Vec<String>,
    pub renamed_mods: Vec<String>,
    pub foreign_mods: Vec<String>,
    pub compat_conflicts: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallDecisionsDto {
    pub remove_legacy: Option<bool>,
    pub remove_renamed: Option<bool>,
    pub disable_foreign: Option<bool>,
    pub compat_overwrite_keys: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentDto {
    pub path: String,
    pub name: String,
    pub content_type: String,
    pub size_bytes: usize,
    pub size_text: String,
    pub is_image: bool,
    pub preview_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckDto {
    pub update_available: bool,
    pub current_version: &'static str,
    pub is_portable: bool,
    pub is_macos: bool,
    pub can_in_app_update: bool,
    pub release: Option<ReleaseInfo>,
}

pub fn detect_portable() -> bool {
    if MACOS {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if let Some(dir) = exe.parent() {
        return !dir.join("uninstall.exe").exists() && dir.join("assets").is_dir();
    }
    false
}

fn preview_charset() -> String {
    let mut s = String::new();
    for cp in 0x20u32..=0x7Eu32 {
        if let Some(c) = char::from_u32(cp) {
            s.push(c);
        }
    }
    for cp in 0x0E01u32..=0x0E5Bu32 {
        if let Some(c) = char::from_u32(cp) {
            s.push(c);
        }
    }
    s.push('\u{00A0}');
    s.push('…');
    s.push('–');
    s.push('—');
    for ch in ['“', '”', '‘', '’', '•', '·', '«', '»', '×'] {
        s.push(ch);
    }
    s
}

fn encode_image_data_url(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mime = match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        _ => "image/jpeg",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

#[tauri::command]
pub fn get_app_info() -> AppInfoDto {
    AppInfoDto {
        name: APP_NAME,
        title: APP_TITLE,
        version: VERSION,
        data_dir: paths::app_data_dir().display().to_string(),
        assets_dir: paths::assets_dir().display().to_string(),
        is_portable: detect_portable(),
        is_macos: MACOS,
    }
}

#[tauri::command]
pub async fn detect_games() -> Result<Vec<GameInfoDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        find_games().into_iter().map(GameInfoDto::from).collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn identify_game(path: String, store: Option<String>) -> GameInfoDto {
    GameInfoDto::from(identify(Path::new(&path), store.as_deref().unwrap_or("")))
}

#[tauri::command]
pub async fn get_install_status(game_path: String) -> Result<StatusDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game = identify(Path::new(&game_path), "");
        StatusDto::from(core_status(&game))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn load_options() -> InstallOptions {
    core_load_options()
}

#[tauri::command]
pub fn save_options(opts: InstallOptions) -> Result<(), String> {
    core_save_options(&opts).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_options() -> Result<InstallOptions, String> {
    let mut def = InstallOptions::default();
    let cur = core_load_options();
    def.game_path = cur.game_path;
    core_save_options(&def).map_err(|e| e.to_string())?;
    Ok(def)
}

#[tauri::command]
pub fn list_profiles() -> Vec<SettingsProfile> {
    core_load_profiles()
}

#[tauri::command]
pub fn save_profile(
    id: Option<String>,
    name: String,
    opts: InstallOptions,
) -> Result<Vec<SettingsProfile>, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("กรุณาตั้งชื่อโปรไฟล์ก่อนบันทึก".to_string());
    }
    let profile_id = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("p_{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)));
    let updated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    upsert_profile(SettingsProfile {
        id: profile_id,
        name: trimmed.to_string(),
        updated_at,
        options: opts,
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_profile(id: String) -> Result<Vec<SettingsProfile>, String> {
    core_delete_profile(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_fonts_info() -> FontsMetaDto {
    let fonts = FONTS
        .iter()
        .map(|&(key, label)| FontChoiceDto { key, label })
        .collect();
    let mut background_data_urls = BTreeMap::new();
    for bg in ["photo1", "photo2"] {
        let p = layout_background(bg);
        if let Ok(bytes) = std::fs::read(&p) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            background_data_urls.insert(bg.to_string(), format!("data:image/jpeg;base64,{b64}"));
        }
    }
    FontsMetaDto {
        fonts,
        layout_backgrounds: LAYOUT_BGS.to_vec(),
        background_data_urls,
    }
}

#[tauri::command]
pub async fn get_font_glyphs(
    font: String,
    state: State<'_, AppState>,
) -> Result<FontGlyphAtlas, String> {
    if let Ok(guard) = state.font_atlas_cache.lock() {
        if let Some(cached) = guard.get(&font) {
            return Ok(cached.clone());
        }
    }
    let font_key = font.clone();
    let atlas = tauri::async_runtime::spawn_blocking(move || {
        let files = font_files(&font_key).map_err(|e| e.to_string())?;
        let fonts = load_fonts(&files[0].data).map_err(|e| e.to_string())?;
        let sample = "เกรอลท์ ตัวอย่าง ABC";
        let best = best_font(&fonts, sample)
            .ok_or_else(|| format!("font {font_key} contains no DefineFont3 tag"))?;
        let charset = preview_charset();
        export_glyph_atlas(best, Some(&charset)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    if let Ok(mut guard) = state.font_atlas_cache.lock() {
        guard.insert(font, atlas.clone());
    }
    Ok(atlas)
}

#[tauri::command]
pub async fn get_font_family_glyphs(
    font: String,
    state: State<'_, AppState>,
) -> Result<FontFamilyAtlas, String> {
    if let Ok(guard) = state.font_family_cache.lock() {
        if let Some(cached) = guard.get(&font) {
            return Ok(cached.clone());
        }
    }
    let font_key = font.clone();
    let family = tauri::async_runtime::spawn_blocking(move || {
        let files = font_files(&font_key).map_err(|e| e.to_string())?;
        let fonts = load_fonts(&files[0].data).map_err(|e| e.to_string())?;
        let charset = preview_charset();
        export_font_family_atlas(&font_key, &fonts, Some(&charset)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    if let Ok(mut guard) = state.font_family_cache.lock() {
        guard.insert(font, family.clone());
    }
    Ok(family)
}

#[tauri::command]
pub fn get_preview_scenes_assets() -> PreviewAssetsDto {
    let mut scenes = BTreeMap::new();
    for &id in PREVIEW_SCENES {
        let clean_data_url = preview_image(id).and_then(|p| encode_image_data_url(&p));
        let ref_data_url = dev_preview_ref_image(id).and_then(|p| encode_image_data_url(&p));
        scenes.insert(
            id.to_string(),
            PreviewSceneAssetDto {
                id,
                clean_data_url,
                ref_data_url,
            },
        );
    }
    PreviewAssetsDto {
        is_dev: cfg!(debug_assertions),
        scenes,
    }
}

#[tauri::command]
pub fn list_compat_mods() -> Vec<CompatModDto> {
    compat_mods().iter().map(CompatModDto::from).collect()
}

#[tauri::command]
pub async fn get_compat_status(
    game_path: String,
    font: Option<String>,
    font_mix: Option<FontMix>,
) -> Result<Vec<PatchStatusDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game = identify(Path::new(&game_path), "");
        let effective = font_mix.or_else(|| font.as_deref().map(FontMix::single));
        thaiw3_core::installer::compat_status(&game, effective.as_ref())
            .into_iter()
            .map(PatchStatusDto::from)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_custom_sheets_stats(
    sheets: Vec<CustomSheetConfig>,
) -> Result<Vec<SheetStatsDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        sheets
            .into_iter()
            .map(|s| {
                let (count, percent) = cached_stats(&s.sheet_id, &s.tab);
                SheetStatsDto {
                    sheet_id: s.sheet_id,
                    tab: s.tab,
                    count,
                    percent,
                }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_custom_sheet(
    url_or_id: String,
    name: String,
    tab: String,
) -> Result<CustomSheetConfig, String> {
    let sheet_id = parse_sheet_id(&url_or_id)
        .ok_or_else(|| "ลิงก์หรือ Sheet ID ไม่ถูกต้อง กรุณาวางลิงก์ Google Sheets อีกครั้ง".to_string())?;
    let tab_clean = tab.trim().to_string();
    let name_clean = name.trim().to_string();

    tauri::async_runtime::spawn_blocking(move || {
        let mut pool = HashMap::new();
        let data = download_custom(&sheet_id, &tab_clean, &noop, &mut pool)
            .map_err(|e| format!("ไม่สามารถดึงข้อมูลชีตนี้ได้ ({e})"))?;
        let final_name = if !name_clean.is_empty() {
            name_clean
        } else if !data.title.is_empty() {
            data.title
        } else {
            sheet_id.clone()
        };
        Ok(CustomSheetConfig {
            sheet_id,
            name: final_name,
            enabled: true,
            tab: tab_clean,
            gid: None,
            name_mode: String::new(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn precheck_install_conflicts(
    opts: InstallOptions,
) -> Result<InstallPrecheckDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game = identify(Path::new(&opts.game_path), "");
        let legacy: Vec<String> = legacy_mods(&game)
            .into_iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let renamed: Vec<String> = renamed_our_mods(&game)
            .into_iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let foreign: Vec<String> = foreign_thai_mods(&game, true)
            .into_iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let compat_conflicts = installed_patches_for_precheck(&game, &opts.compat);
        InstallPrecheckDto {
            legacy_mods: legacy,
            renamed_mods: renamed,
            foreign_mods: foreign,
            compat_conflicts,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_mod(
    opts: InstallOptions,
    force_download: bool,
    decisions: Option<InstallDecisionsDto>,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<InstallReport, String> {
    let guard = OperationGuard::acquire(&state)?;
    let cancel = guard.token.clone();
    let dec = decisions.unwrap_or_default();

    let handle = tauri::async_runtime::spawn_blocking(move || {
        let progress = |fraction: f32, message: &str| {
            let _ = on_progress.send(ProgressEvent {
                fraction,
                message: message.to_string(),
            });
        };
        let mut confirm = |msg: &str| -> bool {
            if msg.contains("w3tu") {
                return dec.remove_legacy.unwrap_or(true);
            }
            if msg.contains("เปลี่ยนชื่อไว้") {
                return dec.remove_renamed.unwrap_or(true);
            }
            if msg.contains("จากที่อื่น") {
                return dec.disable_foreign.unwrap_or(true);
            }
            if let Some(ref allowed) = dec.compat_overwrite_keys {
                return compat_mods()
                    .iter()
                    .any(|m| msg.contains(m.label) && allowed.iter().any(|k| k == m.key));
            }
            true
        };
        let mut install_opts = opts.clone();
        install_opts.thai_logo = false;
        let rep = install_cancellable(&install_opts, &progress, &mut confirm, force_download, &cancel)
            .map_err(|e| e.to_string())?;
        let _ = core_save_options(&opts);
        Ok(rep)
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    drop(guard);
    result
}

#[tauri::command]
pub async fn export_mod(
    opts: InstallOptions,
    out_dir: String,
    zip: bool,
    force_download: bool,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<InstallReport, String> {
    let guard = OperationGuard::acquire(&state)?;
    let cancel = guard.token.clone();

    let handle = tauri::async_runtime::spawn_blocking(move || {
        let progress = |fraction: f32, message: &str| {
            let _ = on_progress.send(ProgressEvent {
                fraction,
                message: message.to_string(),
            });
        };
        let mut export_opts = opts.clone();
        export_opts.thai_logo = false;
        let out_path = Path::new(&out_dir);
        let rep = if zip {
            core_export_zip(&export_opts, out_path, &progress, force_download, &cancel)
        } else {
            core_export(&export_opts, out_path, &progress, force_download, &cancel)
        }
        .map_err(|e| e.to_string())?;
        let _ = core_save_options(&opts);
        Ok(rep)
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    drop(guard);
    result
}

#[tauri::command]
pub async fn export_compat_patch(
    opts: InstallOptions,
    key: String,
    out_dir: String,
    source: Option<String>,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<InstallReport, String> {
    let guard = OperationGuard::acquire(&state)?;

    let handle = tauri::async_runtime::spawn_blocking(move || {
        let progress = |fraction: f32, message: &str| {
            let _ = on_progress.send(ProgressEvent {
                fraction,
                message: message.to_string(),
            });
        };
        core_export_patch_zip(
            &opts,
            &key,
            Path::new(&out_dir),
            source.as_deref().filter(|s| !s.is_empty()).map(Path::new),
            &progress,
        )
        .map_err(|e| e.to_string())
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    drop(guard);
    result
}

#[tauri::command]
pub async fn uninstall_mod(game_path: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        core_uninstall(Path::new(&game_path)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_coverage(
    opts: InstallOptions,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<InstallReport, String> {
    let guard = OperationGuard::acquire(&state)?;
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let progress = |fraction: f32, message: &str| {
            let _ = on_progress.send(ProgressEvent {
                fraction,
                message: message.to_string(),
            });
        };
        core_check_coverage(&opts, &progress).map_err(|e| e.to_string())
    });
    let result = handle.await.map_err(|e| e.to_string())?;
    drop(guard);
    result
}

#[tauri::command]
pub fn cancel_operation(state: State<'_, AppState>) -> bool {
    state.cancel_active()
}

#[tauri::command]
pub fn open_folder(path: String) {
    core_open_folder(Path::new(&path));
}

#[tauri::command]
pub async fn build_search_index(
    opts: InstallOptions,
    force_download: bool,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<SearchPage, String> {
    let index = tauri::async_runtime::spawn_blocking(move || {
        let progress = |fraction: f32, message: &str| {
            let _ = on_progress.send(ProgressEvent {
                fraction,
                message: message.to_string(),
            });
        };
        core_build_search_index(&opts, force_download, &progress).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    let arc = Arc::new(index);
    let initial = arc.query("", SearchFilter::All, 0, 200);
    if let Ok(mut guard) = state.search_index.lock() {
        *guard = Some(arc);
    }
    Ok(initial)
}

#[tauri::command]
pub fn query_translations(
    query: String,
    filter: SearchFilter,
    offset: usize,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<SearchPage, String> {
    let guard = state
        .search_index
        .lock()
        .map_err(|_| "lock poisoned".to_string())?;
    let Some(ref idx) = *guard else {
        return Err("ยังไม่ได้โหลดดัชนีคำแปล".to_string());
    };
    Ok(idx.query(&query, filter, offset, limit))
}

#[tauri::command]
pub fn get_report_categories() -> Vec<Category> {
    core_categories()
}

#[tauri::command]
pub async fn diagnose_quick_fixes(
    game_path: String,
    slot: Option<String>,
) -> Result<Vec<QuickFixHint>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        core_diagnose_quick_fixes(&game_path, slot.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn validate_report(
    category_id: String,
    answers: HashMap<String, String>,
    note: String,
) -> ValidationResult {
    validate_report_input(&category_id, &answers, &note)
}

#[tauri::command]
pub async fn collect_report_details(
    game_path: String,
    opts: Option<InstallOptions>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let details = tauri::async_runtime::spawn_blocking(move || {
        let hints = core_diagnose_quick_fixes(&game_path, opts.as_ref().map(|o| o.slot.as_str()));
        core_collect_details(&game_path, opts.as_ref(), &hints)
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Ok(mut guard) = state.report_details.lock() {
        *guard = Some(details.clone());
    }
    Ok(details)
}

#[tauri::command]
pub async fn prepare_report_attachment(
    path: String,
    existing_paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<AttachmentDto, String> {
    let existing: Vec<Attachment> = state
        .attachment_cache
        .lock()
        .ok()
        .map(|cache| {
            existing_paths
                .iter()
                .filter_map(|p| cache.get(p).cloned())
                .collect()
        })
        .unwrap_or_default();

    let path_clone = path.clone();
    let att = tauri::async_runtime::spawn_blocking(move || {
        prepare_attachment(Path::new(&path_clone), &existing)
    })
    .await
    .map_err(|e| e.to_string())??;

    let preview_data_url = if att.is_image {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&att.data);
        Some(format!("data:{};base64,{b64}", att.content_type))
    } else {
        None
    };
    let dto = AttachmentDto {
        path: path.clone(),
        name: att.name.clone(),
        content_type: att.content_type.clone(),
        size_bytes: att.size(),
        size_text: format_size(att.size()),
        is_image: att.is_image,
        preview_data_url,
    };

    if let Ok(mut cache) = state.attachment_cache.lock() {
        cache.insert(path, att);
    }
    Ok(dto)
}

#[tauri::command]
pub async fn submit_report(
    game_path: String,
    category_id: String,
    answers: HashMap<String, String>,
    note: String,
    contact_kind: String,
    contact_value: String,
    captured_error: String,
    attachment_paths: Vec<String>,
    opts: Option<InstallOptions>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let val = validate_report_input(&category_id, &answers, &note);
    if !val.ok {
        return Err(val.message);
    }

    let cached_details = state.report_details.lock().ok().and_then(|g| g.clone());
    let cached_atts: Vec<Attachment> = state
        .attachment_cache
        .lock()
        .ok()
        .map(|cache| {
            attachment_paths
                .iter()
                .filter_map(|p| cache.get(p).cloned())
                .collect()
        })
        .unwrap_or_default();

    tauri::async_runtime::spawn_blocking(move || {
        let details = cached_details.unwrap_or_else(|| {
            let hints =
                core_diagnose_quick_fixes(&game_path, opts.as_ref().map(|o| o.slot.as_str()));
            core_collect_details(&game_path, opts.as_ref(), &hints)
        });
        let contact = format_contact(&contact_kind, &contact_value);
        let body = compose_report(
            &details,
            &note,
            &contact,
            &category_id,
            Some(&answers),
            &captured_error,
            &cached_atts,
        );
        send_report(&body, &cached_atts, 60)
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn run_outside_tokio<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let handle = std::thread::Builder::new()
            .name("thaiw3-net".to_string())
            .spawn(f)
            .map_err(|e| e.to_string())?;
        handle
            .join()
            .map_err(|_| "update check thread panicked".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_update_info(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateCheckDto, String> {
    let is_portable = detect_portable();
    let is_macos = MACOS;

    // On Windows NSIS installs, try Tauri's signed updater endpoint first if configured.
    if !is_portable && !is_macos && state.updater_enabled.load(Ordering::Relaxed) {
        if let Ok(updater) = app.updater() {
            if let Ok(Some(upd)) = updater.check().await {
                if is_newer(&upd.version, VERSION) {
                    return Ok(UpdateCheckDto {
                        update_available: true,
                        current_version: VERSION,
                        is_portable,
                        is_macos,
                        can_in_app_update: true,
                        release: Some(ReleaseInfo {
                            version: upd.version,
                            notes: upd.body.unwrap_or_default(),
                            download_url: upd.download_url.to_string(),
                            page_url: thaiw3_core::update::RELEASES_URL.to_string(),
                        }),
                    });
                }
            }
        }
    }

    // Fallback (and primary path on Portable / macOS / unsigned Setup): GitHub Releases check.
    let rel = run_outside_tokio(move || check_for_update_for_install(is_portable))
        .await?
        .map_err(|e| format!("ไม่สามารถเชื่อมต่อ GitHub เพื่อตรวจสอบอัปเดตได้ ({e})"))?;
    Ok(UpdateCheckDto {
        update_available: rel.is_some(),
        current_version: VERSION,
        is_portable,
        is_macos,
        can_in_app_update: false,
        release: rel,
    })
}

#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    on_progress: Channel<ProgressEvent>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if MACOS {
        return Err("บน macOS กรุณาดาวน์โหลดไฟล์ซิปเวอร์ชันใหม่แล้วแทนที่แอปด้วยตนเอง".to_string());
    }
    if detect_portable() {
        return Err("รุ่นพกพา (Portable) กรุณาดาวน์โหลดไฟล์ซิปเวอร์ชันใหม่แล้วแตกทับด้วยตนเอง".to_string());
    }
    if !state.updater_enabled.load(Ordering::Relaxed) {
        return Err(
            "ตัวอัปเดตอัตโนมัติยังไม่เปิดใช้งานในบิลด์นี้ กรุณาดาวน์โหลดรุ่นใหม่จากหน้า Releases"
                .to_string(),
        );
    }
    let updater = app
        .updater()
        .map_err(|e| format!("ตัวอัปเดตอัตโนมัติยังไม่พร้อมใช้งานในบิลด์นี้ ({e})"))?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("โปรแกรมเป็นเวอร์ชันล่าสุดแล้ว".to_string());
    };

    let mut downloaded = 0usize;
    let progress_dl = on_progress.clone();
    update
        .download_and_install(
            move |chunk_len, content_len| {
                downloaded += chunk_len;
                let frac = content_len
                    .filter(|&t| t > 0)
                    .map(|t| (downloaded as f32 / t as f32).clamp(0.0, 0.99))
                    .unwrap_or(0.5);
                let _ = progress_dl.send(ProgressEvent {
                    fraction: frac,
                    message: "กำลังดาวน์โหลดและติดตั้งอัปเดต...".to_string(),
                });
            },
            || {},
        )
        .await
        .map_err(|e| format!("อัปเดตไม่สำเร็จ: {e}"))?;

    let _ = on_progress.send(ProgressEvent {
        fraction: 1.0,
        message: "ติดตั้งอัปเดตเรียบร้อย กำลังเริ่มโปรแกรมใหม่...".to_string(),
    });
    app.restart();
}

#[tauri::command]
pub async fn get_survey_state() -> Result<SurveyStateDto, String> {
    tauri::async_runtime::spawn_blocking(|| core_fetch_survey_state(SURVEY_ID))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn submit_survey_vote(choice: String) -> Result<SurveyStateDto, String> {
    tauri::async_runtime::spawn_blocking(move || core_submit_survey_vote(SURVEY_ID, &choice))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn mark_survey_seen() -> Result<(), String> {
    core_mark_survey_seen(SURVEY_ID)
}
