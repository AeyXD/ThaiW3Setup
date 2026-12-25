//! Locate The Witcher 3 installs (Steam, GOG, Epic, Xbox app) and identify the edition.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value as JsonValue;

use crate::osutil::WINDOWS;
use crate::pe_version;
use crate::wine::{bottles, heroic_installs, Bottle};

pub const STEAM_APP_ID: &str = "292030";
pub const EDITION_REMASTERED: &str = "remastered";
pub const EDITION_NEXTGEN: &str = "nextgen";
pub const EDITION_CLASSIC: &str = "classic";
pub const EDITION_XBOX_UNSUPPORTED: &str = "xbox_unsupported";
pub const EDITION_UNKNOWN: &str = "unknown";
pub const XBOX_BIN: &str = "gaming.desktop.x64";

static VDF_PATH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""path"\s+"([^"]+)""#).expect("valid vdf path regex"));
static ACF_INSTALLDIR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""installdir"\s+"([^"]+)""#).expect("valid acf regex"));
static SPLIT_CONTENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^content[1-9]\d*$").expect("valid content dir regex"));

pub fn edition_label(edition: &str) -> &'static str {
    match edition {
        EDITION_REMASTERED => "The Witcher 3: Wild Hunt - Remastered",
        EDITION_NEXTGEN => "The Witcher 3 Next-Gen (4.x) - ให้ใช้ w3tu ตัวเดิม",
        EDITION_CLASSIC => "The Witcher 3 เวอร์ชันเก่า (1.3x) - ไม่รองรับ",
        EDITION_XBOX_UNSUPPORTED => {
            "The Witcher 3 (Xbox PC / Microsoft Store) - ไม่รองรับม็อดจากภายนอก"
        }
        _ => "ไม่พบเกม The Witcher 3 ในโฟลเดอร์นี้",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInfo {
    pub path: PathBuf,
    pub edition: String,
    pub store: String,
    pub notes: Vec<String>,
    pub version: String,
    pub stale_content: Vec<String>,
    pub loose_content: Vec<String>,
}

impl GameInfo {
    pub fn supported(&self) -> bool {
        self.edition == EDITION_REMASTERED
    }

    pub fn label(&self) -> &'static str {
        edition_label(&self.edition)
    }

    pub fn content0(&self) -> PathBuf {
        self.path.join("content").join("content0")
    }

    pub fn mods_dir(&self) -> PathBuf {
        self.path.join("mods")
    }

    pub fn script_modules(&self) -> PathBuf {
        self.content0()
            .join("scripts")
            .join("game")
            .join("gui")
            .join("hud")
            .join("modules")
    }

    /// All base-game `.w3strings` for a language, lowest priority first.
    pub fn strings_files(&self, language: &str) -> Vec<PathBuf> {
        let name = format!("{language}.w3strings");
        let mut files = Vec::new();
        let content = self.path.join("content");
        if content.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&content) {
                let mut dirs: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .filter(|p| {
                        p.is_dir()
                            && p.file_name()
                                .and_then(|s| s.to_str())
                                .is_some_and(|n| {
                                    n.starts_with("content")
                                        && !self.stale_content.iter().any(|s| s == n)
                                })
                    })
                    .collect();
                dirs.sort_by_key(|p| {
                    let s = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    digits.parse::<u32>().unwrap_or(0)
                });
                for d in dirs {
                    let f = d.join(&name);
                    if f.exists() {
                        files.push(f);
                    }
                }
            }
        }
        let dlc = self.path.join("dlc");
        if dlc.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&dlc) {
                let mut dlcs: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .collect();
                dlcs.sort();
                for d in dlcs {
                    let f = d.join("content").join(&name);
                    if f.exists() {
                        files.push(f);
                    }
                }
            }
        }
        files
    }
}

pub fn exe_version(path: &Path) -> String {
    pe_version::file_version(path)
}

