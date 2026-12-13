//! Core domain logic for ThaiW3Setup (Witcher 3 Remastered Thai setup).

pub mod abc_patch;
pub mod assets;
pub mod bundle;
pub mod compat;
pub mod compat_text;
pub mod custom;
pub mod game_credits;
pub mod game_detect;
pub mod installer;
pub mod logo;
pub mod metastore;
pub mod mods_settings;
pub mod net;
pub mod options;
pub mod osutil;
pub mod panel_layout;
pub mod paths;
pub mod pe_version;
pub mod progress;
pub mod recap_script;
pub mod report;
pub mod report_guide;
pub mod rich_color;
pub mod script_patcher;
pub mod search;
pub mod sheet;
pub mod survey;
pub mod swf_font;
pub mod text_builder;
pub mod thai_wrap;
pub mod update;
pub mod w3strings;
pub mod wine;

pub const APP_NAME: &str = "ThaiW3Setup";
pub const APP_TITLE: &str = "Witcher 3 Remastered - ติดตั้งภาษาไทย";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
