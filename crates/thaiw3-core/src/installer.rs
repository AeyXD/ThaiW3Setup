//! Install / export / uninstall / status for the Thai mod. Only touches `mods/modThai*`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::assets::{font_files_mixed, storybook_files, write_mod_content, AssetError};
use crate::bundle::BundleError;
use crate::compat::{
    compat_mods, get_compat_mod, installed_patches, open_sources, patch_files, patch_info,
    patch_mod_names, patch_readme, patch_status, patched_paths, write_patch_info, CompatError,
    PatchStatus, MISSING,
};
use crate::custom::merged_overrides;
use crate::game_credits::credits_files;
use crate::game_detect::{identify, GameInfo};
use crate::logo::{logo_available, logo_files, LogoError};
use crate::mods_settings::{self, ModSetting};
use crate::options::{FontMix, InstallOptions, OptionsError, SLOT_EN};
use crate::panel_layout::{panel_files_with_mix, LayoutError};
use crate::progress::{noop, scaled, CancelToken, ProgressCallback};
use crate::recap_script::{build_recap_menu_script, RecapScriptError};
use crate::script_patcher::{build_scripts, PatchError, ScriptOptions, MODULES_REL, SCRIPT_FILES};
use crate::sheet::{get_translations, SheetError};
use crate::text_builder::{build_texts, coverage, TextBuilderError};
use crate::w3strings::W3Strings;
use crate::VERSION;

pub const MOD_TEXT: &str = "modThaiText";
pub const MOD_FONT: &str = "modThaiFont";
pub const MOD_STORY: &str = "modThaiStoryBook";
pub const MOD_SCRIPT: &str = "modThaiDoubleSub";
pub const MOD_LOGO: &str = "modThaiLogo";
pub const OUR_MODS: &[&str] = &[MOD_TEXT, MOD_FONT, MOD_STORY, MOD_SCRIPT, MOD_LOGO];

pub const MANIFEST: &str = "thai_manifest.json";
pub const DISABLED_DIR: &str = "mods_disabled";
pub const EXPORT_DIR: &str = "ThaiW3_mods";
pub const EXPORT_ZIP: &str = "ThaiW3_mods.zip";
pub const EXPORT_README: &str = "วิธีติดตั้ง.txt";
pub const PATCH_README: &str = "README_TH.txt";

static LEGACY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^modkuntoonw3thai").expect("valid legacy regex"));
static FOREIGN_THAI_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^modThaiLanguage$").expect("valid foreign regex"));
static THAI_CHARS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\u{0e00}-\u{0e7f}]").expect("valid thai chars regex"));
static RENAMED_OUR_RE: LazyLock<Regex> = LazyLock::new(|| {
    let mut suffixes: Vec<String> = OUR_MODS
        .iter()
        .map(|m| regex::escape(m.strip_prefix("mod").unwrap_or(m)))
        .collect();
    for p in patch_mod_names() {
        suffixes.push(regex::escape(p.strip_prefix("mod").unwrap_or(p)));
    }
    Regex::new(&format!(r"(?i)^mod.+({})$", suffixes.join("|"))).expect("valid renamed regex")
});

#[derive(Debug, Error)]
pub enum InstallerError {
    #[error("{0}")]
    Message(String),
    #[error("ยกเลิกการติดตั้งแล้ว")]
    Cancelled,
    #[error("Options error: {0}")]
    Options(#[from] OptionsError),
    #[error("Translation download error: {0}")]
    Sheet(#[from] SheetError),
    #[error("Text builder error: {0}")]
    TextBuilder(#[from] TextBuilderError),
    #[error("Asset error: {0}")]
    Asset(#[from] AssetError),
    #[error("Bundle error: {0}")]
    Bundle(#[from] BundleError),
    #[error("Layout error: {0}")]
    Layout(#[from] LayoutError),
    #[error("Logo error: {0}")]
    Logo(#[from] LogoError),
    #[error("Recap script error: {0}")]
    RecapScript(#[from] RecapScriptError),
    #[error("Script patch error: {0}")]
    Patch(#[from] PatchError),
    #[error("Compat patch error: {0}")]
    Compat(#[from] CompatError),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl From<crate::progress::Cancelled> for InstallerError {
    fn from(_: crate::progress::Cancelled) -> Self {
        Self::Cancelled
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallReport {
    pub translated: usize,
    pub total: usize,
    pub source: String,
    pub fetched: String,
    pub custom: usize,
    pub warnings: Vec<String>,
    pub mods: Vec<String>,
    pub output: String,
    pub compat: Vec<String>,
}

impl InstallReport {
    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            100.0 * self.translated as f64 / self.total as f64
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestData {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub installed_at: String,
    #[serde(default)]
    pub edition: String,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub game_fingerprint: String,
    #[serde(default)]
    pub options: Option<InstallOptions>,
    #[serde(default)]
    pub mods: Vec<String>,
    #[serde(default)]
    pub translated: usize,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub translation_source: String,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub installed: bool,
    pub version: String,
    pub options: Option<InstallOptions>,
    pub installed_at: String,
    pub percent: f64,
    pub mods: Vec<String>,
    pub legacy_mods: Vec<String>,
    pub foreign_mods: Vec<String>,
    pub modified: Vec<String>,
    pub compat: Vec<PatchStatus>,
    pub game_version: String,
    pub game_updated: bool,
}

fn is_our_or_patch_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    OUR_MODS.iter().any(|m| m.to_ascii_lowercase() == lower)
        || patch_mod_names()
            .into_iter()
            .any(|p| p.to_ascii_lowercase() == lower)
}

pub fn patch_mod_list() -> Vec<&'static str> {
    patch_mod_names()
}

pub fn legacy_mods(game: &GameInfo) -> Vec<PathBuf> {
    let mods = game.mods_dir();
    let Ok(entries) = fs::read_dir(&mods) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| LEGACY_RE.is_match(n))
        })
        .collect();
    out.sort();
    out
}

/// Renamed copies of our mods (e.g. `mod000000ThaiDoubleSub`) left behind by priority edits.
pub fn renamed_our_mods(game: &GameInfo) -> Vec<PathBuf> {
    let mods = game.mods_dir();
    let Ok(entries) = fs::read_dir(&mods) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name().and_then(|s| s.to_str()).is_some_and(|n| {
                    !is_our_or_patch_name(n)
                        && !LEGACY_RE.is_match(n)
                        && !FOREIGN_THAI_RE.is_match(n)
                        && RENAMED_OUR_RE.is_match(n)
                })
        })
        .collect();
    out.sort();
    out
}

fn other_mods(game: &GameInfo) -> Vec<PathBuf> {
    let mods = game.mods_dir();
    let Ok(entries) = fs::read_dir(&mods) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| !is_our_or_patch_name(n) && !LEGACY_RE.is_match(n))
        })
        .collect();
    out.sort();
    out
}

fn walk_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

pub fn strings_have_thai(path: &Path, language: &str) -> bool {
    let Ok(w) = W3Strings::load(path, Some(language)) else {
        return false;
    };
    w.strings
        .values()
        .take(3000)
        .filter(|s| THAI_CHARS_RE.is_match(s))
        .count()
        > 100
}

/// Official Witcher 3 (base + DLCs + Next-Gen) string IDs live below 2,000,000;
/// REDkit / w3strings community mods allocate IDs >= 2,000,000 (e.g. 211xxxx, 10xxxxxx).
const BASE_GAME_STRING_ID_LIMIT: u32 = 2_000_000;

fn has_thai_char(s: &str) -> bool {
    s.chars().any(|c| ('\u{0e00}'..='\u{0e7f}').contains(&c))
}

/// Returns true if a `.w3strings` file looks like a competing base-game Thai
/// translation (translates >100 vanilla string IDs and the majority of its
/// Thai strings target base-game IDs rather than addon-mod custom IDs).
pub fn strings_override_base_game_thai(path: &Path, language: &str) -> bool {
    let Ok(w) = W3Strings::load(path, Some(language)) else {
        return false;
    };
    let mut base_thai = 0usize;
    let mut total_thai = 0usize;
    for (&id, text) in &w.strings {
        if has_thai_char(text) {
            total_thai += 1;
            if id < BASE_GAME_STRING_ID_LIMIT {
                base_thai += 1;
            }
        }
    }
    base_thai > 100 && base_thai * 2 >= total_thai
}

pub fn foreign_thai_mods(game: &GameInfo, deep: bool) -> Vec<PathBuf> {
    other_mods(game)
        .into_iter()
        .filter(|p| {
            let by_name = p
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| FOREIGN_THAI_RE.is_match(n));
            if by_name {
                return true;
            }
            if !deep {
                return false;
            }
            walk_files(p).into_iter().any(|f| {
                f.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("w3strings"))
                    && f.file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|stem| strings_override_base_game_thai(&f, &stem.to_ascii_lowercase()))
            })
        })
        .collect()
}

