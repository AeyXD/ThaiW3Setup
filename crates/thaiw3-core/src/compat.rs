//! Thai patches for other UI mods (starting with Ink and Iron).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;
use zip::ZipArchive;

use crate::assets::{font_files, glyph_aliases, FONT_PATH};
use crate::bundle::{iter_bundle, BundleError, BundleFile};
use crate::compat_text::{
    apply_translator, ink_and_iron_texts, ink_and_iron_titles, GWENT_OPPONENT_NAME_DTY,
    GWENT_PLAYER_NAME_DTY, GWENT_SCORE_DTY, MARK_Y_FACTOR_TO,
};
use crate::logo::{load_logo, patch_menu, LogoError, MENU_FILES};
use crate::mods_settings::{disabled, loses_to, ModSetting};
use crate::options::FontMix;
use crate::panel_layout::{
    mix_face_for_panel, restyle_panel_with_font, LayoutError, PANELS, ROW_PANELS, STARTUP_PANELS,
    TOOLTIP_PANELS,
};
use crate::progress::ProgressCallback;
use crate::swf_font::{
    alias_glyphs, embed_font_faces, merge_glyphs, FACE_BOOK, FACE_DIALOG, FACE_TITLE,
};
use crate::VERSION;

pub const PATCH_INFO: &str = "thai_patch.json";
pub const BUNDLE: &str = "blob0.bundle";
pub const MAKE_ZIP: &str = "สร้างไฟล์ zip ไว้ copy เอง...";

pub const MISSING: &str = "missing";
pub const NO_PATCH: &str = "no_patch";
pub const STALE: &str = "stale";
pub const PRIORITY: &str = "priority";
pub const DISABLED: &str = "disabled";
pub const OVERLAP: &str = "overlap";
pub const ORPHAN: &str = "orphan";
pub const OK: &str = "ok";