fn launcher_remastered(p: &Path) -> bool {
    let cfg = p.join("launcher-configuration.json");
    if !cfg.exists() {
        return false;
    }
    let Ok(raw) = std::fs::read_to_string(&cfg) else {
        return false;
    };
    let text = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let Ok(val) = serde_json::from_str::<JsonValue>(text) else {
        tracing::warn!(?cfg, "cannot parse launcher-configuration.json");
        return false;
    };
    val.get("editions")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| {
            arr.iter()
                .any(|e| e.get("name").and_then(|n| n.as_str()) == Some("remasteredEdition"))
        })
}

fn split_content_dirs(p: &Path) -> Vec<String> {
    let content = p.join("content");
    let Ok(entries) = std::fs::read_dir(&content) else {
        return Vec::new();
    };
    let mut dirs: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| SPLIT_CONTENT_RE.is_match(name))
        .collect();
    dirs.sort_by_key(|name| name[7..].parse::<u32>().unwrap_or(0));
    dirs
}

fn loose_content(p: &Path) -> Vec<String> {
    let content = p.join("content");
    let Ok(entries) = std::fs::read_dir(&content) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_loose_dir = path.is_dir() && name.eq_ignore_ascii_case("scripts");
            let is_loose_file = path.is_file()
                && path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("bundle") || ext.eq_ignore_ascii_case("w3strings")
                    });
            (is_loose_dir || is_loose_file).then_some(name)
        })
        .collect();
    names.sort();
    names
}

pub fn stale_note(dirs: &[String]) -> String {
    let names = if dirs.len() == 1 {
        dirs[0].clone()
    } else {
        format!("{}-{}", dirs[0], dirs[dirs.len() - 1])
    };
    format!("พบโฟลเดอร์ content\\{names} ที่ค้างจากเวอร์ชัน 4.x ลบทิ้งได้ (ห้ามลบ content0)")
}

pub fn loose_note(names: &[String]) -> String {
    format!(
        "พบไฟล์ mod วางอยู่ในโฟลเดอร์ content โดยตรง ({}) น่าจะติดตั้ง mod ผิดที่ ควรย้ายออก (ห้ามลบ content0 และ metadata.store)",
        names.join(", ")
    )
}

fn find_exe(p: &Path) -> Option<PathBuf> {
    for sub in ["x64_dx12", "x64", XBOX_BIN] {
        let exe = p.join("bin").join(sub).join("witcher3.exe");
        if exe.exists() {
            return Some(exe);
        }
    }
    let bin = p.join("bin");
    let Ok(entries) = std::fs::read_dir(&bin) else {
        return None;
    };
    let mut candidates: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path().join("witcher3.exe")))
        .filter(|exe| exe.exists())
        .collect();
    candidates.sort();
    candidates.into_iter().next()
}

pub fn is_xbox_build(p: &Path) -> bool {
    if p.join("bin").join(XBOX_BIN).is_dir() {
        return true;
    }
    p.components().any(|c| {
        c.as_os_str().to_str().is_some_and(|s| {
            s.eq_ignore_ascii_case("xboxgames") || s.eq_ignore_ascii_case("windowsapps")
        })
    })
}

fn is_game_dir(p: &Path) -> bool {
    p.join("content").join("content0").is_dir() && (find_exe(p).is_some() || is_xbox_build(p))
}

/// The folder holding `bin\` and `content\`.
/// Xbox app installs keep them one level down in `Content\`; also accepts a folder picked too deep.
pub fn game_root(path: &Path) -> PathBuf {
    if is_game_dir(path) {
        return path.to_path_buf();
    }
    let mut tries = vec![path.join("Content")];
    for anc in path.ancestors().skip(1).take(2) {
        tries.push(anc.to_path_buf());
    }
    if let Ok(entries) = std::fs::read_dir(path) {
        let mut children: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|d| {
                d.is_dir()
                    && d.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.to_ascii_lowercase().contains("witcher 3"))
            })
            .collect();
        children.sort();
        for d in children {
            tries.push(d.join("Content"));
        }
    }
    tries
        .into_iter()
        .find(|t| is_game_dir(t))
        .unwrap_or_else(|| path.to_path_buf())
}

