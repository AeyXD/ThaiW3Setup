//! Optional ID-keyed custom translation sheets and community proper-name tabs.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;

use crate::inline_names::INLINE_NAME_TABS;
use crate::options::{
    default_sheets, is_name_tab, sheet_key, CustomSheetConfig, COMMUNITY_ID, NAME_DOUBLE,
    NAME_TABS, NAME_THAI, UNTRANSLATED_TAB,
};
use crate::paths::{assets_dir, cache_dir};
use crate::progress::{noop, scaled, ProgressCallback};
use crate::rich_color::{ColorWorkbook, FillKind, SheetRef};
use crate::sheet::{
    col_letter, download_sheet_xlsx, fetch_sheet_gids, now_secs, CellOrigin, Translations,
    CACHE_MAX_AGE, REWORK_SHEET_ID,
};

pub const SHEET_URL_TEMPLATE: &str = "https://docs.google.com/spreadsheets/d/{id}";
pub const REWORK_NAME: &str = "ThaiW3 - ปรับปรุงใหม่";
pub const REWORK_TAB: &str = "ภาษาไทย - รอปล่อย";
pub const UNLOCK_CODE: &str = "w3beta";
pub const CUSTOM_FORMAT: u32 = 2;
pub const LEGACY_MISSING_SHEET_ID: &str = "16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ";
pub const LEGACY_IMPROVE_SHEET_ID: &str = "1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg";

pub fn is_legacy_patch_sheet(s: &CustomSheetConfig) -> bool {
    s.sheet_id == LEGACY_MISSING_SHEET_ID
        || s.sheet_id == LEGACY_IMPROVE_SHEET_ID
        || (s.sheet_id == COMMUNITY_ID && s.tab == UNTRANSLATED_TAB)
}

