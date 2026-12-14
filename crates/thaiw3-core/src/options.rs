//! Install options (`settings.json`), validation, legacy migration, and settings profiles (`profiles.json`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

use serde::{Deserialize, Serialize};

use crate::paths::app_data_dir;

pub const FONTS: &[(&str, &str)] = &[
    ("CSPraKas", "CS PraKas"),
    ("Mahaniyom", "Mahaniyom"),
    ("Prompt", "Prompt"),
    ("Sarabun", "Sarabun"),
    ("Srisakdi", "Srisakdi"),
    ("SuperMarket", "SuperMarket"),
];

pub const MODE_THAI: &str = "thai";
pub const MODE_DOUBLE: &str = "double";

pub const SLOT_TR: &str = "tr";
pub const SLOT_EN: &str = "en";

pub const OFFSET_LIMIT: f64 = 100.0;
pub const WIDTH_RANGE: (i32, i32) = (50, 150);
pub const SCALE_RANGE: (i32, i32) = (50, 250);
pub const LAYOUT_BGS: &[&str] = &["photo1", "photo2", "gradient"];
pub const COMPAT_MOD_KEYS: &[&str] = &["inkandiron"];

// Custom-sheet & proper-name constants mirrored from core/custom.py for settings compatibility.
pub const COMMUNITY_ID: &str = "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk";
pub const UNTRANSLATED_TAB: &str = "Untranslated";

pub const TAB_CHARACTERS: &str = "ชื่อตัวละคร";
pub const TAB_PLACES: &str = "ชื่อเมือง";
pub const TAB_QUESTS: &str = "ชื่อเควส";
pub const TAB_SKILLS: &str = "ชื่อสกิล";
pub const TAB_MONSTERS: &str = "ชื่อมอนสเตอร์";
pub const TAB_ITEMS: &str = "ชื่อไอเทม";
pub const TAB_GWENT: &str = "ชื่อการ์ดเกวนต์";
pub const TAB_OTHER: &str = "ชื่ออื่นๆ";

pub const NAME_TABS: &[&str] = &[
    TAB_CHARACTERS,
    TAB_PLACES,
    TAB_QUESTS,
    TAB_SKILLS,
    TAB_MONSTERS,
    TAB_ITEMS,
    TAB_GWENT,
    TAB_OTHER,
];

pub const NAME_GIDS: &[(&str, u64)] = &[
    (TAB_CHARACTERS, 1219926511),
    (TAB_PLACES, 796210995),
    (TAB_QUESTS, 1268129566),
    (TAB_SKILLS, 1710767002),
    (TAB_MONSTERS, 1221982709),
    (TAB_ITEMS, 1392156453),
    (TAB_GWENT, 566424687),
    (TAB_OTHER, 1610218200),
];

pub const NAME_LABEL_PREFIX: &str = "แปล";
pub const NAME_THAI: &str = "thai";
pub const NAME_DOUBLE: &str = "double";
pub const NAME_MODES: &[&str] = &["", NAME_THAI, NAME_DOUBLE];