fn describe_dir(p: &Path) -> String {
    match std::fs::read_dir(p) {
        Ok(entries) => {
            let mut items: Vec<String> = entries
                .filter_map(|e| e.ok())
                .map(|e| {
                    let mut n = e.file_name().to_string_lossy().into_owned();
                    if e.path().is_dir() {
                        n.push('\\');
                    }
                    n
                })
                .collect();
            items.sort();
            if items.is_empty() {
                "(empty)".to_string()
            } else {
                items.join(", ")
            }
        }
        Err(err) => format!("cannot list: {err}"),
    }
}

pub fn identify(path: &Path, store: &str) -> GameInfo {
    identify_with_version_fn(path, store, exe_version)
}

pub(crate) fn identify_with_version_fn<F>(path: &Path, store: &str, version_fn: F) -> GameInfo
where
    F: Fn(&Path) -> String,
{
    let p = game_root(path);
    if !is_game_dir(&p) {
        tracing::info!(?p, contents = %describe_dir(&p), "not a Witcher 3 folder");
        return GameInfo {
            path: p,
            edition: EDITION_UNKNOWN.to_string(),
            store: store.to_string(),
            notes: Vec::new(),
            version: String::new(),
            stale_content: Vec::new(),
            loose_content: Vec::new(),
        };
    }

    let exe = find_exe(&p);
    let xbox = is_xbox_build(&p);
    let version = exe.as_deref().map(&version_fn).unwrap_or_default();
    let split = split_content_dirs(&p);
    let major = version
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);

    let edition = if xbox {
        EDITION_XBOX_UNSUPPORTED
    } else if major >= 5 {
        EDITION_REMASTERED
    } else if major == 4 {
        EDITION_NEXTGEN
    } else if major > 0 {
        EDITION_CLASSIC
    } else if launcher_remastered(&p) && split.is_empty() {
        EDITION_REMASTERED
    } else if p.join("bin/x64_dx12/witcher3.exe").exists() {
        EDITION_NEXTGEN
    } else {
        EDITION_CLASSIC
    };

    if xbox {
        tracing::info!(?p, %edition, "Xbox PC / Microsoft Store build detected (external mods unsupported)");
    }

    let resolved_store = if xbox && store.is_empty() {
        "Xbox".to_string()
    } else {
        store.to_string()
    };

    let mut info = GameInfo {
        path: p.clone(),
        edition: edition.to_string(),
        store: resolved_store,
        notes: Vec::new(),
        version,
        stale_content: Vec::new(),
        loose_content: Vec::new(),
    };
    if edition == EDITION_REMASTERED && !split.is_empty() {
        info.notes.push(stale_note(&split));
        info.stale_content = split;
    }
    if edition == EDITION_REMASTERED {
        let loose = loose_content(&p);
        if !loose.is_empty() {
            info.notes.push(loose_note(&loose));
            info.loose_content = loose;
        }
    }
    info
}

fn steam_installdir_from_manifest(manifest: &Path) -> String {
    if let Ok(bytes) = std::fs::read(manifest) {
        let text = String::from_utf8_lossy(&bytes);
        if let Some(caps) = ACF_INSTALLDIR_RE.captures(&text) {
            return caps[1].to_string();
        }
    }
    "The Witcher 3".to_string()
}

#[cfg(windows)]
fn reg_value(root: winreg::HKEY, subkey: &str, name: &str) -> Option<String> {
    winreg::RegKey::predef(root)
        .open_subkey(subkey)
        .ok()
        .and_then(|k| k.get_value::<String, _>(name).ok())
}

#[cfg(windows)]
fn steam_candidates() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut roots = Vec::new();
    for (hive, key, name) in [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ] {
        if let Some(v) = reg_value(hive, key, name) {
            roots.push(PathBuf::from(v));
        }
    }
    let mut libraries = Vec::new();
    for root in roots {
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        libraries.push(root);
        if let Ok(bytes) = std::fs::read(&vdf) {
            let text = String::from_utf8_lossy(&bytes);
            for caps in VDF_PATH_RE.captures_iter(&text) {
                libraries.push(PathBuf::from(caps[1].replace("\\\\", "\\")));
            }
        }
    }
    libraries
        .into_iter()
        .map(|lib| {
            let manifest = lib
                .join("steamapps")
                .join(format!("appmanifest_{STEAM_APP_ID}.acf"));
            let dir = steam_installdir_from_manifest(&manifest);
            lib.join("steamapps").join("common").join(dir)
        })
        .collect()
}