#[derive(Debug, Error)]
pub enum CustomError {
    #[error("{0}")]
    Invalid(String),
    #[error("XLSX error: {0}")]
    RichColor(#[from] crate::rich_color::RichColorError),
    #[error("Sheet error: {0}")]
    Sheet(#[from] crate::sheet::SheetError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Default)]
pub struct CustomData {
    pub title: String,
    pub strings: HashMap<u32, String>,
    pub thai: HashMap<u32, String>,
    pub ids: Vec<u32>,
    pub done: Vec<u32>,
    pub skipped: Vec<u32>,
    pub rows: HashMap<u32, u32>,
    pub tr_col: String,
    pub th_col: Option<String>,
    pub gid: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub strings: HashMap<u32, String>,
    pub keep_english: HashSet<u32>,
    pub plain: HashSet<u32>,
    pub missing: HashSet<u32>,
    pub done: HashSet<u32>,
    pub excluded: HashSet<u32>,
    pub origins: HashMap<u32, CellOrigin>,
    pub legacy_patch: HashSet<u32>,
    pub inline_tab_names: HashMap<String, HashMap<String, String>>,
}

impl Overrides {
    pub fn counted(&self, sid: u32, translated: bool) -> bool {
        !self.excluded.contains(&sid)
            && !self.missing.contains(&sid)
            && (translated || self.done.contains(&sid))
    }

    /// Let migrated categories in `REWORK_SHEET_ID` win over legacy patch sheets
    /// (`ข้อความที่หายไป`, `Untranslated`, `ปรับปรุงการแปล`) while keeping non-migrated
    /// entries and user/style sheets intact.
    pub fn apply_rework_priority(&mut self, tr: &Translations) {
        let suppressed: Vec<u32> = self
            .legacy_patch
            .iter()
            .copied()
            .filter(|&sid| tr.is_rework_id(sid))
            .collect();
        for sid in suppressed {
            self.strings.remove(&sid);
            self.origins.remove(&sid);
            self.legacy_patch.remove(&sid);
        }
    }
}

pub fn hidden_sheets() -> Vec<CustomSheetConfig> {
    vec![CustomSheetConfig {
        sheet_id: REWORK_SHEET_ID.into(),
        name: format!("{REWORK_NAME} (รอปล่อย)"),
        enabled: true,
        tab: REWORK_TAB.into(),
        gid: Some(0),
        name_mode: String::new(),
    }]
}

pub fn name_settings(sheets: &[CustomSheetConfig]) -> (HashSet<String>, String) {
    let tabs: Vec<&CustomSheetConfig> = sheets.iter().filter(|s| is_name_tab(s)).collect();
    let modes: HashSet<&str> = tabs
        .iter()
        .map(|s| {
            if s.name_mode.is_empty() {
                NAME_DOUBLE
            } else {
                s.name_mode.as_str()
            }
        })
        .collect();
    let enabled = tabs
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.tab.clone())
        .collect();
    let shared = if modes.len() == 1 {
        modes.into_iter().next().unwrap().to_string()
    } else {
        String::new()
    };
    (enabled, shared)
}

pub fn name_modes(sheets: &[CustomSheetConfig]) -> HashMap<String, String> {
    let mut modes: HashMap<String, String> = NAME_TABS
        .iter()
        .map(|&t| (t.to_string(), NAME_DOUBLE.to_string()))
        .collect();
    for s in sheets {
        if is_name_tab(s) {
            let m = if s.name_mode.is_empty() {
                NAME_DOUBLE
            } else {
                &s.name_mode
            };
            modes.insert(s.tab.clone(), m.to_string());
        }
    }
    modes
}

pub fn apply_name_settings(
    sheets: &[CustomSheetConfig],
    enabled: &HashSet<String>,
    mode: &HashMap<String, String>,
) -> Vec<CustomSheetConfig> {
    let mut out = sheets.to_vec();
    let mut have = HashSet::new();
    for s in &mut out {
        if is_name_tab(s) {
            have.insert(s.tab.clone());
            s.enabled = enabled.contains(&s.tab);
            if let Some(m) = mode.get(&s.tab) {
                if !m.is_empty() {
                    s.name_mode = m.clone();
                }
            }
        }
    }
    for mut s in default_sheets() {
        if is_name_tab(&s) && enabled.contains(&s.tab) && !have.contains(&s.tab) {
            s.enabled = true;
            s.name_mode = mode
                .get(&s.tab)
                .filter(|m| !m.is_empty())
                .cloned()
                .unwrap_or_else(|| NAME_DOUBLE.to_string());
            out.push(s);
        }
    }
    out
}

pub fn parse_sheet_id(text: &str) -> Option<String> {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static ID_RE: OnceLock<Regex> = OnceLock::new();
    let url_re =
        URL_RE.get_or_init(|| Regex::new(r"/spreadsheets/d/([A-Za-z0-9_-]{25,})").unwrap());
    let id_re = ID_RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9_-]{25,}$").unwrap());

    let trimmed = text.trim();
    if let Some(cap) = url_re.captures(trimmed) {
        return Some(cap[1].to_string());
    }
    if id_re.is_match(trimmed) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub fn sheet_url(sheet_id: &str, gid: Option<u64>) -> String {
    let base = SHEET_URL_TEMPLATE.replace("{id}", sheet_id);
    match gid {
        Some(g) => format!("{base}/edit#gid={g}"),
        None => base,
    }
}

fn parse_ids(cell: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in cell.split(',') {
        let s = part.trim();
        if let Ok(v) = s.parse::<u32>() {
            out.push(v);
        } else if let Ok(f) = s.parse::<f64>() {
            if f.is_finite() && f >= 0.0 {
                out.push(f as u32);
            }
        }
    }
    out
}

pub fn parse_custom_xlsx(data: Vec<u8>, tab: &str) -> Result<CustomData, CustomError> {
    let mut wb = ColorWorkbook::from_bytes(data)?;
    if !tab.is_empty() && !wb.sheetnames().iter().any(|&n| n == tab) {
        return Err(CustomError::Invalid(format!(
            "ไม่พบแท็บ \"{tab}\" ใน sheet"
        )));
    }
    let sheet_ref = if tab.is_empty() {
        SheetRef::Index(0)
    } else {
        SheetRef::Name(tab)
    };
    let rows = wb.rows(sheet_ref, 1, None, true)?;

    let mut title = String::new();
    let mut id_col: Option<usize> = None;
    let mut tr_col: Option<usize> = None;
    let mut th_col: Option<usize> = None;
    let mut out = CustomData::default();

    for (idx, (row_num, row)) in rows.into_iter().enumerate() {
        let max_c = row.keys().copied().max().unwrap_or(0);
        let text_at = |c: usize| -> String {
            row.get(&c)
                .map(|cell| cell.text.trim().to_string())
                .unwrap_or_default()
        };

        if id_col.is_none() {
            if idx == 0 {
                title = text_at(0);
            }
            let mut found_id = None;
            let mut found_tr = None;
            let mut found_th = None;
            for c in 0..=max_c {
                let u = text_at(c).to_uppercase();
                if u == "ID" && found_id.is_none() {
                    found_id = Some(c);
                } else if u == "TRANSLATE" && found_tr.is_none() {
                    found_tr = Some(c);
                } else if u == "THAI" && found_th.is_none() {
                    found_th = Some(c);
                }
            }
            if let (Some(ic), Some(tc)) = (found_id, found_tr) {
                id_col = Some(ic);
                tr_col = Some(tc);
                th_col = found_th;
                out.tr_col = col_letter(tc);
                out.th_col = found_th.map(col_letter);
            } else if idx > 10 {
                break;
            }
            continue;
        }

        let ic = id_col.unwrap();
        let tc = tr_col.unwrap();
        let ids = parse_ids(&text_at(ic));
        if ids.is_empty() {
            continue;
        }
        out.ids.extend_from_slice(&ids);
        for &sid in &ids {
            out.rows.insert(sid, row_num as u32);
        }

        let kind = row.get(&tc).map(|c| c.fill).unwrap_or(FillKind::None);
        match kind {
            FillKind::Green => out.done.extend_from_slice(&ids),
            FillKind::Other => out.skipped.extend_from_slice(&ids),
            FillKind::None => {}
        }

        if let Some(thc) = th_col {
            if let Some(cell) = row.get(&thc) {
                if !cell.text.trim().is_empty() {
                    let th = cell.tagged.trim().to_string();
                    for &sid in &ids {
                        out.thai.insert(sid, th.clone());
                    }
                }
            }
        }
        if let Some(cell) = row.get(&tc) {
            if !cell.text.trim().is_empty() {
                let tr = cell.tagged.clone();
                for &sid in &ids {
                    out.strings.insert(sid, tr.clone());
                }
            }
        }
    }

    if id_col.is_none() {
        return Err(CustomError::Invalid(
            "ไม่พบหัวตาราง ID / TRANSLATE ในแท็บแรกของ sheet".into(),
        ));
    }
    out.title = title;
    Ok(out)
}

pub fn file_stem(sheet_id: &str, tab: &str) -> String {
    if tab.is_empty() || (sheet_id == COMMUNITY_ID && tab == UNTRANSLATED_TAB) {
        sheet_id.to_string()
    } else {
        let mut h = Sha1::new();
        h.update(tab.as_bytes());
        let digest = h.finalize();
        let hex: String = digest.iter().take(4).map(|b| format!("{b:02x}")).collect();
        format!("{sheet_id}__{hex}")
    }
}

pub fn cache_path(sheet_id: &str, tab: &str) -> PathBuf {
    cache_dir().join(format!("custom_{}.json.gz", file_stem(sheet_id, tab)))
}

pub fn bundled_path(sheet_id: &str, tab: &str) -> PathBuf {
    assets_dir()
        .join("custom")
        .join(format!("{}.json.gz", file_stem(sheet_id, tab)))
}

#[derive(Serialize, Deserialize)]
struct CustomCachePayload {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    title: String,
    fetched_at: f64,
    strings: HashMap<String, String>,
    #[serde(default)]
    thai: HashMap<String, String>,
    #[serde(default)]
    ids: Vec<u32>,
    #[serde(default)]
    done: Vec<u32>,
    #[serde(default)]
    skipped: Vec<u32>,
    #[serde(default)]
    rows: HashMap<String, u32>,
    #[serde(default)]
    tr_col: String,
    #[serde(default)]
    th_col: Option<String>,
    #[serde(default)]
    gid: Option<u64>,
}

pub fn save_custom(path: &Path, data: &CustomData, fetched_at: f64) -> Result<(), CustomError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = CustomCachePayload {
        format: CUSTOM_FORMAT,
        title: data.title.clone(),
        fetched_at,
        strings: data
            .strings
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        thai: data
            .thai
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        ids: data.ids.clone(),
        done: data.done.clone(),
        skipped: data.skipped.clone(),
        rows: data
            .rows
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect(),
        tr_col: data.tr_col.clone(),
        th_col: data.th_col.clone(),
        gid: data.gid,
    };
    let json = serde_json::to_vec(&payload)?;
    let f = File::create(path)?;
    let mut gz = GzEncoder::new(f, Compression::default());
    gz.write_all(&json)?;
    gz.finish()?;
    Ok(())
}

pub fn load_custom(path: &Path) -> Result<(CustomData, f64, bool), CustomError> {
    let f = File::open(path)?;
    let mut gz = GzDecoder::new(f);
    let mut raw = Vec::new();
    gz.read_to_end(&mut raw)?;
    let payload: CustomCachePayload = serde_json::from_slice(&raw)?;

    let mut strings = HashMap::with_capacity(payload.strings.len());
    for (k, v) in payload.strings {
        if let Ok(sid) = k.parse::<u32>() {
            strings.insert(sid, v);
        }
    }
    let mut thai = HashMap::with_capacity(payload.thai.len());
    for (k, v) in payload.thai {
        if let Ok(sid) = k.parse::<u32>() {
            thai.insert(sid, v);
        }
    }
    let mut rows = HashMap::with_capacity(payload.rows.len());
    for (k, v) in payload.rows {
        if let Ok(sid) = k.parse::<u32>() {
            rows.insert(sid, v);
        }
    }

    let data = CustomData {
        title: payload.title,
        strings,
        thai,
        ids: payload.ids,
        done: payload.done,
        skipped: payload.skipped,
        rows,
        tr_col: payload.tr_col,
        th_col: payload.th_col,
        gid: payload.gid,
    };
    Ok((data, payload.fetched_at, payload.format == CUSTOM_FORMAT))
}

pub fn progress_of(data: &CustomData) -> Option<f64> {
    let mut ids: HashSet<u32> = data.ids.iter().copied().collect();
    if !data.done.is_empty() {
        for s in &data.skipped {
            ids.remove(s);
        }
    }
    if ids.is_empty() {
        return None;
    }
    let done: HashSet<u32> = if !data.done.is_empty() {
        data.done.iter().copied().collect()
    } else {
        data.strings.keys().copied().collect()
    };
    let hit = ids.intersection(&done).count();
    Some(hit as f64 / ids.len() as f64)
}

pub fn cached_stats(sheet_id: &str, tab: &str) -> (Option<usize>, Option<f64>) {
    for path in [cache_path(sheet_id, tab), bundled_path(sheet_id, tab)] {
        if path.is_file() {
            if let Ok((data, _, _)) = load_custom(&path) {
                return (Some(data.strings.len()), progress_of(&data));
            }
        }
    }
    (None, None)
}

pub fn cached_thai_name(tab: &str, english: &str) -> Option<String> {
    let prefix = format!("{english} (");
    for path in [cache_path(COMMUNITY_ID, tab), bundled_path(COMMUNITY_ID, tab)] {
        if path.is_file() {
            if let Ok((data, _, _)) = load_custom(&path) {
                for (sid, text) in &data.strings {
                    if text.starts_with(&prefix) {
                        if let Some(th) = data.thai.get(sid) {
                            if !th.is_empty() {
                                return Some(th.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn fetch_with_pool(
    sheet_id: &str,
    progress: ProgressCallback<'_>,
    pool: &mut HashMap<String, Result<Vec<u8>, String>>,
) -> Result<Vec<u8>, CustomError> {
    if let Some(res) = pool.get(sheet_id) {
        return res.clone().map_err(CustomError::Invalid);
    }
    match download_sheet_xlsx(sheet_id, progress) {
        Ok(bytes) => {
            pool.insert(sheet_id.to_string(), Ok(bytes.clone()));
            Ok(bytes)
        }
        Err(err) => {
            let msg = err.to_string();
            pool.insert(sheet_id.to_string(), Err(msg));
            Err(CustomError::Sheet(err))
        }
    }
}

pub fn download_custom(
    sheet_id: &str,
    tab: &str,
    progress: ProgressCallback<'_>,
    pool: &mut HashMap<String, Result<Vec<u8>, String>>,
) -> Result<CustomData, CustomError> {
    let bytes = fetch_with_pool(sheet_id, progress, pool)?;
    let mut data = parse_custom_xlsx(bytes, tab)?;
    let gids = fetch_sheet_gids(sheet_id);
    if !tab.is_empty() {
        data.gid = gids.get(tab).copied();
    } else if gids.len() == 1 {
        data.gid = gids.values().next().copied();
    } else {
        data.gid = Some(0);
    }
    if let Err(err) = save_custom(&cache_path(sheet_id, tab), &data, now_secs()) {
        tracing::warn!(%err, "failed to save custom cache");
    }
    Ok(data)
}

pub fn get_custom_data(
    sheet_id: &str,
    force_download: bool,
    allow_online: bool,
    progress: ProgressCallback<'_>,
    tab: &str,
    pool: &mut HashMap<String, Result<Vec<u8>, String>>,
) -> CustomData {
    get_custom_data_with_options(
        sheet_id,
        force_download,
        allow_online,
        false,
        progress,
        tab,
        pool,
    )
}

fn get_custom_data_with_options(
    sheet_id: &str,
    force_download: bool,
    allow_online: bool,
    require_origins: bool,
    progress: ProgressCallback<'_>,
    tab: &str,
    pool: &mut HashMap<String, Result<Vec<u8>, String>>,
) -> CustomData {
    let cache = cache_path(sheet_id, tab);
    if cache.is_file() && !force_download {
        if let Ok((data, ts, complete)) = load_custom(&cache) {
            let fresh = now_secs() - ts < CACHE_MAX_AGE && complete;
            let origins_ok = !require_origins || !data.rows.is_empty();
            if (fresh && origins_ok) || !allow_online {
                return data;
            }
        }
    }
    if allow_online {
        match download_custom(sheet_id, tab, progress, pool) {
            Ok(data) => return data,
            Err(err) => tracing::warn!(sheet_id, tab, %err, "custom sheet download failed"),
        }
    }
    for path in [cache, bundled_path(sheet_id, tab)] {
        if path.is_file() {
            if let Ok((data, _, _)) = load_custom(&path) {
                return data;
            }
        }
    }
    tracing::warn!(sheet_id, "custom sheet unavailable, skipped");
    CustomData::default()
}

pub fn merged_overrides(
    sheets: &[CustomSheetConfig],
    force_download: bool,
    progress: ProgressCallback<'_>,
) -> Overrides {
    merged_overrides_with_online(sheets, force_download, true, progress)
}

pub fn merged_overrides_for_search(
    sheets: &[CustomSheetConfig],
    force_download: bool,
    progress: ProgressCallback<'_>,
) -> Overrides {
    merged_overrides_internal(sheets, force_download, true, true, progress)
}

pub fn merged_overrides_with_online(
    sheets: &[CustomSheetConfig],
    force_download: bool,
    allow_online: bool,
    progress: ProgressCallback<'_>,
) -> Overrides {
    merged_overrides_internal(sheets, force_download, allow_online, false, progress)
}

fn sheet_origin_label(s: &CustomSheetConfig, data: &CustomData) -> String {
    if !s.tab.is_empty() {
        s.tab.clone()
    } else if !s.name.is_empty() {
        s.name.clone()
    } else if !data.title.is_empty() {
        data.title.clone()
    } else {
        "คำแปลเสริม".to_string()
    }
}

fn merged_overrides_internal(
    sheets: &[CustomSheetConfig],
    force_download: bool,
    allow_online: bool,
    require_origins: bool,
    progress: ProgressCallback<'_>,
) -> Overrides {
    let enabled: Vec<&CustomSheetConfig> = sheets
        .iter()
        .filter(|s| s.enabled || is_name_tab(s))
        .collect();
    let mut out = Overrides::default();
    let mut pool = HashMap::new();
    let n = enabled.len().max(1);

    for (i, s) in enabled.iter().enumerate() {
        let label = if s.name.is_empty() {
            s.sheet_id.as_str()
        } else {
            s.name.as_str()
        };
        progress(i as f32 / n as f32, &format!("คำแปลเสริม: {label}"));
        let sub = scaled(progress, i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let data = get_custom_data_with_options(
            &s.sheet_id,
            force_download,
            allow_online,
            require_origins,
            &sub,
            &s.tab,
            &mut pool,
        );
        let gid = s.gid.or(data.gid);
        let origin_label = sheet_origin_label(s, &data);
        let default_col = if !data.tr_col.is_empty() {
            data.tr_col.as_str()
        } else {
            "C"
        };

        if is_name_tab(s) {
            let mode = if s.enabled {
                if s.name_mode.is_empty() {
                    NAME_DOUBLE
                } else {
                    s.name_mode.as_str()
                }
            } else {
                ""
            };
            let col = if mode == NAME_THAI {
                data.th_col.as_deref().unwrap_or(default_col)
            } else {
                default_col
            };
            for (&sid, &row) in &data.rows {
                if mode.is_empty() && out.strings.contains_key(&sid) {
                    continue;
                }
                out.origins.insert(
                    sid,
                    CellOrigin {
                        sheet_id: s.sheet_id.clone(),
                        tab: s.tab.clone(),
                        gid,
                        col: col.to_string(),
                        row,
                        label: origin_label.clone(),
                    },
                );
            }
            apply_name_tab(&mut out, &data, mode);
            if s.enabled && INLINE_NAME_TABS.contains(&s.tab.as_str()) {
                let map = out.inline_tab_names.entry(s.tab.clone()).or_default();
                for (&sid, th_raw) in &data.thai {
                    let th = th_raw.trim();
                    if th.is_empty() {
                        continue;
                    }
                    if let Some(dbl) = data.strings.get(&sid) {
                        if let Some(en) = dbl.trim().strip_suffix(&format!(" ({th})")) {
                            let en = en.trim();
                            if !en.is_empty() {
                                map.insert(en.to_string(), th.to_string());
                            }
                        }
                    }
                }
            }
        } else {
            let legacy = is_legacy_patch_sheet(s);
            for (&sid, text) in &data.strings {
                out.strings.insert(sid, text.clone());
                out.keep_english.remove(&sid);
                out.missing.remove(&sid);
                out.excluded.remove(&sid);
                if legacy {
                    out.legacy_patch.insert(sid);
                } else {
                    out.legacy_patch.remove(&sid);
                }
            }
            for (&sid, &row) in &data.rows {
                let has_text = data.strings.get(&sid).is_some_and(|v| !v.is_empty());
                if has_text || !out.origins.contains_key(&sid) {
                    out.origins.insert(
                        sid,
                        CellOrigin {
                            sheet_id: s.sheet_id.clone(),
                            tab: s.tab.clone(),
                            gid,
                            col: default_col.to_string(),
                            row,
                            label: origin_label.clone(),
                        },
                    );
                }
            }
        }
        apply_marks(&mut out, &data, is_name_tab(s) && !s.enabled);
    }
    let _ = noop;
    let _ = sheet_key;
    progress(1.0, "โหลดคำแปลเสริมแล้ว");
    out
}

fn apply_marks(out: &mut Overrides, data: &CustomData, preserve_existing: bool) {
    if data.done.is_empty() {
        return;
    }
    for &sid in &data.done {
        if preserve_existing && out.strings.contains_key(&sid) {
            continue;
        }
        out.done.insert(sid);
        out.excluded.remove(&sid);
        out.missing.remove(&sid);
    }
    for &sid in &data.skipped {
        if preserve_existing && out.strings.contains_key(&sid) {
            continue;
        }
        out.excluded.insert(sid);
        out.done.remove(&sid);
    }
}

fn apply_name_tab(out: &mut Overrides, data: &CustomData, mode: &str) {
    let shown: &HashMap<u32, String> = if mode == NAME_THAI {
        &data.thai
    } else if mode == NAME_DOUBLE {
        &data.strings
    } else {
        static EMPTY: OnceLock<HashMap<u32, String>> = OnceLock::new();
        EMPTY.get_or_init(HashMap::new)
    };

    let mut all_ids: HashSet<u32> = data.ids.iter().copied().collect();
    all_ids.extend(data.strings.keys().copied());
    all_ids.extend(data.thai.keys().copied());

    for sid in all_ids {
        if mode.is_empty() && out.strings.contains_key(&sid) {
            continue;
        }
        out.plain.insert(sid);
        out.legacy_patch.remove(&sid);
        if let Some(val) = shown.get(&sid).filter(|v| !v.is_empty()) {
            out.strings.insert(sid, val.clone());
            out.keep_english.remove(&sid);
            out.missing.remove(&sid);
        } else {
            out.strings.remove(&sid);
            out.keep_english.insert(sid);
            let has_any = data.thai.get(&sid).is_some_and(|v| !v.is_empty())
                || data.strings.get(&sid).is_some_and(|v| !v.is_empty());
            if !mode.is_empty() || !has_any {
                out.missing.insert(sid);
            } else {
                out.missing.remove(&sid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::TAB_CHARACTERS;

    #[test]
    fn bundled_custom_snapshots_and_geralt_name_load() {
        assert_eq!(
            parse_sheet_id("https://docs.google.com/spreadsheets/d/16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ/edit#gid=0").as_deref(),
            Some("16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ")
        );
        let (count, pct) = cached_stats(COMMUNITY_ID, TAB_CHARACTERS);
        assert!(count.unwrap_or(0) > 0);
        assert!(pct.is_some());
        let geralt = cached_thai_name(TAB_CHARACTERS, "Geralt");
        assert!(geralt.is_some());

        let mut sheets = default_sheets();
        for s in &mut sheets {
            if is_name_tab(s) {
                s.enabled = s.tab == TAB_CHARACTERS;
            }
        }
        let ov = merged_overrides_with_online(&sheets, false, false, &noop);
        assert!(ov.inline_tab_names.contains_key(TAB_CHARACTERS));
        assert!(!ov.inline_tab_names.contains_key(crate::options::TAB_PLACES));
        assert_eq!(
            ov.inline_tab_names
                .get(TAB_CHARACTERS)
                .and_then(|m| m.get("Geralt"))
                .map(String::as_str),
            geralt.as_deref()
        );
    }

    #[test]
    fn default_order_name_tabs_win_over_builtin_sheets() {
        let mut sheets = default_sheets();
        for s in &mut sheets {
            if is_name_tab(s) {
                s.enabled = s.tab == TAB_CHARACTERS;
            } else if s.sheet_id == LEGACY_IMPROVE_SHEET_ID {
                s.enabled = true;
            }
        }

        let ov = merged_overrides_with_online(&sheets, false, false, &noop);
        // 162823 ("Yennefer") is in ชื่อตัวละคร; must keep its name-tab value and plain flag
        assert!(ov.plain.contains(&162823));
        assert!(ov
            .strings
            .get(&162823)
            .is_some_and(|v| v.contains("เยนเนเฟอร์")));
        // 1048439 overlaps between ปรับปรุงการแปล ("ท่านดยุค") and ชื่อตัวละคร ("Duke (ดยุก)")
        assert_eq!(ov.strings.get(&1048439).map(String::as_str), Some("Duke (ดยุก)"));
    }

    fn with_temp_custom_data<F: FnOnce()>(name: &str, f: F) {
        struct EnvGuard {
            dir: PathBuf,
            prev: Option<std::ffi::OsString>,
        }
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                match self.prev.take() {
                    Some(v) => unsafe { std::env::set_var("THAIW3SETUP_DATA", v) },
                    None => unsafe { std::env::remove_var("THAIW3SETUP_DATA") },
                }
                let _ = fs::remove_dir_all(&self.dir);
            }
        }
        let _lock = crate::paths::TEST_ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("thaiw3_custom_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let prev = std::env::var_os("THAIW3SETUP_DATA");
        unsafe { std::env::set_var("THAIW3SETUP_DATA", &dir) };
        let _guard = EnvGuard { dir, prev };
        f();
    }

    #[test]
    fn sheet_after_name_tabs_wins_over_enabled_and_disabled_name_tabs() {
        with_temp_custom_data("after_names", || {
            let mut data = CustomData::default();
            data.title = "ตรวจทานทั้งเกม (ชื่อไทย)".into();
            data.tr_col = "C".into();
            data.ids = vec![162823, 159055, 170749];
            data.strings.insert(162823, "เยนนิเฟอร์ (กำหนดเอง)".into());
            data.strings.insert(159055, "ลอร์ดแห่งอันด์วิก".into());
            data.strings.insert(170749, "จอห์นนี่".into());
            data.rows.insert(162823, 2);
            data.rows.insert(159055, 3);
            data.rows.insert(170749, 4);
            save_custom(&cache_path("custom-full-thai", ""), &data, now_secs()).unwrap();

            let mut sheets = default_sheets();
            for s in &mut sheets {
                if is_name_tab(s) {
                    s.enabled = s.tab == TAB_CHARACTERS;
                }
            }
            sheets.push(CustomSheetConfig {
                sheet_id: "custom-full-thai".into(),
                name: "ตรวจทานทั้งเกม (ชื่อไทย)".into(),
                enabled: true,
                ..Default::default()
            });

            let ov = merged_overrides_with_online(&sheets, false, false, &noop);
            assert_eq!(
                ov.strings.get(&162823).map(String::as_str),
                Some("เยนนิเฟอร์ (กำหนดเอง)")
            );
            assert_eq!(
                ov.strings.get(&159055).map(String::as_str),
                Some("ลอร์ดแห่งอันด์วิก")
            );
            assert_eq!(ov.strings.get(&170749).map(String::as_str), Some("จอห์นนี่"));
            assert!(!ov.keep_english.contains(&162823));
            assert!(!ov.keep_english.contains(&159055));
            assert!(!ov.keep_english.contains(&170749));
            assert_eq!(
                ov.origins.get(&159055).map(|o| o.sheet_id.as_str()),
                Some("custom-full-thai")
            );
        });
    }

    #[test]
    fn disabled_name_tab_does_not_overwrite_earlier_custom_sheet() {
        with_temp_custom_data("disabled_name_preserve", || {
            let mut data = CustomData::default();
            data.title = "ชีตก่อนแท็บชื่อ".into();
            data.tr_col = "C".into();
            data.ids = vec![159055];
            data.strings.insert(159055, "ลอร์ดแห่งอันด์วิก".into());
            data.rows.insert(159055, 2);
            save_custom(&cache_path("custom-before-names", ""), &data, now_secs()).unwrap();

            let mut sheets = vec![CustomSheetConfig {
                sheet_id: "custom-before-names".into(),
                name: "ชีตก่อนแท็บชื่อ".into(),
                enabled: true,
                ..Default::default()
            }];
            for mut s in default_sheets() {
                if is_name_tab(&s) {
                    s.enabled = false;
                    sheets.push(s);
                }
            }

            let ov = merged_overrides_with_online(&sheets, false, false, &noop);
            // 159055 was translated by custom-before-names -> preserved even though TAB_QUESTS is disabled
            assert_eq!(
                ov.strings.get(&159055).map(String::as_str),
                Some("ลอร์ดแห่งอันด์วิก")
            );
            assert!(!ov.keep_english.contains(&159055));
            assert_eq!(
                ov.origins.get(&159055).map(|o| o.sheet_id.as_str()),
                Some("custom-before-names")
            );
            // 170874 is in bundled TAB_QUESTS and not in custom-before-names -> still forced keep_english
            assert!(ov.keep_english.contains(&170874));
            assert!(!ov.strings.contains_key(&170874));
        });
    }

    #[test]
    fn rework_priority_suppresses_legacy_patch_only_for_rework_ids() {
        use crate::sheet::SheetOriginMeta;

        let mut tr = Translations::default();
        tr.origin_sheets.push(SheetOriginMeta {
            sheet_id: REWORK_SHEET_ID.into(),
            tab: "บทสนทนา".into(),
            gid: Some(753220311),
            col: "C".into(),
            label: "บทสนทนา".into(),
        });
        tr.origin_sheets.push(SheetOriginMeta {
            sheet_id: "1YZvH6sd3XjPcLmz5nlRVkHd2Wm1psU1KthHtwSeG3t4".into(),
            tab: "NextGen".into(),
            gid: Some(0),
            col: "E".into(),
            label: "NextGen".into(),
        });
        tr.thai.insert(100, "บทสนทนาใหม่".into());
        tr.id_origins.insert(100, (0, 2));
        tr.thai.insert(200, "ข้อความเก่า".into());
        tr.id_origins.insert(200, (1, 5));
        tr.thai.insert(300, "บทสนทนาใหม่ 2".into());
        tr.id_origins.insert(300, (0, 3));

        let mut ov = Overrides::default();
        // Legacy patch overrides ID 100 (rework -> should be suppressed) and ID 200 (not rework -> keep)
        ov.strings.insert(100, "คำแปลตกหล่นเก่า".into());
        ov.legacy_patch.insert(100);
        ov.strings.insert(200, "คำแปลเสริม UI".into());
        ov.legacy_patch.insert(200);
        // Non-legacy custom sheet overrides ID 300 (rework -> should be preserved)
        ov.strings.insert(300, "ซับนรก".into());

        ov.apply_rework_priority(&tr);

        assert!(!ov.strings.contains_key(&100));
        assert_eq!(ov.strings.get(&200).map(String::as_str), Some("คำแปลเสริม UI"));
        assert_eq!(ov.strings.get(&300).map(String::as_str), Some("ซับนรก"));
    }
}