pub fn script_overlaps(game: &GameInfo) -> Vec<String> {
    let script_names: HashSet<String> =
        SCRIPT_FILES.iter().map(|n| n.to_ascii_lowercase()).collect();
    let mut out = Vec::new();
    for mod_dir in other_mods(game) {
        let mut hits: Vec<String> = walk_files(&mod_dir)
            .into_iter()
            .filter_map(|f| {
                if !f
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("ws"))
                {
                    return None;
                }
                let fname = f.file_name()?.to_string_lossy().into_owned();
                script_names
                    .contains(&fname.to_ascii_lowercase())
                    .then_some(fname)
            })
            .collect();
        hits.sort();
        hits.dedup();
        if !hits.is_empty() {
            let mname = mod_dir.file_name().unwrap_or_default().to_string_lossy();
            out.push(format!("{mname} ({})", hits.join(", ")));
        }
    }
    out
}

/// Move mods out of `mods/` into `mods_disabled/` so the game stops loading them.
pub fn disable_mods(game: &GameInfo, mods: &[PathBuf]) -> Result<PathBuf, InstallerError> {
    let target = game.path.join(DISABLED_DIR);
    fs::create_dir_all(&target)?;
    for p in mods {
        let Some(name) = p.file_name() else { continue };
        let mut dest = target.join(name);
        if dest.exists() {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let mut n = 0usize;
            loop {
                let suffix = if n == 0 {
                    format!("{}_{}", name.to_string_lossy(), stamp)
                } else {
                    format!("{}_{}_{n}", name.to_string_lossy(), stamp)
                };
                let candidate = target.join(suffix);
                if !candidate.exists() {
                    dest = candidate;
                    break;
                }
                n += 1;
            }
        }
        move_dir(p, &dest)?;
        tracing::info!(from = ?p, to = ?dest, "moved conflicting mod");
    }
    Ok(target)
}

fn move_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_dir_all(src, dst)?;
            fs::remove_dir_all(src)
        }
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn sha1_file(path: &Path) -> std::io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(sha1_hex(&bytes))
}

/// Content fingerprint for detecting game updates when `witcher3.exe` version is hidden (e.g. Xbox app).
pub fn game_fingerprint(game: &GameInfo) -> String {
    let mut h = Sha1::new();
    let mut found = false;
    let en = game.content0().join("en.w3strings");
    if let Ok(bytes) = fs::read(&en) {
        h.update(b"en:");
        h.update(&bytes);
        found = true;
    }
    let meta = game.path.join("content").join("metadata.store");
    if let Ok(mut fh) = File::open(&meta) {
        if let Ok(md) = fh.metadata() {
            let mut head = vec![0u8; 65536];
            let n = fh.read(&mut head).unwrap_or(0);
            head.truncate(n);
            h.update(format!("meta:{}:", md.len()).as_bytes());
            h.update(&head);
            found = true;
        }
    }
    if found {
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    } else {
        String::new()
    }
}

pub(crate) fn file_hashes(root: &Path, mods: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for name in mods {
        let mod_root = root.join(name);
        for f in walk_files(&mod_root) {
            if f.file_name().and_then(|s| s.to_str()) == Some(MANIFEST) {
                continue;
            }
            if let (Ok(rel), Ok(digest)) = (f.strip_prefix(root), sha1_file(&f)) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                out.insert(rel_str, digest);
            }
        }
    }
    out
}

pub fn modified_files(game: &GameInfo, hashes: &BTreeMap<String, String>) -> Vec<String> {
    let mods = game.mods_dir();
    let mut out = Vec::new();
    for (rel, digest) in hashes {
        let target = mods.join(rel);
        match sha1_file(&target) {
            Ok(actual) if actual == *digest => {}
            _ => out.push(rel.clone()),
        }
    }
    out
}

pub fn base_strings_modified(game: &GameInfo) -> bool {
    let files = game.strings_files("en");
    let Some(first) = files.first() else {
        return false;
    };
    strings_have_thai(first, "en")
}

pub fn read_manifest(game: &GameInfo) -> Option<ManifestData> {
    let path = game.mods_dir().join(MOD_TEXT).join(MANIFEST);
    match fs::read_to_string(&path) {
        Ok(text) => Some(serde_json::from_str::<ManifestData>(&text).unwrap_or(ManifestData {
            version: String::new(),
            installed_at: String::new(),
            edition: String::new(),
            game_version: String::new(),
            game_fingerprint: String::new(),
            options: None,
            mods: Vec::new(),
            translated: 0,
            total: 0,
            percent: 0.0,
            translation_source: String::new(),
            files: BTreeMap::new(),
        })),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(ManifestData {
            version: String::new(),
            installed_at: String::new(),
            edition: String::new(),
            game_version: String::new(),
            game_fingerprint: String::new(),
            options: None,
            mods: Vec::new(),
            translated: 0,
            total: 0,
            percent: 0.0,
            translation_source: String::new(),
            files: BTreeMap::new(),
        }),
    }
}

pub fn our_folders(game: &GameInfo) -> Vec<String> {
    let listed = read_manifest(game).map(|m| m.mods).unwrap_or_default();
    let mut out: Vec<String> = OUR_MODS.iter().map(|s| (*s).to_string()).collect();
    for p in patch_mod_names() {
        if listed.iter().any(|m| m == p) {
            out.push(p.to_string());
        }
    }
    out
}

pub fn compat_status(game: &GameInfo, font_mix: Option<&FontMix>) -> Vec<PatchStatus> {
    let settings = mods_settings::read(Some(&game.path));
    let main = [MOD_FONT, MOD_LOGO];
    compat_mods()
        .iter()
        .map(|mod_def| patch_status(&game.mods_dir(), mod_def, &settings, font_mix, &main))
        .filter(|st| st.state != MISSING)
        .collect()
}