#[derive(Debug, Error)]
pub enum OptionsError {
    #[error("{0}")]
    Validation(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSheetConfig {
    pub sheet_id: String,
    pub name: String,
    pub enabled: bool,
    pub tab: String,
    pub gid: Option<u64>,
    pub name_mode: String,
}

impl Default for CustomSheetConfig {
    fn default() -> Self {
        Self {
            sheet_id: String::new(),
            name: String::new(),
            enabled: false,
            tab: String::new(),
            gid: None,
            name_mode: String::new(),
        }
    }
}

pub fn name_label(tab: &str) -> String {
    format!("{NAME_LABEL_PREFIX}{tab}")
}

pub fn is_name_tab(sheet: &CustomSheetConfig) -> bool {
    sheet.sheet_id == COMMUNITY_ID && NAME_TABS.contains(&sheet.tab.as_str())
}

pub fn sheet_key(sheet: &CustomSheetConfig) -> String {
    if sheet.tab.is_empty() {
        sheet.sheet_id.clone()
    } else {
        format!("{}#{}", sheet.sheet_id, sheet.tab)
    }
}

fn legacy_tab_for(sheet_id: &str) -> Option<&'static str> {
    if sheet_id == COMMUNITY_ID {
        Some(UNTRANSLATED_TAB)
    } else {
        None
    }
}

fn legacy_key(key: &str) -> String {
    match legacy_tab_for(key) {
        Some(tab) => format!("{key}#{tab}"),
        None => key.to_string(),
    }
}

pub fn default_sheets() -> Vec<CustomSheetConfig> {
    let mut out = vec![
        CustomSheetConfig {
            sheet_id: "16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ".into(),
            name: "ข้อความที่หายไป".into(),
            enabled: true,
            ..Default::default()
        },
        CustomSheetConfig {
            sheet_id: "1X2VOm21x5ow_duSutaXV3AsCdz2YT1RVZZQoiPZHp14".into(),
            name: "ชื่อเควสภาษาอังกฤษ".into(),
            ..Default::default()
        },
        CustomSheetConfig {
            sheet_id: "1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg".into(),
            name: "ปรับปรุงการแปล".into(),
            ..Default::default()
        },
        CustomSheetConfig {
            sheet_id: "1FDNdc-p0VJfv3ksoIAhl554jOdpecE6zw6io9tl5jPo".into(),
            name: "สุภาพกันหน่อย".into(),
            ..Default::default()
        },
        CustomSheetConfig {
            sheet_id: "19uVPHxzMBwCxpnjKqakNkBqxSOm2CH173L4wpwiUjS0".into(),
            name: "ซับนรก".into(),
            ..Default::default()
        },
        CustomSheetConfig {
            sheet_id: COMMUNITY_ID.into(),
            name: "คำแปลเพิ่มเติมจากชุมชน".into(),
            enabled: true,
            tab: UNTRANSLATED_TAB.into(),
            gid: Some(0),
            name_mode: String::new(),
        },
        CustomSheetConfig {
            sheet_id: "1OOE6UWlNKStiXNJmRq68JjUnvSdxu7tFJ1q-p4npWjQ".into(),
            name: "ตรวจทานทั้งเกม".into(),
            ..Default::default()
        },
    ];

    for &tab in NAME_TABS {
        let gid = NAME_GIDS
            .iter()
            .find(|(t, _)| *t == tab)
            .map(|(_, id)| *id);
        out.push(CustomSheetConfig {
            sheet_id: COMMUNITY_ID.into(),
            name: name_label(tab),
            enabled: true,
            tab: tab.into(),
            gid,
            name_mode: NAME_DOUBLE.into(),
        });
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontMix {
    pub base: String,
    pub dialog: Option<String>,
    pub title: Option<String>,
    pub book: Option<String>,
}

impl FontMix {
    pub fn single(base: &str) -> Self {
        Self {
            base: base.to_string(),
            dialog: None,
            title: None,
            book: None,
        }
    }

    pub fn is_mixed(&self) -> bool {
        self.dialog.is_some() || self.title.is_some() || self.book.is_some()
    }
}

fn default_inline_names() -> bool {
    true
}

fn default_false() -> bool {
    false
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstallOptions {
    pub game_path: String,
    pub font: String,
    pub mix_fonts: bool,
    pub font_dialog: String,
    pub font_title: String,
    pub font_book: String,
    pub mode: String,
    pub thai_first: bool,
    #[serde(default = "default_inline_names")]
    pub inline_names: bool,
    pub color1: String,
    pub color2: String,
    pub size1: i32,
    pub size2: i32,
    pub speaker_colors: bool,
    pub speaker_color_geralt: String,
    pub speaker_color_ciri: String,
    pub speaker_color_other: String,
    pub show_speaker_dialog: bool,
    pub show_speaker_sub: bool,
    pub storybook: bool,
    pub subtitle_style: bool,
    pub thai_logo: bool,
    pub sub_x: f64,
    pub sub_y: f64,
    pub sub_width: i32,
    pub dialog_x: f64,
    pub dialog_y: f64,
    pub choice_x: f64,
    pub choice_y: f64,
    pub choice_scale: i32,
    pub layout_bg: String,
    pub hide_upgrade_notice_v2: bool,
    pub hide_done_notice_v2: bool,
    pub slot: String,
    pub compat: Vec<String>,
    pub compat_sources: HashMap<String, String>,
    pub custom_sheets: Vec<CustomSheetConfig>,
    pub known_default_sheets: Vec<String>,
    #[serde(default = "default_false")]
    pub sheet_order_migrated: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        let sheets = default_sheets();
        let mut known: Vec<String> = sheets.iter().map(sheet_key).collect();
        known.sort();
        Self {
            game_path: String::new(),
            font: "CSPraKas".into(),
            mix_fonts: false,
            font_dialog: String::new(),
            font_title: String::new(),
            font_book: String::new(),
            mode: MODE_THAI.into(),
            thai_first: true,
            inline_names: true,
            color1: "#FFFFFF".into(),
            color2: "#808080".into(),
            size1: 28,
            size2: 28,
            speaker_colors: true,
            speaker_color_geralt: "#5ACCF7".into(),
            speaker_color_ciri: "#FC5593".into(),
            speaker_color_other: "#F8FF56".into(),
            show_speaker_dialog: true,
            show_speaker_sub: true,
            storybook: true,
            subtitle_style: true,
            thai_logo: false,
            sub_x: 0.0,
            sub_y: 0.0,
            sub_width: 100,
            dialog_x: 0.0,
            dialog_y: 0.0,
            choice_x: 0.0,
            choice_y: 0.0,
            choice_scale: 100,
            layout_bg: "photo1".into(),
            hide_upgrade_notice_v2: false,
            hide_done_notice_v2: false,
            slot: SLOT_TR.into(),
            compat: Vec::new(),
            compat_sources: HashMap::new(),
            custom_sheets: sheets,
            known_default_sheets: known,
            sheet_order_migrated: true,
        }
    }
}

fn is_valid_hex_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl InstallOptions {
    pub fn effective_font_mix(&self) -> FontMix {
        let slot = |val: &str| -> Option<String> {
            if self.mix_fonts && !val.is_empty() && val != self.font {
                Some(val.to_string())
            } else {
                None
            }
        };
        FontMix {
            base: self.font.clone(),
            dialog: slot(&self.font_dialog),
            title: slot(&self.font_title),
            book: slot(&self.font_book),
        }
    }

    pub fn validate(&self) -> Result<(), OptionsError> {
        if self.custom_sheets.iter().any(|s| s.sheet_id.is_empty()) {
            return Err(OptionsError::Validation("invalid custom sheet list".into()));
        }
        if self
            .custom_sheets
            .iter()
            .any(|s| !NAME_MODES.contains(&s.name_mode.as_str()))
        {
            return Err(OptionsError::Validation("invalid name mode".into()));
        }
        if !FONTS.iter().any(|(k, _)| *k == self.font) {
            return Err(OptionsError::Validation(format!(
                "unknown font {}",
                self.font
            )));
        }
        for f in [&self.font_dialog, &self.font_title, &self.font_book] {
            if !f.is_empty() && !FONTS.iter().any(|(k, _)| *k == f.as_str()) {
                return Err(OptionsError::Validation(format!("unknown font {f}")));
            }
        }
        if self.mode != MODE_THAI && self.mode != MODE_DOUBLE {
            return Err(OptionsError::Validation(format!(
                "unknown mode {}",
                self.mode
            )));
        }
        if self.slot != SLOT_TR && self.slot != SLOT_EN {
            return Err(OptionsError::Validation(format!(
                "unknown language slot {}",
                self.slot
            )));
        }
        for c in [
            &self.color1,
            &self.color2,
            &self.speaker_color_geralt,
            &self.speaker_color_ciri,
            &self.speaker_color_other,
        ] {
            if !is_valid_hex_color(c) {
                return Err(OptionsError::Validation(format!("invalid colour {c}")));
            }
        }
        for s in [self.size1, self.size2] {
            if !(16..=48).contains(&s) {
                return Err(OptionsError::Validation(format!(
                    "font size {s} out of range 16-48"
                )));
            }
        }
        for v in [
            self.sub_x,
            self.sub_y,
            self.dialog_x,
            self.dialog_y,
            self.choice_x,
            self.choice_y,
        ] {
            if !v.is_finite() || !(-OFFSET_LIMIT..=OFFSET_LIMIT).contains(&v) {
                return Err(OptionsError::Validation(format!(
                    "HUD offset {v} out of range -{OFFSET_LIMIT}-{OFFSET_LIMIT}"
                )));
            }
        }
        if !LAYOUT_BGS.contains(&self.layout_bg.as_str()) {
            return Err(OptionsError::Validation(format!(
                "unknown layout background {}",
                self.layout_bg
            )));
        }
        if !(WIDTH_RANGE.0..=WIDTH_RANGE.1).contains(&self.sub_width) {
            return Err(OptionsError::Validation(format!(
                "subtitle width {} out of range {}-{}",
                self.sub_width, WIDTH_RANGE.0, WIDTH_RANGE.1
            )));
        }
        if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&self.choice_scale) {
            return Err(OptionsError::Validation(format!(
                "choice box scale {} out of range {}-{}",
                self.choice_scale, SCALE_RANGE.0, SCALE_RANGE.1
            )));
        }
        if self
            .compat
            .iter()
            .any(|k| !COMPAT_MOD_KEYS.contains(&k.as_str()))
        {
            return Err(OptionsError::Validation(format!(
                "unknown compat mod in {:?}",
                self.compat
            )));
        }
        if self
            .compat_sources
            .keys()
            .any(|k| !COMPAT_MOD_KEYS.contains(&k.as_str()))
        {
            return Err(OptionsError::Validation("invalid compat sources".into()));
        }
        Ok(())
    }
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn add_new_default_sheets(opts: &mut InstallOptions) {
    for s in &mut opts.custom_sheets {
        if s.tab.is_empty() {
            if let Some(tab) = legacy_tab_for(&s.sheet_id) {
                s.tab = tab.to_string();
            }
        }
        if is_name_tab(s) {
            if s.name == s.tab {
                s.name = name_label(&s.tab);
            }
            if s.name_mode.is_empty() {
                s.name_mode = NAME_DOUBLE.to_string();
            }
        }
    }

    let have: HashSet<String> = opts.custom_sheets.iter().map(sheet_key).collect();
    let known: BTreeSet<String> = opts
        .known_default_sheets
        .iter()
        .map(|k| legacy_key(k))
        .collect();

    let defaults = default_sheets();
    let mut updated_known = known.clone();
    for mut s in defaults {
        let key = sheet_key(&s);
        updated_known.insert(key.clone());
        if !known.contains(&key) && !have.contains(&key) {
            if is_name_tab(&s) {
                // On for new installs only; existing settings opt in from the names tab.
                s.enabled = false;
                if let Some(last_idx) = opts.custom_sheets.iter().rposition(is_name_tab) {
                    opts.custom_sheets.insert(last_idx + 1, s);
                } else {
                    opts.custom_sheets.push(s);
                }
            } else if let Some(first_idx) = opts.custom_sheets.iter().position(is_name_tab) {
                opts.custom_sheets.insert(first_idx, s);
            } else {
                opts.custom_sheets.push(s);
            }
        }
    }
    opts.known_default_sheets = updated_known.into_iter().collect();
}

/// One-time repair for `settings.json` corrupted by the v0.7.0 `moveSheet` bug,
/// which placed all community name tabs at index 0 ahead of every regular sheet.
pub fn migrate_v070_name_tab_order(opts: &mut InstallOptions) {
    if opts.sheet_order_migrated {
        return;
    }

    let name_count = opts.custom_sheets.iter().filter(|s| is_name_tab(s)).count();
    let first_non_name = opts.custom_sheets.iter().position(|s| !is_name_tab(s));

    if name_count > 0 && first_non_name == Some(name_count) {
        let builtin_regular_keys: HashSet<String> = default_sheets()
            .into_iter()
            .filter(|s| !is_name_tab(s))
            .map(|s| sheet_key(&s))
            .collect();

        let mut builtin_regular = Vec::new();
        let mut name_tabs = Vec::new();
        let mut user_custom = Vec::new();

        for s in opts.custom_sheets.drain(..) {
            if is_name_tab(&s) {
                name_tabs.push(s);
            } else if builtin_regular_keys.contains(&sheet_key(&s)) {
                builtin_regular.push(s);
            } else {
                user_custom.push(s);
            }
        }

        opts.custom_sheets = builtin_regular
            .into_iter()
            .chain(name_tabs)
            .chain(user_custom)
            .collect();
    }

    opts.sheet_order_migrated = true;
}

pub fn load_options() -> InstallOptions {
    let path = settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return InstallOptions::default();
    };

    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        tracing::warn!(?path, "settings reset: invalid JSON");
        return InstallOptions::default();
    };
    let has_known = val
        .as_object()
        .is_some_and(|obj| obj.contains_key("known_default_sheets"));

    let mut opts = match serde_json::from_value::<InstallOptions>(val) {
        Ok(o) => o,
        Err(err) => {
            tracing::warn!(?path, %err, "settings reset");
            return InstallOptions::default();
        }
    };

    if !has_known {
        opts.known_default_sheets = opts
            .custom_sheets
            .iter()
            .filter(|s| !s.sheet_id.is_empty())
            .map(|s| s.sheet_id.clone())
            .collect();
    }

    if let Err(err) = opts.validate() {
        tracing::warn!(?path, %err, "settings reset");
        return InstallOptions::default();
    }

    add_new_default_sheets(&mut opts);
    migrate_v070_name_tab_order(&mut opts);
    opts
}

pub fn save_options(opts: &InstallOptions) -> Result<(), OptionsError> {
    let json = serde_json::to_string_pretty(opts)?;
    fs::write(settings_path(), json)?;
    Ok(())
}

// --- Settings Profiles (v1.0+) ---

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsProfile {
    pub id: String,
    pub name: String,
    pub updated_at: u64,
    pub options: InstallOptions,
}

pub fn profiles_path() -> PathBuf {
    app_data_dir().join("profiles.json")
}

pub fn load_profiles() -> Vec<SettingsProfile> {
    let path = profiles_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<SettingsProfile>>(&raw) {
        Ok(list) => list
            .into_iter()
            .filter(|p| p.options.validate().is_ok())
            .collect(),
        Err(err) => {
            tracing::warn!(?path, %err, "profiles.json unreadable; ignoring");
            Vec::new()
        }
    }
}

pub fn save_profiles(profiles: &[SettingsProfile]) -> Result<(), OptionsError> {
    let json = serde_json::to_string_pretty(profiles)?;
    fs::write(profiles_path(), json)?;
    Ok(())
}

pub fn upsert_profile(profile: SettingsProfile) -> Result<Vec<SettingsProfile>, OptionsError> {
    profile.options.validate()?;
    let mut profiles = load_profiles();
    if let Some(existing) = profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        profiles.push(profile);
    }
    save_profiles(&profiles)?;
    Ok(profiles)
}