#[cfg(not(windows))]
fn steam_candidates() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(windows)]
fn gog_candidates() -> Vec<PathBuf> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let mut out = Vec::new();
    let base = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    let Ok(k) = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(base) else {
        return out;
    };
    for sub in k.enum_keys().filter_map(|e| e.ok()) {
        let full = format!(r"{base}\{sub}");
        let name = reg_value(HKEY_LOCAL_MACHINE, &full, "gameName").unwrap_or_default();
        if name.to_ascii_lowercase().contains("witcher 3") {
            if let Some(p) = reg_value(HKEY_LOCAL_MACHINE, &full, "path") {
                out.push(PathBuf::from(p));
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn gog_candidates() -> Vec<PathBuf> {
    Vec::new()
}

fn epic_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
    let manifests = PathBuf::from(pd)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(entries) = std::fs::read_dir(&manifests) else {
        return out;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<JsonValue>(&text) else {
            continue;
        };
        let display = val
            .get("DisplayName")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if display.to_ascii_lowercase().contains("witcher 3") {
            if let Some(loc) = val.get("InstallLocation").and_then(|v| v.as_str()) {
                out.push(PathBuf::from(loc));
            }
        }
    }
    out
}

pub(crate) fn xbox_roots(drive: &Path) -> Vec<PathBuf> {
    let mut roots = vec![drive.join("XboxGames")];
    let Ok(data) = std::fs::read(drive.join(".GamingRoot")) else {
        return roots;
    };
    if data.len() >= 8 && &data[..4] == b"RGBX" {
        let u16s: Vec<u16> = data[8..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16_lossy(&u16s);
        for name in text.split('\0') {
            let trimmed = name.trim().trim_start_matches('\\');
            if !trimmed.is_empty() {
                roots.push(drive.join(trimmed));
            }
        }
    }
    roots
}

fn xbox_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in 'C'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        if !drive.exists() {
            continue;
        }
        for root in xbox_roots(&drive) {
            if let Ok(entries) = std::fs::read_dir(&root) {
                let mut dirs: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .filter(|d| {
                        d.is_dir()
                            && d.file_name()
                                .and_then(|s| s.to_str())
                                .is_some_and(|n| n.to_ascii_lowercase().contains("witcher 3"))
                    })
                    .collect();
                dirs.sort();
                out.extend(dirs);
            }
        }
    }
    out
}

fn drive_guesses() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in 'C'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        if !drive.exists() {
            continue;
        }
        for rel in [
            r"SteamLibrary\steamapps\common\The Witcher 3",
            r"Program Files (x86)\Steam\steamapps\common\The Witcher 3",
            r"GOG Games\The Witcher 3 Wild Hunt GOTY",
            r"Games\The Witcher 3",
        ] {
            out.push(drive.join(rel));
        }
    }
    out
}

const STEAM_KEYS: &[(&str, &str, &str)] = &[
    ("user", r"Software\Valve\Steam", "SteamPath"),
    ("machine", r"Software\Wow6432Node\Valve\Steam", "InstallPath"),
    ("machine", r"Software\Valve\Steam", "InstallPath"),
];
const GOG_KEY: &str = r"Software\Wow6432Node\GOG.com\Games";
const BOTTLE_GUESSES: &[&str] = &[
    r"Program Files (x86)\Steam\steamapps\common\The Witcher 3",
    r"GOG Games\The Witcher 3 Wild Hunt GOTY",
    r"Program Files\Epic Games\The Witcher 3",
    r"SteamLibrary\steamapps\common\The Witcher 3",
    r"Games\The Witcher 3",
];