/// For each toggled compat key, return any third-party (non-ours) patches currently in `mods/`.
pub fn installed_patches_for_precheck(
    game: &GameInfo,
    compat_keys: &[String],
) -> HashMap<String, Vec<String>> {
    let ours: HashSet<String> = our_folders(game).into_iter().collect();
    let mut out = HashMap::new();
    for key in compat_keys {
        let Some(mod_def) = get_compat_mod(key) else {
            continue;
        };
        let others: Vec<String> = installed_patches(&game.mods_dir(), &mod_def)
            .into_keys()
            .filter(|p| !ours.contains(p))
            .collect();
        if !others.is_empty() {
            out.insert(key.clone(), others);
        }
    }
    out
}

pub fn status(game: &GameInfo) -> Status {
    let legacy: Vec<String> = legacy_mods(game)
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let foreign: Vec<String> = foreign_thai_mods(game, false)
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let data = read_manifest(game);
    let mix = data
        .as_ref()
        .and_then(|d| d.options.as_ref())
        .map(InstallOptions::effective_font_mix);
    let compat = compat_status(game, mix.as_ref());

    let Some(data) = data else {
        let present: Vec<String> = OUR_MODS
            .iter()
            .filter(|m| game.mods_dir().join(m).exists())
            .map(|s| (*s).to_string())
            .collect();
        return Status {
            installed: !present.is_empty(),
            version: String::new(),
            options: None,
            installed_at: String::new(),
            percent: 0.0,
            mods: present,
            legacy_mods: legacy,
            foreign_mods: foreign,
            modified: Vec::new(),
            compat,
            game_version: String::new(),
            game_updated: false,
        };
    };

    if data.version.is_empty() && data.mods.is_empty() && data.files.is_empty() {
        return Status {
            installed: true,
            version: String::new(),
            options: None,
            installed_at: String::new(),
            percent: 0.0,
            mods: OUR_MODS.iter().map(|s| (*s).to_string()).collect(),
            legacy_mods: legacy,
            foreign_mods: foreign,
            modified: Vec::new(),
            compat,
            game_version: String::new(),
            game_updated: false,
        };
    }

    let installed_for = data.game_version.clone();
    let updated = if !installed_for.is_empty() && !game.version.is_empty() {
        installed_for != game.version
    } else if !data.game_fingerprint.is_empty() {
        let cur_fp = game_fingerprint(game);
        !cur_fp.is_empty() && cur_fp != data.game_fingerprint
    } else {
        false
    };

    let modified = modified_files(game, &data.files);
    Status {
        installed: true,
        version: data.version,
        options: data.options,
        installed_at: data.installed_at,
        percent: data.percent,
        mods: data.mods,
        legacy_mods: legacy,
        foreign_mods: foreign,
        modified,
        compat,
        game_version: installed_for,
        game_updated: updated,
    }
}

fn check_writable(dir: &Path) -> Result<(), InstallerError> {
    fs::create_dir_all(dir).map_err(|err| {
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            InstallerError::Message(format!("ไม่มีสิทธิ์เขียนไฟล์ลงโฟลเดอร์ {}", dir.display()))
        } else {
            InstallerError::Io(err)
        }
    })?;
    let probe = dir.join(".thai_write_test");
    fs::write(&probe, b"ok").map_err(|err| {
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            InstallerError::Message(format!("ไม่มีสิทธิ์เขียนไฟล์ลงโฟลเดอร์ {}", dir.display()))
        } else {
            InstallerError::Io(err)
        }
    })?;
    let _ = fs::remove_file(&probe);
    Ok(())
}