pub fn delete_profile(id: &str) -> Result<Vec<SettingsProfile>, OptionsError> {
    let mut profiles = load_profiles();
    profiles.retain(|p| p.id != id);
    save_profiles(&profiles)?;
    Ok(profiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn with_temp_data<F: FnOnce()>(name: &str, f: F) {
        let _guard = crate::paths::TEST_ENV_LOCK.lock().unwrap();
        let dir = env::temp_dir().join(format!("thaiw3_opts_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let prev = env::var_os("THAIW3SETUP_DATA");
        unsafe { env::set_var("THAIW3SETUP_DATA", &dir) };
        f();
        match prev {
            Some(v) => unsafe { env::set_var("THAIW3SETUP_DATA", v) },
            None => unsafe { env::remove_var("THAIW3SETUP_DATA") },
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_roundtrip_and_validation() {
        with_temp_data("roundtrip", || {
            let mut opts = InstallOptions::default();
            opts.font = "Prompt".into();
            opts.size1 = 32;
            opts.thai_logo = true;
            opts.sub_x = -12.5;
            opts.compat = vec!["inkandiron".into()];
            opts.validate().unwrap();
            save_options(&opts).unwrap();

            let loaded = load_options();
            assert_eq!(loaded, opts);
        });
    }

    #[test]
    fn legacy_settings_default_inline_names_true_and_false_roundtrips() {
        with_temp_data("inline_names", || {
            let legacy_json = serde_json::json!({
                "font": "CSPraKas",
                "mode": "thai"
            });
            fs::write(settings_path(), legacy_json.to_string()).unwrap();
            let loaded = load_options();
            assert!(loaded.inline_names);

            let mut opts = loaded;
            opts.inline_names = false;
            save_options(&opts).unwrap();
            let reloaded = load_options();
            assert!(!reloaded.inline_names);
        });
    }

    #[test]
    fn validation_rejects_bad_fields() {
        let mut opts = InstallOptions::default();
        opts.font = "NonExistent".into();
        assert!(opts.validate().is_err());

        opts = InstallOptions::default();
        opts.color1 = "#12345".into();
        assert!(opts.validate().is_err());

        opts = InstallOptions::default();
        opts.size2 = 99;
        assert!(opts.validate().is_err());

        opts = InstallOptions::default();
        opts.sub_x = 120.0;
        assert!(opts.validate().is_err());
    }

    #[test]
    fn legacy_settings_missing_known_default_sheets_migrates() {
        with_temp_data("legacy", || {
            let legacy_json = serde_json::json!({
                "font": "Sarabun",
                "custom_sheets": [
                    {
                        "sheet_id": COMMUNITY_ID,
                        "name": "ชุมชน",
                        "enabled": true
                    }
                ]
            });
            fs::write(settings_path(), legacy_json.to_string()).unwrap();

            let loaded = load_options();
            assert_eq!(loaded.font, "Sarabun");
            // Legacy community sheet got its default tab filled in
            assert_eq!(loaded.custom_sheets[0].tab, UNTRANSLATED_TAB);
            // Missing default name tabs were added as disabled for existing installs
            let char_tab = loaded
                .custom_sheets
                .iter()
                .find(|s| s.tab == TAB_CHARACTERS)
                .expect("character name tab added");
            assert!(!char_tab.enabled);
            assert!(loaded
                .known_default_sheets
                .contains(&format!("{COMMUNITY_ID}#{TAB_CHARACTERS}")));
        });
    }

    #[test]
    fn profile_store_crud() {
        with_temp_data("profiles", || {
            assert!(load_profiles().is_empty());

            let mut opts = InstallOptions::default();
            opts.font = "Mahaniyom".into();
            let p1 = SettingsProfile {
                id: "p1".into(),
                name: "โปรไฟล์ใหญ่".into(),
                updated_at: 100,
                options: opts.clone(),
            };
            let list = upsert_profile(p1).unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].options.font, "Mahaniyom");

            let mut opts2 = opts;
            opts2.size1 = 36;
            let list = upsert_profile(SettingsProfile {
                id: "p1".into(),
                name: "โปรไฟล์ใหญ่ (แก้แล้ว)".into(),
                updated_at: 200,
                options: opts2,
            })
            .unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].options.size1, 36);

            let list = delete_profile("p1").unwrap();
            assert!(list.is_empty());
        });
    }

    #[test]
    fn add_new_default_sheets_inserts_regular_before_name_tabs_and_preserves_user_sheets() {
        let mut opts = InstallOptions::default();
        // Simulate an older settings state missing built-in "ตรวจทานทั้งเกม" while having a user sheet after name tabs
        let review_id = "1OOE6UWlNKStiXNJmRq68JjUnvSdxu7tFJ1q-p4npWjQ";
        opts.custom_sheets.retain(|s| s.sheet_id != review_id);
        opts.known_default_sheets.retain(|k| k != review_id);
        opts.custom_sheets.push(CustomSheetConfig {
            sheet_id: "user-sheet-after-names".into(),
            name: "User Sheet".into(),
            enabled: true,
            ..Default::default()
        });

        add_new_default_sheets(&mut opts);

        let review_pos = opts
            .custom_sheets
            .iter()
            .position(|s| s.sheet_id == review_id)
            .unwrap();
        let first_name_pos = opts.custom_sheets.iter().position(is_name_tab).unwrap();
        let user_pos = opts
            .custom_sheets
            .iter()
            .position(|s| s.sheet_id == "user-sheet-after-names")
            .unwrap();

        assert!(review_pos < first_name_pos);
        assert!(user_pos > first_name_pos);
    }

    #[test]
    fn v070_corrupted_order_migrates_once_preserving_user_sheets() {
        with_temp_data("migrate_v070", || {
            let defaults = default_sheets();
            let mut corrupted: Vec<CustomSheetConfig> =
                defaults.iter().filter(|s| is_name_tab(s)).cloned().collect();
            corrupted.extend(defaults.iter().filter(|s| !is_name_tab(s)).cloned());
            corrupted.push(CustomSheetConfig {
                sheet_id: "user-full-thai".into(),
                name: "ตรวจทานทั้งเกม (ชื่อไทย)".into(),
                enabled: true,
                ..Default::default()
            });

            let legacy_json = serde_json::json!({
                "font": "CSPraKas",
                "custom_sheets": corrupted,
                "known_default_sheets": defaults.iter().map(sheet_key).collect::<Vec<_>>()
            });
            fs::write(settings_path(), legacy_json.to_string()).unwrap();

            let loaded = load_options();
            assert!(loaded.sheet_order_migrated);

            let first_name_pos = loaded.custom_sheets.iter().position(is_name_tab).unwrap();
            let last_name_pos = loaded.custom_sheets.iter().rposition(is_name_tab).unwrap();
            let improve_pos = loaded
                .custom_sheets
                .iter()
                .position(|s| s.sheet_id == "1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg")
                .unwrap();
            let user_pos = loaded
                .custom_sheets
                .iter()
                .position(|s| s.sheet_id == "user-full-thai")
                .unwrap();

            assert!(improve_pos < first_name_pos);
            assert!(user_pos > last_name_pos);
        });
    }

    #[test]
    fn issue34_order_and_already_migrated_order_are_untouched() {
        with_temp_data("issue34_untouched", || {
            // Case 1: Issue #34 order (built-ins before name tabs, user sheet after name tabs, flag absent)
            let mut issue34_sheets = default_sheets();
            issue34_sheets.push(CustomSheetConfig {
                sheet_id: "user-full-thai".into(),
                name: "ตรวจทานทั้งเกม (ชื่อไทย)".into(),
                enabled: true,
                ..Default::default()
            });
            let json1 = serde_json::json!({
                "font": "CSPraKas",
                "custom_sheets": issue34_sheets,
                "known_default_sheets": default_sheets().iter().map(sheet_key).collect::<Vec<_>>()
            });
            fs::write(settings_path(), json1.to_string()).unwrap();

            let loaded1 = load_options();
            assert!(loaded1.sheet_order_migrated);
            assert_eq!(loaded1.custom_sheets, issue34_sheets);

            // Case 2: sheet_order_migrated = true, user intentionally moved name tabs to index 0
            let defaults = default_sheets();
            let mut intentional_top: Vec<CustomSheetConfig> =
                defaults.iter().filter(|s| is_name_tab(s)).cloned().collect();
            intentional_top.extend(defaults.iter().filter(|s| !is_name_tab(s)).cloned());
            let json2 = serde_json::json!({
                "font": "CSPraKas",
                "sheet_order_migrated": true,
                "custom_sheets": intentional_top,
                "known_default_sheets": defaults.iter().map(sheet_key).collect::<Vec<_>>()
            });
            fs::write(settings_path(), json2.to_string()).unwrap();

            let loaded2 = load_options();
            assert_eq!(loaded2.custom_sheets, intentional_top);
        });
    }
}