#[derive(Debug, Error)]
pub enum CompatError {
    #[error("{0}")]
    Message(String),
    #[error("Bundle error: {0}")]
    Bundle(#[from] BundleError),
    #[error("Layout error: {0}")]
    Layout(#[from] LayoutError),
    #[error("Logo error: {0}")]
    Logo(#[from] LogoError),
    #[error("Asset error: {0}")]
    Asset(#[from] crate::assets::AssetError),
    #[error("SWF error: {0}")]
    Swf(#[from] crate::swf_font::SwfFontError),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct Step {
    pub text: String,
    pub states: Vec<&'static str>,
}

#[derive(Debug, Clone)]
pub struct CompatMod {
    pub key: &'static str,
    pub label: &'static str,
    pub prefix: &'static str,
    pub patch: &'static str,
    pub url: &'static str,
    pub direct_steps: Vec<Step>,
    pub manager_steps: Vec<Step>,
    pub texts: HashMap<String, String>,
    pub titles: HashMap<String, String>,
}

impl CompatMod {
    pub fn zip_name(&self) -> String {
        let stripped = self.patch.strip_prefix("mod0000_").unwrap_or(self.patch);
        format!("{stripped}.zip")
    }

    pub fn owns(&self, folder: &str) -> bool {
        folder
            .to_lowercase()
            .starts_with(&self.prefix.to_lowercase())
    }
}

fn make_steps(label: &str, patch: &str, zip_name: &str) -> (Vec<Step>, Vec<Step>) {
    let direct = vec![
        Step {
            text: format!("ติดตั้ง {label} ลงเกมก่อน แล้วปิดเกม"),
            states: vec![MISSING],
        },
        Step {
            text: "เปิดสวิตช์แพตช์ แล้วกดติดตั้ง / อัปเดต".into(),
            states: vec![NO_PATCH, OVERLAP],
        },
        Step {
            text: format!("ตั้ง Priority ของ {patch} ให้เลขน้อยกว่า {label}"),
            states: vec![PRIORITY, DISABLED],
        },
        Step {
            text: format!("อัปเดต {label} หรือเปลี่ยนฟอนต์แล้ว ให้กดติดตั้ง / อัปเดตซ้ำ"),
            states: vec![STALE],
        },
    ];
    let manager = vec![
        Step {
            text: format!("ใน Mod Manager ติดตั้ง {label} ก่อน"),
            states: vec![MISSING],
        },
        Step {
            text: format!("กด \"{MAKE_ZIP}\" แล้วติดตั้ง {zip_name} ใน Mod Manager"),
            states: vec![NO_PATCH],
        },
        Step {
            text: format!("ตั้ง Priority ของ {patch} ให้เลขน้อยกว่า {label}"),
            states: vec![PRIORITY, DISABLED],
        },
        Step {
            text: "กลับมาที่โปรแกรมนี้แล้วกดติดตั้ง / อัปเดต".into(),
            states: vec![OVERLAP],
        },
        Step {
            text: format!("อัปเดต {label} แล้ว ให้สร้าง zip ใหม่แล้วติดตั้งทับ"),
            states: vec![STALE],
        },
    ];
    (direct, manager)
}

pub fn compat_mods() -> Vec<CompatMod> {
    let patch = "mod0000_ThaiPatch_InkAndIron";
    let label = "Ink and Iron - UI HUD";
    let zip_name = "ThaiPatch_InkAndIron.zip";
    let (direct_steps, manager_steps) = make_steps(label, patch, zip_name);
    vec![CompatMod {
        key: "inkandiron",
        label,
        prefix: "modInkAndIron",
        patch,
        url: "https://www.nexusmods.com/witcher3/mods/13111",
        direct_steps,
        manager_steps,
        texts: ink_and_iron_texts(),
        titles: ink_and_iron_titles(),
    }]
}

pub fn get_compat_mod(key: &str) -> Option<CompatMod> {
    compat_mods().into_iter().find(|m| m.key == key)
}

pub fn patch_mod_names() -> Vec<&'static str> {
    vec!["mod0000_ThaiPatch_InkAndIron"]
}

pub struct Sources {
    pub mod_def: CompatMod,
    pub origin: String,
    pub bundles: BTreeMap<String, PathBuf>,
    temp_dir: Option<PathBuf>,
}

impl Drop for Sources {
    fn drop(&mut self) {
        if let Some(ref tmp) = self.temp_dir {
            let _ = fs::remove_dir_all(tmp);
        }
    }
}

impl Sources {
    pub fn hashes(&self) -> Result<BTreeMap<String, String>, CompatError> {
        let mut out = BTreeMap::new();
        for (name, path) in &self.bundles {
            out.insert(name.clone(), file_sha1(path)?);
        }
        Ok(out)
    }
}

pub fn file_sha1(path: &Path) -> Result<String, std::io::Error> {
    let mut f = File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub fn game_parts(
    mods_dir: &Path,
    mod_def: &CompatMod,
    settings: &HashMap<String, ModSetting>,
) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    if !mods_dir.is_dir() {
        return out;
    }
    let Ok(rd) = fs::read_dir(mods_dir) else {
        return out;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let bundle = p.join("content").join(BUNDLE);
        if p.is_dir() && mod_def.owns(name) && bundle.is_file() && !disabled(name, settings) {
            out.insert(name.to_string(), bundle);
        }
    }
    out
}

pub fn bundle_paths<'a, I>(bundles: I) -> Result<HashSet<String>, BundleError>
where
    I: IntoIterator<Item = &'a PathBuf>,
{
    let mut names = HashSet::new();
    for bundle in bundles {
        let _ = iter_bundle(bundle, |n, _| {
            names.insert(n.to_string());
            false
        })?;
    }
    Ok(names)
}

pub fn patched_paths(
    mods_dir: &Path,
    settings: &HashMap<String, ModSetting>,
    patching: &HashSet<String>,
    ours: &HashSet<String>,
) -> HashSet<String> {
    let mut out = HashSet::new();
    for mod_def in compat_mods() {
        let parts = game_parts(mods_dir, &mod_def, settings);
        if parts.is_empty() {
            continue;
        }
        let has_external_patch = installed_patches(mods_dir, &mod_def)
            .keys()
            .any(|p| !ours.contains(p));
        if patching.contains(mod_def.key) || has_external_patch {
            if let Ok(paths) = bundle_paths(parts.values()) {
                out.extend(paths);
            }
        }
    }
    out
}

fn folder_parts(root: &Path, mod_def: &CompatMod) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    fn walk(dir: &Path, mod_def: &CompatMod, out: &mut BTreeMap<String, PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        children.sort();
        for p in children {
            if p.is_dir() {
                walk(&p, mod_def, out);
            } else if p.file_name().and_then(|s| s.to_str()) == Some(BUNDLE) {
                if let (Some(content_dir), Some(part_dir)) = (p.parent(), p.parent().and_then(|d| d.parent())) {
                    let is_content = content_dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("content"));
                    let part_name = part_dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if is_content && mod_def.owns(part_name) {
                        out.entry(part_name.to_string()).or_insert(p);
                    }
                }
            }
        }
    }
    walk(root, mod_def, &mut out);
    out
}

fn zip_parts(path: &Path, mod_def: &CompatMod, tmp: &Path) -> Result<BTreeMap<String, PathBuf>, CompatError> {
    let f = File::open(path)?;
    let mut zip = ZipArchive::new(f)?;
    let rx = Regex::new(&format!(
        r"(?i)(?:^|/)({}[^/]*)/content/{}$",
        regex::escape(mod_def.prefix),
        regex::escape(BUNDLE)
    ))
    .unwrap();

    let mut names: Vec<String> = (0..zip.len())
        .filter_map(|i| zip.by_index(i).ok().map(|e| e.name().to_string()))
        .collect();
    names.sort();

    let mut out = BTreeMap::new();
    for name in names {
        let norm = name.replace('\\', "/");
        let Some(cap) = rx.captures(&norm) else {
            continue;
        };
        let part = cap[1].to_string();
        if out.contains_key(&part) {
            continue;
        }
        let target = tmp.join(&part).join(BUNDLE);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut entry = zip.by_name(&name)?;
        let mut dst = File::create(&target)?;
        std::io::copy(&mut entry, &mut dst)?;
        out.insert(part, target);
    }
    Ok(out)
}

pub fn open_sources(
    mod_def: CompatMod,
    mods_dir: Option<&Path>,
    extra: Option<&Path>,
    settings: &HashMap<String, ModSetting>,
) -> Result<Sources, CompatError> {
    if let Some(mdir) = mods_dir {
        let parts = game_parts(mdir, &mod_def, settings);
        if !parts.is_empty() {
            return Ok(Sources {
                mod_def,
                origin: mdir.display().to_string(),
                bundles: parts,
                temp_dir: None,
            });
        }
    }
    let Some(path) = extra.filter(|p| !p.as_os_str().is_empty()) else {
        return Err(CompatError::Message(format!(
            "ไม่พบ {} ในโฟลเดอร์ mods ของเกม ให้เลือกไฟล์ zip หรือโฟลเดอร์ที่ดาวน์โหลดมา",
            mod_def.label
        )));
    };
    if path.is_dir() {
        let parts = folder_parts(path, &mod_def);
        if parts.is_empty() {
            return Err(CompatError::Message(format!(
                "ไม่พบไฟล์ของ {} ในโฟลเดอร์ {}",
                mod_def.label,
                path.display()
            )));
        }
        return Ok(Sources {
            mod_def,
            origin: path.display().to_string(),
            bundles: parts,
            temp_dir: None,
        });
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    if ext == "7z" || ext == "rar" {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        return Err(CompatError::Message(format!(
            "เปิดไฟล์ .{ext} ไม่ได้ ให้แตกไฟล์ {name} ก่อน แล้วเลือกโฟลเดอร์ที่แตกออกมาแทน"
        )));
    }
    if !path.is_file() {
        return Err(CompatError::Message(format!(
            "ไม่พบไฟล์ zip {}",
            path.display()
        )));
    }
    let tmp = std::env::temp_dir().join(format!(
        "thaiw3_compat_{}_{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(&tmp)?;
    let parts = zip_parts(path, &mod_def, &tmp)?;
    if parts.is_empty() {
        let _ = fs::remove_dir_all(&tmp);
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        return Err(CompatError::Message(format!(
            "ไม่พบไฟล์ของ {} ใน {name}",
            mod_def.label
        )));
    }
    Ok(Sources {
        mod_def,
        origin: path.display().to_string(),
        bundles: parts,
        temp_dir: Some(tmp),
    })
}

fn laid_out(path: &str) -> bool {
    STARTUP_PANELS.contains(&path)
        || (PANELS.iter().any(|p| path.starts_with(p)) && path.ends_with(".redswf"))
}

fn wanted(mod_def: &CompatMod, path: &str, thai_logo: bool, mix: &FontMix) -> bool {
    path == FONT_PATH
        || laid_out(path)
        || mix_face_for_panel(path, mix).is_some()
        || (thai_logo && MENU_FILES.contains(&path))
        || (!mod_def.texts.is_empty() && path.ends_with(".redswf"))
}

fn patch_one(
    mod_def: &CompatMod,
    path: &str,
    data: &[u8],
    mix: &FontMix,
    thai_logo: bool,
    logo: &OnceLock<Result<image::RgbaImage, LogoError>>,
) -> Result<Option<Vec<u8>>, CompatError> {
    if path == FONT_PATH {
        let donor = font_files(&mix.base)?;
        let merged = merge_glyphs(data, &donor[0].data)?;
        let aliased = alias_glyphs(&merged, &glyph_aliases())?;
        if !mix.is_mixed() {
            return Ok(Some(aliased));
        }
        let mut loaded: Vec<(&str, Vec<BundleFile>)> = Vec::new();
        for (face, slot) in [
            (FACE_DIALOG, &mix.dialog),
            (FACE_TITLE, &mix.title),
            (FACE_BOOK, &mix.book),
        ] {
            if let Some(ref key) = slot {
                loaded.push((face, font_files(key)?));
            }
        }
        let extras: Vec<(&str, &[u8])> = loaded
            .iter()
            .map(|(face, files)| (*face, files[0].data.as_slice()))
            .collect();
        return Ok(Some(embed_font_faces(&aliased, &extras)?));
    }
    let titles = if thai_logo && MENU_FILES.contains(&path) {
        Some(&mod_def.titles)
    } else {
        None
    };
    let has_texts = !mod_def.texts.is_empty() || titles.is_some();
    let is_layout = laid_out(path);
    let font_face = mix_face_for_panel(path, mix);
    let mut out: Option<Vec<u8>> = None;
    if has_texts || is_layout || font_face.is_some() {
        let rewriter = |body: &[u8]| apply_translator(body, &mod_def.texts, titles);
        let res = restyle_panel_with_font(
            data,
            ROW_PANELS.contains(&path),
            TOOLTIP_PANELS.contains(&path),
            if has_texts { Some(&rewriter) } else { None },
            is_layout,
            font_face,
        );
        match res {
            Ok(v) => out = v,
            Err(e) => {
                if is_layout {
                    return Err(CompatError::Layout(e));
                }
            }
        }
    }
    if thai_logo && MENU_FILES.contains(&path) {
        let loaded = logo.get_or_init(|| load_logo(None));
        let img = match loaded {
            Ok(im) => im,
            Err(e) => return Err(CompatError::Message(e.to_string())),
        };
        let input = out.as_deref().unwrap_or(data);
        out = Some(patch_menu(input, img)?);
    }
    Ok(out)
}

pub fn patch_files(
    sources: &Sources,
    mix: &FontMix,
    thai_logo: bool,
    progress: ProgressCallback<'_>,
) -> Result<(Vec<BundleFile>, Vec<String>), CompatError> {
    let mod_def = &sources.mod_def;
    let label = mod_def.label;
    let mut found: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    let mut sorted_bundles: Vec<(&String, &PathBuf)> = sources.bundles.iter().collect();
    sorted_bundles.sort_by_key(|(name, _)| name.to_lowercase());

    for (name, bundle) in sorted_bundles {
        progress(0.0, &format!("อ่านไฟล์ {name}..."));
        for f in iter_bundle(bundle, |n, _| wanted(mod_def, n, thai_logo, mix) && !found.contains_key(n))?
        {
            found.insert(f.path, f.data);
        }
    }

    let mut files = Vec::new();
    let mut warnings = Vec::new();
    let logo_lock: OnceLock<Result<image::RgbaImage, LogoError>> = OnceLock::new();
    let total = found.len().max(1);

    for (i, (path, data)) in found.iter().enumerate() {
        let short = path.rsplit('\\').next().unwrap_or(path);
        progress(i as f32 / total as f32, &format!("ทำแพตช์ {label}: {short}..."));
        let out = match patch_one(mod_def, path, data, mix, thai_logo, &logo_lock) {
            Ok(v) => v,
            Err(CompatError::Logo(err)) => {
                tracing::warn!(label, short, %err, "logo skipped");
                warnings.push(format!(
                    "ใส่โลโก้ภาษาไทยในเมนูของ {label} ไม่ได้ จะเห็นโลโก้ของ {label} แทน"
                ));
                patch_one(mod_def, path, data, mix, false, &logo_lock).unwrap_or(None)
            }
            Err(err) => {
                tracing::warn!(label, short, %err, "left out of compat patch");
                if path == FONT_PATH {
                    return Err(CompatError::Message(format!(
                        "ใส่อักษรไทยลงฟอนต์ของ {label} ไม่ได้ ({err})"
                    )));
                }
                continue;
            }
        };
        if let Some(bytes) = out {
            files.push(BundleFile {
                path: path.clone(),
                data: bytes,
            });
        }
    }

    if !found.contains_key(FONT_PATH) {
        warnings.push(format!(
            "{label} ชุดนี้ไม่มีไฟล์ฟอนต์ แพตช์จึงมีแค่การจัดบรรทัดหน้าเมนู"
        ));
    }
    if files.is_empty() {
        return Err(CompatError::Message(format!(
            "ไม่มีไฟล์ของ {label} ที่ต้องทำแพตช์"
        )));
    }
    Ok((files, warnings))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchInfo {
    #[serde(rename = "mod")]
    pub mod_key: String,
    pub version: String,
    pub created: String,
    pub font: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_dialog: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_book: Option<String>,
    pub thai_logo: bool,
    pub sources: BTreeMap<String, String>,
    pub texts: String,
}

impl PatchInfo {
    pub fn font_mix(&self) -> FontMix {
        FontMix {
            base: self.font.clone(),
            dialog: self.font_dialog.clone(),
            title: self.font_title.clone(),
            book: self.font_book.clone(),
        }
    }
}

pub fn texts_hash(mod_def: &CompatMod) -> String {
    let texts_sorted: BTreeMap<&String, &String> = mod_def.texts.iter().collect();
    let titles_sorted: BTreeMap<&String, &String> = mod_def.titles.iter().collect();
    let payload = serde_json::json!({
        "dialog_mark_y": MARK_Y_FACTOR_TO,
        "gwent_hud": {
            "opponent_name_dty": GWENT_OPPONENT_NAME_DTY,
            "player_name_dty": GWENT_PLAYER_NAME_DTY,
            "score_dty": GWENT_SCORE_DTY,
        },
        "texts": texts_sorted,
        "titles": titles_sorted,
    });
    let json = serde_json::to_string(&payload).unwrap_or_default();
    let mut h = Sha1::new();
    h.update(json.as_bytes());
    h.finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn patch_info(sources: &Sources, mix: &FontMix, thai_logo: bool) -> Result<PatchInfo, CompatError> {
    Ok(PatchInfo {
        mod_key: sources.mod_def.key.to_string(),
        version: VERSION.to_string(),
        created: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        font: mix.base.clone(),
        font_dialog: mix.dialog.clone(),
        font_title: mix.title.clone(),
        font_book: mix.book.clone(),
        thai_logo,
        sources: sources.hashes()?,
        texts: texts_hash(&sources.mod_def),
    })
}

pub fn write_patch_info(folder: &Path, info: &PatchInfo) -> Result<(), CompatError> {
    let json = serde_json::to_string_pretty(info)?;
    fs::write(folder.join(PATCH_INFO), json)?;
    Ok(())
}

pub fn installed_patches(mods_dir: &Path, mod_def: &CompatMod) -> BTreeMap<String, PatchInfo> {
    let mut out = BTreeMap::new();
    if !mods_dir.is_dir() {
        return out;
    }
    let Ok(rd) = fs::read_dir(mods_dir) else {
        return out;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let info_path = p.join(PATCH_INFO);
        if !info_path.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&info_path) else {
            continue;
        };
        let Ok(info) = serde_json::from_str::<PatchInfo>(&raw) else {
            continue;
        };
        if info.mod_key == mod_def.key {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            out.insert(name.to_string(), info);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct PatchStatus {
    pub mod_def: CompatMod,
    pub state: &'static str,
    pub parts: Vec<String>,
    pub patch: String,
    pub ahead: Vec<String>,
}

impl PatchStatus {
    pub fn short(&self) -> &'static str {
        match self.state {
            MISSING => "ไม่พบในเกม",
            NO_PATCH => "ต้องทำแพตช์",
            STALE => "แพตช์ล้าสมัย",
            PRIORITY => "ต้องตั้ง Priority",
            DISABLED => "แพตช์ถูกปิด",
            OVERLAP => "ภาษาไทยยังทับอยู่",
            ORPHAN => "แพตช์ค้าง",
            OK => "พร้อมใช้",
            _ => "",
        }
    }

    pub fn message(&self) -> String {
        let m = &self.mod_def;
        match self.state {
            MISSING => format!("ไม่พบ {} ในโฟลเดอร์ mods", m.label),
            NO_PATCH => format!(
                "พบ {} ({} ส่วน) แต่ยังไม่มีแพตช์ภาษาไทย",
                m.label,
                self.parts.len()
            ),
            STALE => format!(
                "แพตช์ {} สร้างจาก {} คนละชุด คนละฟอนต์ หรือคำแปลรุ่นเก่า ให้ทำแพตช์ใหม่",
                self.patch, m.label
            ),
            PRIORITY => format!(
                "{} โหลดก่อนแพตช์ ให้ตั้ง Priority ของ {} ให้เลขน้อยกว่า",
                self.ahead.join(", "),
                self.patch
            ),
            DISABLED => format!(
                "แพตช์ {} ถูกปิดอยู่ใน Mod Manager / mods.settings",
                self.patch
            ),
            OVERLAP => format!(
                "ภาษาไทยหลักยังมีไฟล์ที่ทับ {} ({} ไฟล์) ให้กดติดตั้ง / อัปเดตอีกครั้ง",
                m.label,
                self.ahead.len()
            ),
            ORPHAN => format!("พบแพตช์ {} แต่ไม่พบ {} ให้ลบหรือปิดแพตช์", self.patch, m.label),
            OK => format!(
                "พบ {} ({} ส่วน) และแพตช์ {} พร้อมใช้",
                m.label,
                self.parts.len(),
                self.patch
            ),
            _ => String::new(),
        }
    }

    pub fn tone(&self) -> &'static str {
        match self.state {
            OK => "Ok",
            MISSING | ORPHAN => "",
            DISABLED => "Bad",
            _ => "Warn",
        }
    }

    pub fn step(&self, steps: Option<&[Step]>) -> Option<usize> {
        let items = steps.unwrap_or(&self.mod_def.direct_steps);
        items.iter().position(|s| s.states.contains(&self.state))
    }

    pub fn next_action(&self) -> (&'static str, String, Option<&'static str>) {
        let m = &self.mod_def;
        match self.state {
            OK => (
                "พร้อมใช้แล้ว",
                format!("{} และแพตช์ทำงานร่วมกันได้", m.label),
                None,
            ),
            MISSING => (
                "ขั้นถัดไป",
                format!(
                    "ยังไม่พบ {} ในโฟลเดอร์ mods ให้เลือกไฟล์ที่ดาวน์โหลดมา หรือติดตั้ง {} ลงเกมก่อน",
                    m.label, m.label
                ),
                Some("pick"),
            ),
            ORPHAN => (
                "ขั้นถัดไป",
                format!("พบแพตช์ค้างอยู่ แต่ไม่พบ {} ให้ลบหรือปิด {}", m.label, self.patch),
                None,
            ),
            NO_PATCH | OVERLAP | STALE => {
                let text = match self.state {
                    STALE => "แพตช์ล้าสมัย กดติดตั้ง / อัปเดตด้านล่าง",
                    OVERLAP => "ภาษาไทยหลักยังทับไฟล์อยู่ กดติดตั้ง / อัปเดตด้านล่าง",
                    _ => "เปิดสวิตช์ด้านบน แล้วกดติดตั้ง / อัปเดตด้านล่าง",
                };
                ("ขั้นถัดไป", text.into(), Some("install"))
            }
            DISABLED => (
                "ขั้นถัดไป",
                "เปิดแพตช์ใน Mod Manager / mods.settings".into(),
                None,
            ),
            PRIORITY => (
                "ขั้นถัดไป",
                "ตั้ง Priority ของแพตช์ให้เลขน้อยกว่า mod ต้นทาง".into(),
                None,
            ),
            _ => ("ขั้นถัดไป", self.message(), None),
        }
    }
}

pub fn patch_status(
    mods_dir: &Path,
    mod_def: &CompatMod,
    settings: &HashMap<String, ModSetting>,
    font_mix: Option<&FontMix>,
    main: &[&str],
) -> PatchStatus {
    let parts = game_parts(mods_dir, mod_def, settings);
    let patches = installed_patches(mods_dir, mod_def);
    if parts.is_empty() {
        let patch = patches.keys().next().cloned().unwrap_or_default();
        return PatchStatus {
            mod_def: mod_def.clone(),
            state: if patches.is_empty() { MISSING } else { ORPHAN },
            parts: Vec::new(),
            patch,
            ahead: Vec::new(),
        };
    }
    let names: Vec<String> = parts.keys().cloned().collect();
    let Some((patch, info)) = patches.into_iter().next() else {
        return PatchStatus {
            mod_def: mod_def.clone(),
            state: NO_PATCH,
            parts: names,
            patch: String::new(),
            ahead: Vec::new(),
        };
    };

    let current: BTreeMap<String, String> = parts
        .iter()
        .filter_map(|(name, path)| file_sha1(path).ok().map(|h| (name.clone(), h)))
        .collect();
    let font_mismatch = font_mix.is_some_and(|m| info.font_mix() != *m);
    if current != info.sources || font_mismatch || info.texts != texts_hash(mod_def) {
        return PatchStatus {
            mod_def: mod_def.clone(),
            state: STALE,
            parts: names,
            patch,
            ahead: Vec::new(),
        };
    }
    if disabled(&patch, settings) {
        return PatchStatus {
            mod_def: mod_def.clone(),
            state: DISABLED,
            parts: names,
            patch,
            ahead: Vec::new(),
        };
    }
    let ahead = loses_to(&patch, &names, settings);
    if !ahead.is_empty() {
        return PatchStatus {
            mod_def: mod_def.clone(),
            state: PRIORITY,
            parts: names,
            patch,
            ahead,
        };
    }
    let ours: Vec<PathBuf> = main
        .iter()
        .map(|m| mods_dir.join(m).join("content").join(BUNDLE))
        .filter(|b| b.is_file())
        .collect();
    if let (Ok(ours_p), Ok(parts_p)) = (bundle_paths(&ours), bundle_paths(parts.values())) {
        let mut overlap: Vec<String> = ours_p.intersection(&parts_p).cloned().collect();
        overlap.sort();
        if !overlap.is_empty() {
            return PatchStatus {
                mod_def: mod_def.clone(),
                state: OVERLAP,
                parts: names,
                patch,
                ahead: overlap,
            };
        }
    }
    PatchStatus {
        mod_def: mod_def.clone(),
        state: OK,
        parts: names,
        patch,
        ahead: Vec::new(),
    }
}

pub fn patch_readme(mod_def: &CompatMod, info: &PatchInfo) -> String {
    let zip_name = mod_def.zip_name();
    let steps: Vec<String> = mod_def
        .manager_steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let text = if s.text.contains(MAKE_ZIP) {
                format!("ติดตั้งไฟล์ {zip_name} นี้ใน Mod Manager")
            } else {
                s.text.clone()
            };
            format!("{}. {text}", i + 1)
        })
        .collect();
    let parts: Vec<String> = info
        .sources
        .keys()
        .map(|name| format!("   - {name}"))
        .collect();
    let mut mix_parts = Vec::new();
    if let Some(ref f) = info.font_dialog {
        mix_parts.push(format!("สนทนา: {f}"));
    }
    if let Some(ref f) = info.font_title {
        mix_parts.push(format!("หัวข้อ: {f}"));
    }
    if let Some(ref f) = info.font_book {
        mix_parts.push(format!("หนังสือ: {f}"));
    }
    let font_summary = if mix_parts.is_empty() {
        info.font.clone()
    } else {
        format!("{} ({})", info.font, mix_parts.join(", "))
    };
    format!(
        "แพตช์ภาษาไทยสำหรับ {} สร้างโดย ThaiW3Setup v{VERSION} เมื่อ {}\nฟอนต์ไทย: {}\nสร้างจาก {} ส่วนต่อไปนี้\n{}\n\nแพตช์นี้แปลข้อความของ {} เป็นภาษาไทย ใส่อักษรไทยในฟอนต์ และจัดบรรทัดหน้าเมนูให้อ่านภาษาไทยได้\nหน้าตั้งค่าของ {} ยังเป็นภาษาอังกฤษ\nภาษาไทยหลัก (modThai...) ต้องติดตั้งด้วย ThaiW3Setup หลังลงแพตช์นี้ เพื่อให้เว้นไฟล์ของ {} ไว้\n\nวิธีติดตั้งด้วย The Witcher 3 Mod Manager\n{}\n\nติดตั้งเอง: คัดลอกโฟลเดอร์ mods/{} ไปไว้ในโฟลเดอร์ mods ของเกม\nถ้าเลิกใช้ {} ให้ลบหรือปิด {} ด้วย\n",
        mod_def.label,
        info.created,
        font_summary,
        mod_def.label,
        parts.join("\n"),
        mod_def.label,
        mod_def.label,
        mod_def.label,
        steps.join("\n"),
        mod_def.patch,
        mod_def.label,
        mod_def.patch
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_patch_info_deserializes_as_single_font_mix() {
        let json = r#"{
            "mod": "inkandiron",
            "version": "0.7.0",
            "created": "2026-12-01 10:00",
            "font": "CSPraKas",
            "thai_logo": false,
            "sources": {},
            "texts": "abc"
        }"#;
        let info: PatchInfo = serde_json::from_str(json).unwrap();
        assert_eq!(info.font_mix(), FontMix::single("CSPraKas"));
    }

    #[test]
    fn patch_status_detects_mix_font_mismatch_as_stale() {
        let root = std::env::temp_dir().join(format!(
            "thaiw3_compat_mix_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let mods_dir = root.join("mods");
        let mod_def = &compat_mods()[0];
        let src_dir = mods_dir.join(format!("{}Main", mod_def.prefix)).join("content");
        let patch_dir = mods_dir.join(mod_def.patch);
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&patch_dir).unwrap();
        let bundle_path = src_dir.join(BUNDLE);
        fs::write(&bundle_path, b"dummy").unwrap();

        let mut sources = BTreeMap::new();
        sources.insert(
            format!("{}Main", mod_def.prefix),
            file_sha1(&bundle_path).unwrap(),
        );
        let saved_mix = FontMix {
            base: "CSPraKas".into(),
            dialog: Some("Prompt".into()),
            title: Some("Mahaniyom".into()),
            book: Some("Srisakdi".into()),
        };
        let info = PatchInfo {
            mod_key: mod_def.key.to_string(),
            version: VERSION.to_string(),
            created: "2026-12-13 15:00".into(),
            font: saved_mix.base.clone(),
            font_dialog: saved_mix.dialog.clone(),
            font_title: saved_mix.title.clone(),
            font_book: saved_mix.book.clone(),
            thai_logo: false,
            sources,
            texts: texts_hash(mod_def),
        };
        write_patch_info(&patch_dir, &info).unwrap();

        let settings = HashMap::new();
        let st_ok = patch_status(&mods_dir, mod_def, &settings, Some(&saved_mix), &[]);
        assert_eq!(st_ok.state, OK);

        let changed_mix = FontMix {
            book: Some("Sarabun".into()),
            ..saved_mix.clone()
        };
        let st_stale = patch_status(&mods_dir, mod_def, &settings, Some(&changed_mix), &[]);
        assert_eq!(st_stale.state, STALE);

        let _ = fs::remove_dir_all(&root);
    }
}