fn steam_libraries(bottle: &Bottle, steam: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam.to_path_buf()];
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    let Ok(bytes) = std::fs::read(&vdf) else {
        return out;
    };
    let text = String::from_utf8_lossy(&bytes);
    for caps in VDF_PATH_RE.captures_iter(&text) {
        if let Some(host) = bottle.host_path(&caps[1].replace("\\\\", "\\")) {
            if !out.contains(&host) {
                out.push(host);
            }
        }
    }
    out
}

fn bottle_steam() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for bottle in bottles() {
        let mut roots = Vec::new();
        for (hive, key, name) in STEAM_KEYS {
            if let Some(val) = bottle.registry(hive, key, name) {
                if let Some(host) = bottle.host_path(&val) {
                    if !roots.contains(&host) {
                        roots.push(host);
                    }
                }
            }
        }
        let default = bottle.drive_c().join("Program Files (x86)").join("Steam");
        if default.is_dir() && !roots.contains(&default) {
            roots.push(default);
        }
        for steam in roots {
            for lib in steam_libraries(&bottle, &steam) {
                let manifest = lib
                    .join("steamapps")
                    .join(format!("appmanifest_{STEAM_APP_ID}.acf"));
                let dir = steam_installdir_from_manifest(&manifest);
                out.push(lib.join("steamapps").join("common").join(dir));
            }
        }
    }
    out
}

fn bottle_gog() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for bottle in bottles() {
        for sub in bottle.registry_keys("machine", GOG_KEY) {
            let key = format!(r"{GOG_KEY}\{sub}");
            let name = bottle
                .registry("machine", &key, "gameName")
                .unwrap_or_default();
            if !name.to_ascii_lowercase().contains("witcher 3") {
                continue;
            }
            if let Some(val) = bottle.registry("machine", &key, "path") {
                if let Some(host) = bottle.host_path(&val) {
                    out.push(host);
                }
            }
        }
    }
    out
}

fn bottle_guesses() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for bottle in bottles() {
        for rel in BOTTLE_GUESSES {
            if let Some(host) = bottle.host_path(&format!(r"C:\{rel}")) {
                out.push(host);
            }
        }
    }
    out
}

fn heroic_candidates() -> Vec<PathBuf> {
    heroic_installs()
        .into_iter()
        .map(|(folder, _)| folder)
        .collect()
}

fn pinned_candidates() -> Vec<PathBuf> {
    bottles()
        .into_iter()
        .flat_map(|b| b.pinned_programs())
        .filter(|exe| {
            exe.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("witcher3.exe"))
        })
        .filter_map(|exe| exe.parent().map(Path::to_path_buf))
        .collect()
}