fn check_not_in_use(game: &GameInfo, names: &[String]) -> Result<(), InstallerError> {
    let mods = game.mods_dir();
    for name in names {
        for path in walk_files(&mods.join(name)) {
            if let Err(err) = OpenOptions::new().append(true).open(&path) {
                if err.kind() == std::io::ErrorKind::PermissionDenied {
                    let fname = path.file_name().unwrap_or_default().to_string_lossy();
                    return Err(InstallerError::Message(format!(
                        "ไฟล์ {fname} ใน {name} ถูกโปรแกรมอื่นเปิดอยู่ (เช่นตัวเกม)\nให้ปิดเกมก่อนแล้วกดติดตั้งอีกครั้ง"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn remove_our_mods(game: &GameInfo, also: &[String]) -> Result<(), InstallerError> {
    let mut names = Vec::new();
    for n in our_folders(game).into_iter().chain(also.iter().cloned()) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    check_not_in_use(game, &names)?;
    let mods = game.mods_dir();
    for name in names {
        let target = mods.join(&name);
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
    }
    Ok(())
}

fn supported_game(opts: &InstallOptions) -> Result<GameInfo, InstallerError> {
    opts.validate()?;
    let game = identify(Path::new(&opts.game_path), "");
    if !game.supported() {
        return Err(InstallerError::Message(format!(
            "ไม่รองรับเกมในโฟลเดอร์นี้: {}",
            game.label()
        )));
    }
    tracing::info!(path = ?game.path, version = %if game.version.is_empty() { "?" } else { &game.version }, "supported game");
    if !game.stale_content.is_empty() {
        tracing::warn!(dirs = %game.stale_content.join(", "), "leftover 4.x content folders");
    }
    Ok(game)
}

fn compat_source_ready(
    game: &GameInfo,
    key: &str,
    opts: &InstallOptions,
    settings: &HashMap<String, ModSetting>,
) -> bool {
    let Some(mod_def) = get_compat_mod(key) else {
        return false;
    };
    if !crate::compat::game_parts(&game.mods_dir(), &mod_def, settings).is_empty() {
        return true;
    }
    opts.compat_sources
        .get(key)
        .is_some_and(|s| !s.is_empty() && Path::new(s).exists())
}

fn confirm_compat<F>(
    game: &GameInfo,
    opts: &InstallOptions,
    confirm: &mut F,
) -> Result<Vec<String>, InstallerError>
where
    F: FnMut(&str) -> bool,
{
    let settings = mods_settings::read(Some(&game.path));
    let ours: HashSet<String> = our_folders(game).into_iter().collect();
    let mut keys = Vec::new();
    for key in &opts.compat {
        let Some(mod_def) = get_compat_mod(key) else {
            continue;
        };
        if !compat_source_ready(game, key, opts, &settings) {
            return Err(InstallerError::Message(format!(
                "เปิดแพตช์ {} ไว้ แต่ยังไม่พบ {} ในโฟลเดอร์ mods และยังไม่ได้เลือกไฟล์ต้นทาง\nให้ติดตั้ง {} หรือเลือกไฟล์ zip ก่อน",
                mod_def.label, mod_def.label, mod_def.label
            )));
        }
        let others: Vec<String> = installed_patches(&game.mods_dir(), &mod_def)
            .into_keys()
            .filter(|p| !ours.contains(p))
            .collect();
        if !others.is_empty() {
            let prompt = format!(
                "มีแพตช์ {} ติดตั้งไว้แล้ว ({}) เช่นผ่าน Mod Manager\nจะติดตั้งแพตช์จากโปรแกรมนี้อีกชุดหรือไม่? (ควรใช้ชุดเดียว)",
                mod_def.label,
                others.join(", ")
            );
            if !confirm(&prompt) {
                continue;
            }
        }
        keys.push(key.clone());
    }
    Ok(keys)
}

fn require_compat_sources(game: &GameInfo, opts: &InstallOptions) -> Result<Vec<String>, InstallerError> {
    let settings = mods_settings::read(Some(&game.path));
    for key in &opts.compat {
        let Some(mod_def) = get_compat_mod(key) else {
            continue;
        };
        if !compat_source_ready(game, key, opts, &settings) {
            return Err(InstallerError::Message(format!(
                "เปิดแพตช์ {} ไว้ แต่ยังไม่พบ {} ในโฟลเดอร์ mods และยังไม่ได้เลือกไฟล์ต้นทาง\nให้ติดตั้ง {} หรือเลือกไฟล์ zip ก่อน",
                mod_def.label, mod_def.label, mod_def.label
            )));
        }
    }
    Ok(opts.compat.clone())
}

fn build_patches(
    game: &GameInfo,
    opts: &InstallOptions,
    staging: &Path,
    report: &mut InstallReport,
    progress: ProgressCallback<'_>,
    cancel: &CancelToken,
) -> Result<(), InstallerError> {
    let settings = mods_settings::read(Some(&game.path));
    let total = opts.compat.len();
    for (i, key) in opts.compat.iter().enumerate() {
        cancel.check()?;
        let Some(mod_def) = get_compat_mod(key) else {
            continue;
        };
        let extra = opts.compat_sources.get(key).map(Path::new);
        let part = scaled(progress, i as f32 / total as f32, (i + 1) as f32 / total as f32);
        part(0.0, &format!("ทำแพตช์ภาษาไทยสำหรับ {}...", mod_def.label));
        let install_logo = opts.thai_logo && logo_available();
        let mix = opts.effective_font_mix();
        let sources = open_sources(mod_def.clone(), Some(&game.mods_dir()), extra, &settings)?;
        let (files, warnings) = patch_files(&sources, &mix, install_logo, &part)?;
        let info = patch_info(&sources, &mix, install_logo)?;
        write_mod_content(&staging.join(mod_def.patch).join("content"), &files)?;
        write_patch_info(&staging.join(mod_def.patch), &info)?;
        report.mods.push(mod_def.patch.to_string());
        report.warnings.extend(warnings);
        if mods_settings::disabled(mod_def.patch, &settings) {
            report.warnings.push(format!(
                "{} ถูกปิดอยู่ใน Mod Manager / mods.settings ให้เปิดก่อนเข้าเกม",
                mod_def.patch
            ));
        }
        let source_names: Vec<String> = info.sources.keys().cloned().collect();
        let ahead = mods_settings::loses_to(mod_def.patch, &source_names, &settings);
        if !ahead.is_empty() {
            report.warnings.push(format!(
                "ใน mods.settings {} โหลดก่อน {} ให้ตั้ง Priority ของ {} ใน Mod Manager ให้เลขน้อยกว่า (เช่น 0)",
                ahead.join(", "),
                mod_def.patch,
                mod_def.patch
            ));
        }
    }
    Ok(())
}

fn build_mods(
    game: &GameInfo,
    opts: &InstallOptions,
    staging: &Path,
    report: &mut InstallReport,
    progress: ProgressCallback<'_>,
    force_download: bool,
    cancel: &CancelToken,
) -> Result<(), InstallerError> {
    cancel.check()?;
    if base_strings_modified(game) {
        report.warnings.push(
            "ไฟล์ข้อความของตัวเกมถูกโปรแกรมเก่าแก้ไขไว้ แนะนำให้ใช้ Verify integrity of game files ใน Steam/GOG".to_string(),
        );
    }

    let p_dl = scaled(progress, 0.0, 0.38);
    let tr = get_translations(force_download, true, &p_dl)?;
    cancel.check()?;
    report.source = tr.source.clone();
    report.fetched = tr.age_text();

    let p_custom = scaled(progress, 0.38, 0.45);
    let mut overrides = merged_overrides(&opts.custom_sheets, force_download, &p_custom);
    overrides.apply_rework_priority(&tr);
    cancel.check()?;
    report.custom = overrides.strings.len();

    let p_text = scaled(progress, 0.45, 0.75);
    let text = build_texts(
        game,
        &tr.thai,
        opts,
        &p_text,
        Some(&tr.by_text),
        &overrides,
    )?;
    cancel.check()?;
    report.translated = text.translated;
    report.total = text.total;
    if !text.skipped.is_empty() {
        let names: Vec<String> = text
            .skipped
            .iter()
            .map(|p| {
                p.strip_prefix(&game.path)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        report.warnings.push(format!(
            "ข้ามไฟล์ข้อความของเกมที่อ่านไม่ได้ ({}) ข้อความบางส่วนอาจไม่แปล แนะนำให้ใช้ Verify integrity of game files ใน Steam/GOG แล้วติดตั้งใหม่",
            names.join(", ")
        ));
    }

    progress(0.78, "เตรียมฟอนต์และซับ Storybook...");
    let text_content = staging.join(MOD_TEXT).join("content");
    fs::create_dir_all(&text_content)?;
    for (name, data) in &text.files {
        fs::write(text_content.join(name), data)?;
    }
    report.mods.push(MOD_TEXT.to_string());

    let our_set: HashSet<String> = our_folders(game).into_iter().collect();
    let compat_set: HashSet<String> = opts.compat.iter().cloned().collect();
    let leave: HashSet<String> = patched_paths(
        &game.mods_dir(),
        &mods_settings::read(Some(&game.path)),
        &compat_set,
        &our_set,
    );
    if !leave.is_empty() {
        tracing::info!(count = leave.len(), "leaving files to patched UI mods");
    }

    let mix = opts.effective_font_mix();
    let mut gui_files = font_files_mixed(&mix)?;
    let p_layout = scaled(progress, 0.78, 0.80);
    match panel_files_with_mix(&game.content0(), &mix, &p_layout) {
        Ok(panels) => gui_files.extend(panels),
        Err(err) => {
            tracing::warn!(%err, "panel layout skipped");
            let detail = err.to_string();
            if detail.contains("decompress") || detail.contains("short read") {
                report.warnings.push(
                    "อ่านไฟล์ GUI ของเกมไม่สำเร็จ จึงข้ามการจัดรูปแบบข้อความในหน้าภารกิจ/บันทึก — ลอง Verify integrity of game files ใน Steam/GOG แล้วติดตั้งใหม่ (ข้อความภาษาไทยยังใช้งานได้ปกติ)".to_string(),
                );
            } else {
                report.warnings.push(
                    "ไฟล์หน้าภารกิจ/บันทึกของเกมเวอร์ชันนี้ไม่ตรงกับที่รองรับ จึงข้ามการจัดรูปแบบข้อความ (ข้อความภาษาไทยยังใช้งานได้ปกติ)".to_string(),
                );
            }
        }
    }
    match credits_files(&game.content0()) {
        Ok(csvs) => gui_files.extend(csvs),
        Err(err) => tracing::warn!(%err, "game credits skipped"),
    }
    cancel.check()?;
    let gui_filtered: Vec<_> = gui_files
        .into_iter()
        .filter(|f| !leave.contains(&f.path))
        .collect();
    if !gui_filtered.is_empty() {
        write_mod_content(&staging.join(MOD_FONT).join("content"), &gui_filtered)?;
        report.mods.push(MOD_FONT.to_string());
    }

    if opts.storybook {
        write_mod_content(
            &staging.join(MOD_STORY).join("content"),
            &storybook_files(&opts.slot)?,
        )?;
        match build_recap_menu_script(&game.content0()) {
            Ok((rel, data)) => {
                let target = staging.join(MOD_STORY).join("content").join(rel);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(target, data)?;
            }
            Err(err) => {
                tracing::warn!(%err, "recap script skipped");
                report.warnings.push(
                    "ข้ามการแปลซับฉากก่อนเมนู (สคริปต์/ไฟล์วิดีโอของเกมไม่ตรง) — คัตซีน Storybook อื่นยังเป็นไทย".to_string(),
                );
            }
        }
        report.mods.push(MOD_STORY.to_string());
    }
    cancel.check()?;

    if opts.subtitle_style {
        progress(0.85, "ปรับ script สีและขนาดซับ...");
        let sopts = ScriptOptions {
            color1: opts.color1.clone(),
            color2: opts.color2.clone(),
            size1: opts.size1,
            size2: opts.size2,
            speaker_colors: opts.speaker_colors,
            speaker_color_geralt: opts.speaker_color_geralt.clone(),
            speaker_color_ciri: opts.speaker_color_ciri.clone(),
            speaker_color_other: opts.speaker_color_other.clone(),
            sub_x: opts.sub_x,
            sub_y: opts.sub_y,
            sub_width: opts.sub_width,
            dialog_x: opts.dialog_x,
            dialog_y: opts.dialog_y,
            choice_x: opts.choice_x,
            choice_y: opts.choice_y,
            choice_scale: opts.choice_scale,
            show_speaker_dialog: opts.show_speaker_dialog,
            show_speaker_sub: opts.show_speaker_sub,
        };
        match build_scripts(&game.script_modules(), &sopts) {
            Ok(scripts) => {
                let target = staging.join(MOD_SCRIPT).join("content").join(MODULES_REL);
                fs::create_dir_all(&target)?;
                for (name, data) in scripts {
                    fs::write(target.join(name), data)?;
                }
                report.mods.push(MOD_SCRIPT.to_string());
                let overlaps = script_overlaps(game);
                if !overlaps.is_empty() {
                    report.warnings.push(format!(
                        "mod อื่นแก้ script ซับไฟล์เดียวกัน ({}) เกมอาจขึ้น error ตอนคอมไพล์ script ให้รวมด้วย Script Merger หรือเอาเครื่องหมายออกจาก \"ปรับสีและขนาดซับ\" แล้วติดตั้งใหม่",
                        overlaps.join("; ")
                    ));
                }
            }
            Err(err) => {
                tracing::warn!(%err, "script patch skipped");
                report.warnings.push(
                    "script ของเกมเวอร์ชันนี้ไม่ตรงกับที่รองรับ จึงข้ามการปรับสี/ขนาดซับ (ข้อความภาษาไทยยังใช้งานได้ปกติ)".to_string(),
                );
            }
        }
    }
    cancel.check()?;

    if opts.thai_logo && logo_available() {
        let p_logo = scaled(progress, 0.87, 0.90);
        match logo_files(&game.content0(), &p_logo) {
            Ok(files) => {
                let filtered: Vec<_> = files
                    .into_iter()
                    .filter(|f| !leave.contains(&f.path))
                    .collect();
                if !filtered.is_empty() {
                    progress(0.90, "บีบอัดไฟล์เมนูที่มีโลโก้ภาษาไทย...");
                    write_mod_content(&staging.join(MOD_LOGO).join("content"), &filtered)?;
                    report.mods.push(MOD_LOGO.to_string());
                }
            }
            Err(err) => {
                tracing::warn!(%err, "thai logo skipped");
                report.warnings.push(
                    "ไฟล์เมนูของเกมเวอร์ชันนี้ไม่ตรงกับที่รองรับ จึงข้ามการเปลี่ยนโลโก้เป็นภาษาไทย (ข้อความภาษาไทยยังใช้งานได้ปกติ)".to_string(),
                );
            }
        }
    }
    cancel.check()?;

    if !opts.compat.is_empty() {
        let p_compat = scaled(progress, 0.90, 0.93);
        build_patches(game, opts, staging, report, &p_compat, cancel)?;
    }
    cancel.check()?;

    let percent_rounded = (report.percent() * 100.0).round() / 100.0;
    let manifest = ManifestData {
        version: VERSION.to_string(),
        installed_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        edition: game.edition.clone(),
        game_version: game.version.clone(),
        game_fingerprint: game_fingerprint(game),
        options: Some(opts.clone()),
        mods: report.mods.clone(),
        translated: report.translated,
        total: report.total,
        percent: percent_rounded,
        translation_source: report.source.clone(),
        files: file_hashes(staging, &report.mods),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    fs::write(staging.join(MOD_TEXT).join(MANIFEST), manifest_json)?;
    Ok(())
}

struct StagingGuard(PathBuf);
impl StagingGuard {
    fn new() -> std::io::Result<Self> {
        let p = std::env::temp_dir().join(format!(
            "thaiw3_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&p)?;
        Ok(Self(p))
    }
}
impl Drop for StagingGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Install or update the Thai mod directly into the game's `mods/` directory.
pub fn install_cancellable<F>(
    opts: &InstallOptions,
    progress: ProgressCallback<'_>,
    mut confirm: F,
    force_download: bool,
    cancel: &CancelToken,
) -> Result<InstallReport, InstallerError>
where
    F: FnMut(&str) -> bool,
{
    let game = supported_game(opts)?;
    let mut report = InstallReport::default();
    check_writable(&game.mods_dir())?;

    let old = legacy_mods(&game);
    if !old.is_empty() {
        let names: Vec<String> = old
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let joined = names.join(", ");
        if confirm(&format!(
            "พบ mod ภาษาไทยตัวเก่าของ w3tu ({joined}) ซึ่งจะทำงานชนกับตัวใหม่\nต้องการลบออกหรือไม่?"
        )) {
            for p in &old {
                fs::remove_dir_all(p)?;
            }
        } else {
            report.warnings.push(format!(
                "ยังมี mod ไทยตัวเก่า ({joined}) อยู่ อาจทำให้แสดงผลผิดพลาด"
            ));
        }
    }

    let renamed = renamed_our_mods(&game);
    if !renamed.is_empty() {
        let names: Vec<String> = renamed
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let joined = names.join(", ");
        if confirm(&format!(
            "พบโฟลเดอร์ mod ภาษาไทยที่ถูกเปลี่ยนชื่อไว้ ({joined})\nซึ่งจะทำงานทับกับไฟล์ที่ติดตั้งใหม่ ต้องการลบออกหรือไม่?"
        )) {
            check_not_in_use(&game, &names)?;
            for p in &renamed {
                fs::remove_dir_all(p)?;
            }
        } else {
            report.warnings.push(format!(
                "ยังมีโฟลเดอร์ mod ภาษาไทยที่ถูกเปลี่ยนชื่อไว้ ({joined}) อยู่ อาจทำให้ทับซ้อนกับไฟล์ที่ติดตั้งใหม่"
            ));
        }
    }

    progress(0.0, "ตรวจหา mod ภาษาไทยตัวอื่น...");
    let foreign = foreign_thai_mods(&game, true);
    if !foreign.is_empty() {
        let names: Vec<String> = foreign
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        let joined = names.join(", ");
        if confirm(&format!(
            "พบ mod ภาษาไทยจากที่อื่น ({joined}) เช่น ThaiLanguage Remastered จาก Nexus\nซึ่งจะทับข้อความและซับของตัวนี้ ทำให้ภาษาไทยแสดงเพี้ยน\nต้องการย้ายออกไปไว้ที่โฟลเดอร์ {DISABLED_DIR} ในโฟลเดอร์เกมหรือไม่? (ย้ายกลับเองได้)"
        )) {
            let target = disable_mods(&game, &foreign)?;
            report.warnings.push(format!(
                "ย้าย mod ไทยจากที่อื่น ({joined}) ไปไว้ที่ {} แล้ว",
                target.display()
            ));
        } else {
            report.warnings.push(format!(
                "ยังมี mod ไทยจากที่อื่น ({joined}) อยู่ในโฟลเดอร์ mods ภาษาไทยจะแสดงเพี้ยน"
            ));
        }
    }

    let confirmed_compat = confirm_compat(&game, opts, &mut confirm)?;
    let mut effective_opts = opts.clone();
    effective_opts.compat = confirmed_compat.clone();
    report.compat = confirmed_compat;

    let staging = StagingGuard::new()?;
    build_mods(
        &game,
        &effective_opts,
        &staging.0,
        &mut report,
        progress,
        force_download,
        cancel,
    )?;

    cancel.check()?;
    progress(0.93, "คัดลอกไฟล์ลงโฟลเดอร์ mods...");
    let also: Vec<String> = report
        .mods
        .iter()
        .filter(|m| patch_mod_names().contains(&m.as_str()))
        .cloned()
        .collect();
    remove_our_mods(&game, &also)?;
    for name in &report.mods {
        copy_dir_all(&staging.0.join(name), &game.mods_dir().join(name))?;
    }
    tracing::info!(
        mods = %report.mods.join(", "),
        dir = ?game.mods_dir(),
        percent = report.percent(),
        "installed mods"
    );
    progress(1.0, "ติดตั้งเสร็จแล้ว");
    Ok(report)
}

pub fn install<F>(
    opts: &InstallOptions,
    progress: ProgressCallback<'_>,
    confirm: F,
    force_download: bool,
) -> Result<InstallReport, InstallerError>
where
    F: FnMut(&str) -> bool,
{
    let cancel = CancelToken::new();
    install_cancellable(opts, progress, confirm, force_download, &cancel)
}

pub fn export_readme_text(game: &GameInfo, mods: &[String], slot: &str) -> String {
    let folders = mods
        .iter()
        .map(|m| format!("   - {m}"))
        .collect::<Vec<_>>()
        .join("\n");
    let language = if slot == SLOT_EN { "English" } else { "ไทย" };
    let now = Local::now().format("%Y-%m-%d %H:%M");
    let mut text = format!(
        "ไฟล์ภาษาไทย The Witcher 3 สร้างโดย ThaiW3Setup v{VERSION} เมื่อ {now}\n\n\
         วิธีติดตั้ง\n\
         1. ปิดเกมก่อน\n\
         2. เปิดโฟลเดอร์เกม (โฟลเดอร์ที่มี bin และ content อยู่ข้างใน)\n   {}\n\
         3. ถ้ายังไม่มีโฟลเดอร์ชื่อ mods ให้สร้างขึ้นมา\n\
         4. ถ้าในโฟลเดอร์ mods มีโฟลเดอร์ modThai... อยู่แล้ว ให้ลบออกก่อน\n\
         5. คัดลอกโฟลเดอร์ต่อไปนี้ทั้งหมดไปไว้ในโฟลเดอร์ mods\n{folders}\n\
         6. เข้าเกมแล้วตั้งค่า > ภาษา > ภาษาข้อความเป็น {language}\n\n\
         ถอนการติดตั้ง: ลบโฟลเดอร์ modThai... ออกจากโฟลเดอร์ mods ของเกม\n",
        game.path.display()
    );
    for m in compat_mods() {
        if mods.iter().any(|x| x == m.patch) {
            text.push_str(&format!(
                "\n{} คือแพตช์ภาษาไทยสำหรับ {} สร้างจาก {} ที่อยู่ในเกมตอนนี้\n\
                 ต้องติดตั้ง {} ชุดเดียวกันไว้ก่อน และต้องสร้างไฟล์ใหม่ทุกครั้งที่อัปเดต {}\n\
                 ถ้าใช้ Mod Manager ให้ตั้ง Priority ของ {} ให้เลขน้อยกว่า {}\n",
                m.patch, m.label, m.label, m.label, m.label, m.patch, m.label
            ));
        }
    }
    text
}

fn check_existing_conflicts(game: &GameInfo, report: &mut InstallReport, deep: bool) {
    let old = legacy_mods(game);
    if !old.is_empty() {
        let names = old
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(", ");
        report.warnings.push(format!(
            "พบ mod ภาษาไทยตัวเก่าของ w3tu ({names}) ในโฟลเดอร์ mods ของเกม ให้ลบออกก่อนคัดลอก ไม่งั้นจะทำงานชนกัน"
        ));
    }
    let renamed = renamed_our_mods(game);
    if !renamed.is_empty() {
        let names = renamed
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(", ");
        report.warnings.push(format!(
            "พบโฟลเดอร์ mod ภาษาไทยที่ถูกเปลี่ยนชื่อ ({names}) ในโฟลเดอร์ mods ของเกม ให้ลบออกก่อนคัดลอก ไม่งั้นจะทำงานทับซ้อนกับไฟล์ใหม่"
        ));
    }
    let foreign = foreign_thai_mods(game, deep);
    if !foreign.is_empty() {
        let names = foreign
            .iter()
            .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(", ");
        report.warnings.push(format!(
            "พบ mod ภาษาไทยจากที่อื่น ({names}) ในโฟลเดอร์ mods ของเกม ให้ย้ายออกก่อนคัดลอก ไม่งั้นภาษาไทยจะแสดงเพี้ยน"
        ));
    }
}

fn write_utf8_bom(path: &Path, text: &str) -> std::io::Result<()> {
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend_from_slice(text.as_bytes());
    fs::write(path, bytes)
}

pub fn export(
    opts: &InstallOptions,
    out_dir: &Path,
    progress: ProgressCallback<'_>,
    force_download: bool,
    cancel: &CancelToken,
) -> Result<InstallReport, InstallerError> {
    let game = supported_game(opts)?;
    let compat = require_compat_sources(&game, opts)?;
    let mut effective_opts = opts.clone();
    effective_opts.compat = compat.clone();

    let target = out_dir.join(EXPORT_DIR);
    check_writable(&target)?;

    let mut report = InstallReport {
        output: target.display().to_string(),
        compat,
        ..Default::default()
    };
    progress(0.0, "ตรวจหา mod ภาษาไทยตัวอื่น...");
    check_existing_conflicts(&game, &mut report, true);

    let staging = StagingGuard::new()?;
    build_mods(
        &game,
        &effective_opts,
        &staging.0,
        &mut report,
        progress,
        force_download,
        cancel,
    )?;

    cancel.check()?;
    progress(0.93, &format!("คัดลอกไฟล์ไปที่ {}...", target.display()));
    for &name in OUR_MODS {
        let p = target.join(name);
        if p.exists() {
            fs::remove_dir_all(p)?;
        }
    }
    for name in patch_mod_names() {
        let p = target.join(name);
        if p.exists() {
            fs::remove_dir_all(p)?;
        }
    }
    for name in &report.mods {
        copy_dir_all(&staging.0.join(name), &target.join(name))?;
    }
    let readme = export_readme_text(&game, &report.mods, &opts.slot);
    write_utf8_bom(&target.join(EXPORT_README), &readme)?;
    progress(1.0, "สร้างไฟล์เสร็จแล้ว");
    Ok(report)
}

pub fn export_zip(
    opts: &InstallOptions,
    out_dir: &Path,
    progress: ProgressCallback<'_>,
    force_download: bool,
    cancel: &CancelToken,
) -> Result<InstallReport, InstallerError> {
    let game = supported_game(opts)?;
    let compat = require_compat_sources(&game, opts)?;
    let mut effective_opts = opts.clone();
    effective_opts.compat = compat.clone();

    check_writable(out_dir)?;
    let target = out_dir.join(EXPORT_ZIP);
    let mut report = InstallReport {
        compat,
        ..Default::default()
    };
    progress(0.0, "ตรวจหา mod ภาษาไทยตัวอื่น...");
    check_existing_conflicts(&game, &mut report, true);

    let staging = StagingGuard::new()?;
    build_mods(
        &game,
        &effective_opts,
        &staging.0,
        &mut report,
        progress,
        force_download,
        cancel,
    )?;

    cancel.check()?;
    progress(0.93, &format!("สร้างไฟล์ {EXPORT_ZIP}..."));
    let readme = export_readme_text(&game, &report.mods, &opts.slot);
    let file = File::create(&target)?;
    let mut zip = ZipWriter::new(file);
    let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    zip.start_file(EXPORT_README, zip_opts)?;
    zip.write_all(&[0xef, 0xbb, 0xbf])?;
    zip.write_all(readme.as_bytes())?;

    for name in &report.mods {
        let mod_root = staging.0.join(name);
        for f in walk_files(&mod_root) {
            let rel = f
                .strip_prefix(&mod_root)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace('\\', "/");
            zip.start_file(format!("mods/{name}/{rel}"), zip_opts)?;
            zip.write_all(&fs::read(&f)?)?;
        }
    }
    zip.finish()?;

    report.output = target.display().to_string();
    progress(1.0, "สร้างไฟล์เสร็จแล้ว");
    Ok(report)
}

pub fn check_coverage(
    opts: &InstallOptions,
    progress: ProgressCallback<'_>,
) -> Result<InstallReport, InstallerError> {
    let game = identify(Path::new(&opts.game_path), "");
    if !game.supported() {
        return Err(InstallerError::Message(format!(
            "ไม่รองรับเกมในโฟลเดอร์นี้: {}",
            game.label()
        )));
    }
    let mut report = InstallReport::default();
    let p_dl = scaled(progress, 0.0, 0.8);
    let tr = get_translations(true, true, &p_dl)?;
    report.source = tr.source.clone();
    report.fetched = tr.age_text();

    let p_custom = scaled(progress, 0.8, 0.95);
    let mut overrides = merged_overrides(&opts.custom_sheets, true, &p_custom);
    overrides.apply_rework_priority(&tr);
    report.custom = overrides.strings.len();

    let (translated, total) = coverage(&game, &tr.thai, Some(&tr.by_text), &overrides)?;
    report.translated = translated;
    report.total = total;
    progress(1.0, "เช็คคำแปลล่าสุดเสร็จแล้ว");
    Ok(report)
}

pub fn export_patch_zip(
    opts: &InstallOptions,
    key: &str,
    out_dir: &Path,
    source: Option<&Path>,
    progress: ProgressCallback<'_>,
) -> Result<InstallReport, InstallerError> {
    opts.validate()?;
    let mod_def = get_compat_mod(key)
        .ok_or_else(|| InstallerError::Message(format!("ไม่รู้จักแพตช์ {key}")))?;
    let (mods_dir_buf, settings) = if !opts.game_path.is_empty() {
        let g = identify(Path::new(&opts.game_path), "");
        if g.supported() {
            let s = mods_settings::read(Some(&g.path));
            (Some(g.mods_dir()), s)
        } else {
            (None, HashMap::new())
        }
    } else {
        (None, HashMap::new())
    };

    let mut report = InstallReport {
        mods: vec![mod_def.patch.to_string()],
        ..Default::default()
    };

    let sources = open_sources(mod_def.clone(), mods_dir_buf.as_deref(), source, &settings)?;
    report.source = sources.origin.clone();
    let install_logo = opts.thai_logo && logo_available();
    let mix = opts.effective_font_mix();
    let p_patch = scaled(progress, 0.0, 0.85);
    let (files, warnings) = patch_files(&sources, &mix, install_logo, &p_patch)?;
    report.warnings = warnings;
    let info = patch_info(&sources, &mix, install_logo)?;

    let zip_name = mod_def.zip_name();
    progress(0.9, &format!("สร้างไฟล์ {zip_name}..."));
    check_writable(out_dir)?;
    let target = out_dir.join(&zip_name);

    let staging = StagingGuard::new()?;
    let folder = staging.0.join("mods").join(mod_def.patch);
    write_mod_content(&folder.join("content"), &files)?;
    write_patch_info(&folder, &info)?;
    write_utf8_bom(&staging.0.join(PATCH_README), &patch_readme(&mod_def, &info))?;

    let file = File::create(&target)?;
    let mut zip = ZipWriter::new(file);
    let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for f in walk_files(&staging.0) {
        let rel = f
            .strip_prefix(&staging.0)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(rel, zip_opts)?;
        zip.write_all(&fs::read(&f)?)?;
    }
    zip.finish()?;

    report.output = target.display().to_string();
    progress(1.0, &format!("สร้างไฟล์ {zip_name} เสร็จแล้ว"));
    Ok(report)
}

pub fn uninstall(game_path: &Path) -> Result<Vec<String>, InstallerError> {
    let game = identify(game_path, "");
    let mods = game.mods_dir();
    let removed: Vec<String> = our_folders(&game)
        .into_iter()
        .filter(|n| mods.join(n).exists())
        .collect();
    remove_our_mods(&game, &[])?;
    let _ = noop;
    tracing::info!(
        removed = %if removed.is_empty() { "-".to_string() } else { removed.join(", ") },
        dir = ?mods,
        "uninstalled mods"
    );
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_detect::{EDITION_REMASTERED, XBOX_BIN};
    use crate::w3strings::{VERSION_UTF8};

    fn temp_game(name: &str, xbox: bool) -> GameInfo {
        let p = std::env::temp_dir().join(format!(
            "thaiw3_inst_{name}_{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(p.join("content/content0")).unwrap();
        if xbox {
            fs::create_dir_all(p.join("bin").join(XBOX_BIN)).unwrap();
        } else {
            fs::create_dir_all(p.join("bin/x64_dx12")).unwrap();
            fs::write(p.join("bin/x64_dx12/witcher3.exe"), b"").unwrap();
        }
        GameInfo {
            path: p,
            edition: EDITION_REMASTERED.to_string(),
            store: "Steam".to_string(),
            notes: Vec::new(),
            version: if xbox {
                String::new()
            } else {
                "5.0.17.31492".to_string()
            },
            stale_content: Vec::new(),
            loose_content: Vec::new(),
        }
    }

    #[test]
    fn conflicts_foreign_renamed_modified_and_disable() {
        let game = temp_game("conflicts", false);
        let mods = game.mods_dir();
        let hud = Path::new("content/scripts/game/gui/hud/modules");

        fs::create_dir_all(mods.join("modThaiLanguage").join(hud)).unwrap();
        fs::write(
            mods.join("modThaiLanguage").join(hud).join("hudModuleSubtitles.ws"),
            "x",
        )
        .unwrap();
        fs::create_dir_all(mods.join("modThaiFont/content")).unwrap();
        fs::write(mods.join("modThaiFont/content/blob0.bundle"), b"ours").unwrap();
        fs::create_dir_all(mods.join("mod000000ThaiDoubleSub").join(hud)).unwrap();
        fs::write(
            mods.join("mod000000ThaiDoubleSub").join(hud).join("hudModuleDialog.ws"),
            "x",
        )
        .unwrap();

        fs::create_dir_all(mods.join("modRenamedThai/content")).unwrap();
        let mut w = W3Strings::new("tr", VERSION_UTF8);
        for i in 1..400u32 {
            w.strings.insert(i, format!("ข้อความภาษาไทย {i}"));
        }
        w.keys.insert(1, 0x1234);
        w.save(&mods.join("modRenamedThai/content/tr.w3strings"))
            .unwrap();

        // Addon mod translations (IDs >= 2,000,000 or minority < 2M) must NOT be flagged
        fs::create_dir_all(mods.join("mod0000_GwentRemake_Thai/content")).unwrap();
        let mut wg = W3Strings::new("en", VERSION_UTF8);
        for i in 10_000_000..10_000_400u32 {
            wg.strings.insert(i, format!("การ์ดเกวนต์ {i}"));
        }
        wg.save(&mods.join("mod0000_GwentRemake_Thai/content/en.w3strings"))
            .unwrap();

        fs::create_dir_all(mods.join("modBrothersInArms/content")).unwrap();
        let mut wb = W3Strings::new("en", VERSION_UTF8);
        for i in 340_000..340_200u32 {
            wb.strings.insert(i, format!("ข้อความเก่า {i}"));
        }
        for i in 2_110_000..2_110_800u32 {
            wb.strings.insert(i, format!("ข้อความใหม่ {i}"));
        }
        wb.save(&mods.join("modBrothersInArms/content/en.w3strings"))
            .unwrap();

        assert_eq!(
            foreign_thai_mods(&game, false)
                .into_iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["modThaiLanguage"]
        );
        assert!(strings_have_thai(
            &mods.join("modRenamedThai/content/tr.w3strings"),
            "tr"
        ));
        assert_eq!(
            foreign_thai_mods(&game, true)
                .into_iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["modRenamedThai", "modThaiLanguage"]
        );
        assert_eq!(
            renamed_our_mods(&game)
                .into_iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["mod000000ThaiDoubleSub"]
        );
        assert_eq!(
            script_overlaps(&game),
            vec![
                "mod000000ThaiDoubleSub (hudModuleDialog.ws)",
                "modThaiLanguage (hudModuleSubtitles.ws)"
            ]
        );

        let hashes = file_hashes(&mods, &[MOD_FONT.to_string()]);
        assert!(modified_files(&game, &hashes).is_empty());
        fs::write(
            mods.join("modThaiFont/content/blob0.bundle"),
            b"someone else's font",
        )
        .unwrap();
        assert_eq!(
            modified_files(&game, &hashes),
            vec!["modThaiFont/content/blob0.bundle"]
        );

        fs::create_dir_all(game.path.join(DISABLED_DIR).join("modThaiLanguage")).unwrap();
        let foreign = foreign_thai_mods(&game, true);
        let disabled_dir = disable_mods(&game, &foreign).unwrap();
        assert!(!mods.join("modThaiLanguage").exists());
        assert!(!mods.join("modRenamedThai").exists());
        assert!(disabled_dir.join("modRenamedThai").is_dir());

        let _ = fs::remove_dir_all(&game.path);
    }

    #[test]
    fn game_update_detection_version_and_fingerprint() {
        for (recorded, expected_updated) in [
            (Some("5.0.16.41566"), true),
            (Some("5.0.17.31492"), false),
            (None, false),
            (Some(""), false),
        ] {
            let game = temp_game("ver", false);
            fs::create_dir_all(game.mods_dir().join(MOD_TEXT)).unwrap();
            let mut obj = serde_json::json!({
                "version": "0.6.2",
                "installed_at": "2026-11-27 13:40",
                "mods": [MOD_TEXT],
                "files": {}
            });
            if let Some(rec) = recorded {
                obj["game_version"] = serde_json::Value::String(rec.to_string());
            }
            fs::write(
                game.mods_dir().join(MOD_TEXT).join(MANIFEST),
                serde_json::to_string(&obj).unwrap(),
            )
            .unwrap();
            let st = status(&game);
            assert!(st.installed);
            assert_eq!(st.game_updated, expected_updated);
            assert_eq!(st.game_version, recorded.unwrap_or(""));
            let _ = fs::remove_dir_all(&game.path);
        }

        // Xbox fingerprint check
        let xbox_game = temp_game("xbox_fp", true);
        fs::write(xbox_game.content0().join("en.w3strings"), b"v1-strings").unwrap();
        fs::write(xbox_game.path.join("content/metadata.store"), b"v1-meta").unwrap();
        let fp = game_fingerprint(&xbox_game);
        fs::create_dir_all(xbox_game.mods_dir().join(MOD_TEXT)).unwrap();
        let obj = serde_json::json!({
            "version": "0.6.2",
            "installed_at": "2026-11-27 13:40",
            "mods": [MOD_TEXT],
            "game_fingerprint": fp,
            "files": {}
        });
        fs::write(
            xbox_game.mods_dir().join(MOD_TEXT).join(MANIFEST),
            serde_json::to_string(&obj).unwrap(),
        )
        .unwrap();
        assert!(!status(&xbox_game).game_updated);
        fs::write(xbox_game.content0().join("en.w3strings"), b"v2-strings").unwrap();
        assert!(status(&xbox_game).game_updated);
        fs::write(xbox_game.content0().join("en.w3strings"), b"v1-strings").unwrap();
        assert!(!status(&xbox_game).game_updated);
        fs::write(xbox_game.path.join("content/metadata.store"), b"v2-meta-longer").unwrap();
        assert!(status(&xbox_game).game_updated);
        let _ = fs::remove_dir_all(&xbox_game.path);
    }
}