/// Auto-detect The Witcher 3 installations across native stores or Wine bottles.
pub fn find_games() -> Vec<GameInfo> {
    let sources: Vec<(&str, fn() -> Vec<PathBuf>)> = if WINDOWS {
        vec![
            ("Steam", steam_candidates),
            ("GOG", gog_candidates),
            ("Epic", epic_candidates),
            ("Xbox", xbox_candidates),
            ("", drive_guesses),
        ]
    } else {
        vec![
            ("Steam", bottle_steam),
            ("GOG", bottle_gog),
            ("Heroic", heroic_candidates),
            ("Whisky", pinned_candidates),
            ("", bottle_guesses),
        ]
    };

    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (store, finder) in sources {
        for cand in finder() {
            if !cand.is_dir() {
                continue;
            }
            let key = std::fs::canonicalize(&cand)
                .unwrap_or_else(|_| cand.clone())
                .to_string_lossy()
                .to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let info = identify(&cand, store);
            if info.edition != EDITION_UNKNOWN {
                found.push(info);
            }
        }
    }
    found.sort_by_key(|g| (!g.supported(), g.edition != EDITION_REMASTERED));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "thaiw3_detect_{name}_{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn make_game(root: &Path, split: usize, launcher: bool, dx12: bool) {
        for i in 0..=split {
            std::fs::create_dir_all(root.join("content").join(format!("content{i}"))).unwrap();
        }
        std::fs::write(root.join("content/content0/en.w3strings"), b"").unwrap();
        let tr_dir = if split >= 3 {
            root.join("content/content3")
        } else {
            root.join("content/content0")
        };
        std::fs::write(tr_dir.join("tr.w3strings"), b"").unwrap();
        let exe_dir = root.join("bin").join(if dx12 { "x64_dx12" } else { "x64" });
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::write(exe_dir.join("witcher3.exe"), b"").unwrap();
        if launcher {
            std::fs::write(
                root.join("launcher-configuration.json"),
                r#"{"editions":[{"name":"remasteredEdition"}]}"#,
            )
            .unwrap();
        }
    }

    #[test]
    fn edition_detection_and_stale_notes() {
        let base = temp_dir("editions");
        let p_split = base.join("split");
        make_game(&p_split, 12, true, true);
        let g = identify_with_version_fn(&p_split, "", |_| "5.0.15.58680".to_string());
        assert_eq!(g.edition, EDITION_REMASTERED);
        assert_eq!(g.stale_content.len(), 12);
        assert!(g.notes[0].contains("content1-content12"));
        assert!(g
            .strings_files("tr")
            .iter()
            .all(|f| f.parent().unwrap().file_name().unwrap() == "content0"));

        let g_no_launcher = base.join("no_launcher");
        make_game(&g_no_launcher, 12, false, true);
        let g2 = identify_with_version_fn(&g_no_launcher, "", |_| "5.0.15.58680".to_string());
        assert_eq!(g2.edition, EDITION_REMASTERED);

        let g_nextgen = identify_with_version_fn(&p_split, "", |_| "4.4.0.0".to_string());
        assert_eq!(g_nextgen.edition, EDITION_NEXTGEN);
        assert!(g_nextgen.notes.is_empty());
        assert_eq!(g_nextgen.strings_files("tr").len(), 1);

        let p_classic = base.join("classic");
        make_game(&p_classic, 0, false, false);
        let g_classic = identify_with_version_fn(&p_classic, "", |_| "3.2.0.0".to_string());
        assert_eq!(g_classic.edition, EDITION_CLASSIC);

        let p_xbox = base.join("XboxRoot/The Witcher 3 GOTY");
        make_game(&p_xbox.join("Content"), 0, false, true);
        std::fs::rename(
            p_xbox.join("Content/bin/x64_dx12"),
            p_xbox.join("Content/bin/gaming.desktop.x64"),
        )
        .unwrap();
        std::fs::remove_file(p_xbox.join("Content/bin/gaming.desktop.x64/witcher3.exe")).unwrap();
        let gx = identify_with_version_fn(&p_xbox, "", |_| String::new());
        assert_eq!(gx.edition, EDITION_XBOX_UNSUPPORTED);
        assert!(!gx.supported());
        assert_eq!(gx.store, "Xbox");
        assert_eq!(gx.path, p_xbox.join("Content"));
        assert_eq!(game_root(&p_xbox.join("Content/bin/gaming.desktop.x64")), p_xbox.join("Content"));

        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn gaming_root_parses_rgbx_utf16() {
        let drive = temp_dir("gamingroot");
        let mut data = b"RGBX".to_vec();
        data.extend_from_slice(&2u32.to_le_bytes());
        for ch in "Games\0\\Xbox Stuff\0".encode_utf16() {
            data.extend_from_slice(&ch.to_le_bytes());
        }
        std::fs::write(drive.join(".GamingRoot"), data).unwrap();
        assert_eq!(
            xbox_roots(&drive),
            vec![
                drive.join("XboxGames"),
                drive.join("Games"),
                drive.join("Xbox Stuff"),
            ]
        );
        let _ = std::fs::remove_dir_all(drive);
    }

    #[test]
    fn real_game_if_present() {
        let real = Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\The Witcher 3");
        if !real.is_dir() {
            return;
        }
        let info = identify(real, "Steam");
        assert_eq!(info.edition, EDITION_REMASTERED);
        assert!(info.version.starts_with("5."), "version: {}", info.version);
    }
}
