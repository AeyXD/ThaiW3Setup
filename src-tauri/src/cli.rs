//! Dual-mode CLI mirroring `core/cli.py` plus hidden `internal-*` JSON commands for `devtools/`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use regex::bytes::Regex as BytesRegex;
use serde_json::json;

use thaiw3_core::bundle::iter_bundle;
use thaiw3_core::custom::{cached_stats, get_custom_data, merged_overrides};
use thaiw3_core::game_detect::{find_games, identify};
use thaiw3_core::installer::{
    check_coverage, export, export_zip, install, status, uninstall,
};
use thaiw3_core::options::{
    default_sheets, load_options, save_options, sheet_key, InstallOptions, FONTS, MODE_DOUBLE,
    MODE_THAI, SLOT_EN, SLOT_TR,
};
use thaiw3_core::progress::{noop, CancelToken};
use thaiw3_core::sheet::{get_translations, get_translations_for_search, save_json_with_origins};
use thaiw3_core::text_builder::{coverage, is_unused_dev_id, load_merged, thai_for, untranslated};
use thaiw3_core::update::check_for_update_for_install;
use thaiw3_core::w3strings::hash_key;
use thaiw3_core::{APP_NAME, VERSION};

#[derive(Parser)]
#[command(
    name = APP_NAME,
    version = VERSION,
    about = "Thai translation for The Witcher 3 Remastered"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Clone, ValueEnum)]
enum ModeArg {
    Thai,
    Double,
}

#[derive(Clone, ValueEnum)]
enum SlotArg {
    Tr,
    En,
}

#[derive(Args, Clone)]
struct StyleArgs {
    #[arg(long, value_parser = parse_font)]
    font: Option<String>,
    #[arg(long, value_parser = parse_font, help = "Secondary font for dialogue, subtitles, choices, and oneliners")]
    font_dialog: Option<String>,
    #[arg(long, value_parser = parse_font, help = "Secondary font for quest, character, and location titles")]
    font_title: Option<String>,
    #[arg(long, value_parser = parse_font, help = "Secondary font for books, letters, notes, and noticeboards")]
    font_book: Option<String>,
    #[arg(long, value_enum)]
    mode: Option<ModeArg>,
    #[arg(long)]
    english_first: bool,
    #[arg(long)]
    color1: Option<String>,
    #[arg(long)]
    color2: Option<String>,
    #[arg(long)]
    size1: Option<i32>,
    #[arg(long)]
    size2: Option<i32>,
    #[arg(long, help = "Speaker name colour for Geralt")]
    speaker_color_geralt: Option<String>,
    #[arg(long, help = "Speaker name colour for Ciri")]
    speaker_color_ciri: Option<String>,
    #[arg(long, help = "Speaker name colour for other characters / NPCs")]
    speaker_color_other: Option<String>,
    #[arg(long)]
    no_speaker_colors: bool,
    #[arg(long, help = "Hide speaker names in dialogue and cutscenes")]
    no_speaker_dialog: bool,
    #[arg(long, help = "Hide speaker names in gameplay subtitles")]
    no_speaker_sub: bool,
    #[arg(long)]
    no_storybook: bool,
    #[arg(long, help = "Enable Thai game logo on the main menu and start screen")]
    thai_logo: bool,
    #[arg(long, overrides_with = "thai_logo", help = "Disable Thai game logo")]
    no_thai_logo: bool,
    #[arg(long, help = "Translate enabled character/place/monster names inside sentences")]
    inline_names: bool,
    #[arg(long, overrides_with = "inline_names", help = "Keep English proper names inside sentences")]
    no_inline_names: bool,
    #[arg(long)]
    no_subtitle_style: bool,
    #[arg(long, value_enum)]
    slot: Option<SlotArg>,
    #[arg(long, help = "Subtitle offset, percent of screen width")]
    sub_x: Option<f64>,
    #[arg(long, help = "Subtitle offset, percent of screen height")]
    sub_y: Option<f64>,
    #[arg(long, help = "Subtitle box width, percent of default (50-150)")]
    sub_width: Option<i32>,
    #[arg(long, help = "Dialogue line offset, percent of screen width")]
    dialog_x: Option<f64>,
    #[arg(long, help = "Dialogue line offset, percent of screen height")]
    dialog_y: Option<f64>,
    #[arg(long, help = "Dialogue choices offset, percent of screen width")]
    choice_x: Option<f64>,
    #[arg(long, help = "Dialogue choices offset, percent of screen height")]
    choice_y: Option<f64>,
    #[arg(long, help = "Dialogue choices size, percent of default (50-250)")]
    choice_scale: Option<i32>,
    #[arg(
        long,
        value_name = "N,N",
        help = "Enable exactly these custom sheets (numbers from 'custom', 0 = none)"
    )]
    custom: Option<String>,
    #[arg(long, help = "Force re-download of translations")]
    refresh: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Locate The Witcher 3 installations
    Detect,
    /// List or reorder custom translation sheets
    Custom {
        #[arg(
            long = "move",
            num_args = 2,
            value_names = ["FROM", "TO"],
            help = "Move sheet FROM to position TO (1-based) and save order"
        )]
        move_pos: Option<Vec<usize>>,
    },
    /// Check GitHub for a newer version of this setup
    CheckUpdate,
    /// Show current mod install status
    Status {
        #[arg(long)]
        game: Option<String>,
        #[arg(
            value_name = "PATH",
            conflicts_with = "game",
            help = "Path to game folder (shorthand for --game)"
        )]
        path: Option<String>,
    },
    /// Remove installed Thai mods from the game folder
    Uninstall {
        #[arg(long)]
        game: Option<String>,
        #[arg(
            value_name = "PATH",
            conflicts_with = "game",
            help = "Path to game folder (shorthand for --game)"
        )]
        path: Option<String>,
    },
    /// Download the latest translation and count what an install would translate
    Check {
        #[arg(long)]
        game: Option<String>,
        #[arg(
            value_name = "PATH",
            conflicts_with = "game",
            help = "Path to game folder (shorthand for --game)"
        )]
        path: Option<String>,
    },
    /// Install Thai translation mods into the game folder
    Install {
        #[arg(long)]
        game: Option<String>,
        #[command(flatten)]
        style: StyleArgs,
        #[arg(
            long,
            help = "Remove old w3tu mods and move other Thai mods to mods_disabled without asking"
        )]
        yes: bool,
    },
    /// Build the mods into OUT/ThaiW3_mods (or ThaiW3_mods.zip with --zip)
    Export {
        #[arg(long)]
        game: Option<String>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, help = "Write a single ThaiW3_mods.zip archive instead of a folder")]
        zip: bool,
        #[command(flatten)]
        style: StyleArgs,
    },
    /// Internal JSON dump of merged base+DLC .w3strings for devtools
    #[command(name = "internal-dump-merged", hide = true)]
    InternalDumpMerged {
        #[arg(long)]
        game: Option<String>,
        #[arg(long, default_value = "en")]
        lang: String,
    },
    /// Internal JSON dump of untranslated strings + counts for devtools
    #[command(name = "internal-dump-untranslated", hide = true)]
    InternalDumpUntranslated {
        #[arg(long)]
        game: Option<String>,
        #[arg(long)]
        refresh: bool,
        #[arg(long, help = "Comma-separated sheet keys to skip from default_sheets")]
        skip_sheet: Option<String>,
    },
    /// Internal JSON dump of main sheet (or --custom-sheet) translations for devtools
    #[command(name = "internal-export-sheet", hide = true)]
    InternalExportSheet {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        gz_out: Option<PathBuf>,
        #[arg(long)]
        custom_sheet: Option<String>,
        #[arg(long)]
        refresh: bool,
    },
    /// Internal scan of content/*.bundle & *.ws for devtools/game_index.py
    #[command(name = "internal-scan-game-index", hide = true)]
    InternalScanGameIndex {
        #[arg(long)]
        game: Option<String>,
    },
}

fn parse_font(s: &str) -> Result<String, String> {
    if FONTS.iter().any(|(name, _)| *name == s) {
        Ok(s.to_string())
    } else {
        let choices: Vec<&str> = FONTS.iter().map(|(n, _)| *n).collect();
        Err(format!("invalid font '{s}', choose from: {}", choices.join(", ")))
    }
}

fn progress_print(fraction: f32, message: &str) {
    println!("[{:5.1}%] {message}", fraction * 100.0);
    let _ = io::stdout().flush();
}

fn resolve_game_path(arg: Option<String>) -> Result<String, String> {
    if let Some(p) = arg.filter(|s| !s.is_empty()) {
        return Ok(p);
    }
    let games: Vec<_> = find_games().into_iter().filter(|g| g.supported()).collect();
    if let Some(first) = games.first() {
        Ok(first.path.to_string_lossy().into_owned())
    } else {
        Err("Witcher 3 Remastered not found, pass --game PATH".to_string())
    }
}

fn apply_style_args(opts: &mut InstallOptions, style: &StyleArgs) -> Result<(), String> {
    if let Some(ref f) = style.font {
        opts.font = f.clone();
    }
    if style.font_dialog.is_some() || style.font_title.is_some() || style.font_book.is_some() {
        opts.mix_fonts = true;
        if let Some(ref f) = style.font_dialog {
            opts.font_dialog = f.clone();
        }
        if let Some(ref f) = style.font_title {
            opts.font_title = f.clone();
        }
        if let Some(ref f) = style.font_book {
            opts.font_book = f.clone();
        }
    }
    if let Some(ref m) = style.mode {
        opts.mode = match m {
            ModeArg::Thai => MODE_THAI.to_string(),
            ModeArg::Double => MODE_DOUBLE.to_string(),
        };
    }
    if style.english_first {
        opts.thai_first = false;
    }
    if let Some(ref c) = style.color1 {
        opts.color1 = c.clone();
    }
    if let Some(ref c) = style.color2 {
        opts.color2 = c.clone();
    }
    if let Some(s) = style.size1 {
        opts.size1 = s;
    }
    if let Some(s) = style.size2 {
        opts.size2 = s;
    }
    if let Some(ref c) = style.speaker_color_geralt {
        opts.speaker_color_geralt = c.clone();
    }
    if let Some(ref c) = style.speaker_color_ciri {
        opts.speaker_color_ciri = c.clone();
    }
    if let Some(ref c) = style.speaker_color_other {
        opts.speaker_color_other = c.clone();
    }
    if style.no_speaker_colors {
        opts.speaker_colors = false;
    }
    if style.no_speaker_dialog {
        opts.show_speaker_dialog = false;
    }
    if style.no_speaker_sub {
        opts.show_speaker_sub = false;
    }
    if style.no_storybook {
        opts.storybook = false;
    }
    if style.thai_logo {
        opts.thai_logo = true;
    }
    if style.no_thai_logo {
        opts.thai_logo = false;
    }
    if style.inline_names {
        opts.inline_names = true;
    }
    if style.no_inline_names {
        opts.inline_names = false;
    }
    if style.no_subtitle_style {
        opts.subtitle_style = false;
    }
    if let Some(ref sl) = style.slot {
        opts.slot = match sl {
            SlotArg::Tr => SLOT_TR.to_string(),
            SlotArg::En => SLOT_EN.to_string(),
        };
    }
    if let Some(v) = style.sub_x {
        opts.sub_x = v;
    }
    if let Some(v) = style.sub_y {
        opts.sub_y = v;
    }
    if let Some(v) = style.sub_width {
        opts.sub_width = v;
    }
    if let Some(v) = style.dialog_x {
        opts.dialog_x = v;
    }
    if let Some(v) = style.dialog_y {
        opts.dialog_y = v;
    }
    if let Some(v) = style.choice_x {
        opts.choice_x = v;
    }
    if let Some(v) = style.choice_y {
        opts.choice_y = v;
    }
    if let Some(v) = style.choice_scale {
        opts.choice_scale = v;
    }
    if let Some(ref custom_str) = style.custom {
        let mut chosen = HashSet::new();
        for part in custom_str.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let num = trimmed
                .parse::<usize>()
                .map_err(|e| format!("invalid --custom number '{trimmed}': {e}"))?;
            chosen.insert(num);
        }
        for (i, sheet) in opts.custom_sheets.iter_mut().enumerate() {
            sheet.enabled = chosen.contains(&(i + 1));
        }
    }
    Ok(())
}

fn run_inner() -> Result<ExitCode, String> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Detect => {
            let games = find_games();
            for g in &games {
                let store = if g.store.is_empty() { "-" } else { &g.store };
                let line = format!("{}  [{}] {} {}", g.path.display(), store, g.edition, g.version);
                println!("{}", line.trim_end());
                if !g.stale_content.is_empty() {
                    println!("  ! leftover 4.x folders: {}", g.stale_content.join(", "));
                }
                if !g.loose_content.is_empty() {
                    println!("  ! mod files loose in content: {}", g.loose_content.join(", "));
                }
            }
            if games.is_empty() {
                println!("no install found automatically, pass --game PATH");
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::CheckUpdate => {
            match check_for_update_for_install(thaiw3_setup_lib::commands::detect_portable()) {
                Ok(None) => println!("up to date ({VERSION})"),
                Ok(Some(info)) => {
                    println!(
                        "new version {} (current {VERSION})\n{}\n\n{}",
                        info.version, info.download_url, info.notes
                    );
                }
                Err(e) => return Err(format!("update check failed: {e}")),
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Custom { move_pos } => {
            let mut opts = load_options();
            if let Some(pair) = move_pos {
                let len = opts.custom_sheets.len();
                let from = pair[0];
                let to = pair[1];
                if len == 0 || from < 1 || from > len || to < 1 || to > len {
                    return Err(format!(
                        "invalid --move positions {from} {to}: must be within 1..={len}"
                    ));
                }
                let item = opts.custom_sheets.remove(from - 1);
                opts.custom_sheets.insert(to - 1, item);
                save_options(&opts).map_err(|e| e.to_string())?;
            }
            for (i, s) in opts.custom_sheets.iter().enumerate() {
                let (count, percent) = cached_stats(&s.sheet_id, &s.tab);
                let mark = if s.enabled { 'x' } else { ' ' };
                let count_str = count.map(|c| c.to_string()).unwrap_or_else(|| "-".into());
                let pct_str = percent
                    .map(|p| format!("{:.0}%", p * 100.0))
                    .unwrap_or_else(|| "-".into());
                println!(
                    "{}. [{mark}] {}  {}  ({count_str} strings, {pct_str} translated)",
                    i + 1,
                    s.name,
                    sheet_key(s)
                );
            }
            println!("\n(priority: lower lines override earlier lines; disabled name tabs do not overwrite earlier custom sheets)");
            Ok(ExitCode::SUCCESS)
        }
        Commands::Status { game, path } => {
            let game_path = resolve_game_path(game.or(path))?;
            let st = status(&identify(Path::new(&game_path), ""));
            println!("installed: {}", st.installed);
            println!("version: {}", st.version);
            println!("installed_at: {}", st.installed_at);
            println!("percent: {:.2}", st.percent);
            println!("mods: {:?}", st.mods);
            println!("legacy_mods: {:?}", st.legacy_mods);
            println!("foreign_mods: {:?}", st.foreign_mods);
            println!("modified: {:?}", st.modified);
            println!("game_version: {}", st.game_version);
            println!("game_updated: {}", st.game_updated);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Uninstall { game, path } => {
            let game_path = resolve_game_path(game.or(path))?;
            let removed = uninstall(Path::new(&game_path)).map_err(|e| e.to_string())?;
            let text = if removed.is_empty() {
                "-".to_string()
            } else {
                removed.join(", ")
            };
            println!("removed: {text}");
            Ok(ExitCode::SUCCESS)
        }
        Commands::Check { game, path } => {
            let game_path = resolve_game_path(game.or(path))?;
            let mut opts = load_options();
            opts.game_path = game_path.clone();
            let report = check_coverage(&opts, &progress_print).map_err(|e| e.to_string())?;
            let st = status(&identify(Path::new(&game_path), ""));
            println!(
                "translated {}/{} ({:.2}%) from {}, custom overrides {}",
                report.translated,
                report.total,
                report.percent(),
                report.source,
                report.custom
            );
            if st.installed {
                println!("installed: {:.2}%", st.percent);
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Install { game, style, yes } => {
            let game_path = resolve_game_path(game)?;
            let mut opts = load_options();
            opts.game_path = game_path.clone();
            apply_style_args(&mut opts, &style)?;

            let mut confirm = |message: &str| -> bool {
                if yes {
                    return true;
                }
                print!("{message} [y/N] ");
                let _ = io::stdout().flush();
                let mut line = String::new();
                if io::stdin().lock().read_line(&mut line).is_ok() {
                    let ans = line.trim().to_ascii_lowercase();
                    return ans == "y" || ans == "yes";
                }
                false
            };

            let report =
                install(&opts, &progress_print, &mut confirm, style.refresh).map_err(|e| e.to_string())?;
            save_options(&opts).map_err(|e| e.to_string())?;
            print_report(&report, Some(&game_path));
            Ok(ExitCode::SUCCESS)
        }
        Commands::Export {
            game,
            out,
            zip,
            style,
        } => {
            let game_path = resolve_game_path(game)?;
            let mut opts = load_options();
            opts.game_path = game_path.clone();
            apply_style_args(&mut opts, &style)?;

            let cancel = CancelToken::new();
            let report = if zip {
                export_zip(&opts, &out, &progress_print, style.refresh, &cancel)
            } else {
                export(&opts, &out, &progress_print, style.refresh, &cancel)
            }
            .map_err(|e| e.to_string())?;
            save_options(&opts).map_err(|e| e.to_string())?;
            print_report(&report, Some(&game_path));
            Ok(ExitCode::SUCCESS)
        }
        Commands::InternalDumpMerged { game, lang } => {
            let game_path = resolve_game_path(game)?;
            let g = identify(Path::new(&game_path), "");
            if !g.supported() {
                return Err(format!("unsupported game folder: {}", g.label()));
            }
            let mut skipped = Vec::new();
            let merged = load_merged(&g, &lang, &mut skipped)
                .ok_or_else(|| format!("no {lang}.w3strings files found under {}", g.path.display()))?;
            let strings: BTreeMap<String, &String> = merged
                .strings
                .iter()
                .map(|(id, s)| (id.to_string(), s))
                .collect();
            let keys: BTreeMap<String, u32> = merged
                .keys
                .iter()
                .map(|(id, k)| (id.to_string(), *k))
                .collect();
            let payload = json!({
                "game_path": g.path.display().to_string(),
                "language": lang,
                "strings": strings,
                "keys": keys,
            });
            println!("{}", serde_json::to_string(&payload).map_err(|e| e.to_string())?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::InternalDumpUntranslated {
            game,
            refresh,
            skip_sheet,
        } => {
            let game_path = resolve_game_path(game)?;
            let g = identify(Path::new(&game_path), "");
            if !g.supported() {
                return Err(format!("unsupported game folder: {}", g.label()));
            }
            let skip_set: HashSet<String> = skip_sheet
                .unwrap_or_default()
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let sheets: Vec<_> = if skip_set.is_empty() {
                load_options().custom_sheets
            } else {
                default_sheets()
                    .into_iter()
                    .filter(|s| !skip_set.contains(&sheet_key(s)))
                    .collect()
            };
            let tr = get_translations(refresh, true, &noop).map_err(|e| e.to_string())?;
            let mut overrides = merged_overrides(&sheets, refresh, &noop);
            overrides.apply_rework_priority(&tr);
            let pending =
                untranslated(&g, &tr.thai, Some(&tr.by_text), &overrides).map_err(|e| e.to_string())?;
            let (translated, total) =
                coverage(&g, &tr.thai, Some(&tr.by_text), &overrides).map_err(|e| e.to_string())?;
            let mut thai_strings: BTreeMap<String, String> = BTreeMap::new();
            if let Some(m) = load_merged(&g, "en", &mut Vec::new()) {
                for (id, en_txt) in m.strings {
                    if is_unused_dev_id(id) {
                        continue;
                    }
                    if let Some(th) = thai_for(id, &en_txt, &tr.thai, Some(&tr.by_text), &overrides) {
                        thai_strings.insert(id.to_string(), th.to_string());
                    }
                }
            }
            let pending_str: BTreeMap<String, String> = pending
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
            let payload = json!({
                "game_path": g.path.display().to_string(),
                "source": tr.source,
                "translated": translated,
                "total": total,
                "untranslated": pending_str,
                "thai_effective": thai_strings,
            });
            println!("{}", serde_json::to_string(&payload).map_err(|e| e.to_string())?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::InternalExportSheet {
            out,
            gz_out,
            custom_sheet,
            refresh,
        } => {
            if let Some(sheet_id) = custom_sheet {
                let mut pool = HashMap::new();
                let data = get_custom_data(&sheet_id, refresh, true, &noop, "", &mut pool);
                let strings: BTreeMap<String, String> = data
                    .strings
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect();
                let json_str = serde_json::to_string(&json!({
                    "sheet_id": sheet_id,
                    "title": data.title,
                    "strings": strings,
                }))
                .map_err(|e| e.to_string())?;
                if let Some(out_path) = out {
                    std::fs::write(&out_path, json_str).map_err(|e| e.to_string())?;
                } else {
                    println!("{json_str}");
                }
                return Ok(ExitCode::SUCCESS);
            }

            let tr = get_translations_for_search(refresh, true, &noop).map_err(|e| e.to_string())?;
            if let Some(ref gz_path) = gz_out {
                save_json_with_origins(
                    gz_path,
                    &tr.thai,
                    &tr.by_text,
                    tr.fetched_at,
                    &tr.origin_sheets,
                    &tr.id_origins,
                    &tr.text_origins,
                )
                .map_err(|e| e.to_string())?;
            }
            let thai: BTreeMap<String, String> = tr
                .thai
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
            let payload = json!({
                "source": tr.source,
                "fetched_at": tr.fetched_at,
                "thai": thai,
                "by_text": tr.by_text,
            });
            let json_str = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
            if let Some(out_path) = out {
                std::fs::write(&out_path, json_str).map_err(|e| e.to_string())?;
            } else if gz_out.is_none() {
                println!("{json_str}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::InternalScanGameIndex { game } => {
            let game_path = resolve_game_path(game)?;
            let g = identify(Path::new(&game_path), "");
            if !g.supported() {
                return Err(format!("unsupported game folder: {}", g.label()));
            }
            let payload = scan_game_index(&g.path)?;
            println!("{}", serde_json::to_string(&payload).map_err(|e| e.to_string())?);
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_report(report: &thaiw3_core::installer::InstallReport, game_path: Option<&str>) {
    println!(
        "translated {}/{} ({:.2}%) from {}, custom overrides {}",
        report.translated,
        report.total,
        report.percent(),
        report.source,
        report.custom
    );
    println!("mods: {}", report.mods.join(", "));
    if !report.output.is_empty() {
        if let Some(gp) = game_path {
            let mods_dir = identify(Path::new(gp), "").mods_dir();
            println!(
                "output: {}  (copy these folders into {})",
                report.output,
                mods_dir.display()
            );
        } else {
            println!("output: {}", report.output);
        }
    }
    for w in &report.warnings {
        println!("warning: {w}");
    }
}

fn scan_game_index(game_root: &Path) -> Result<serde_json::Value, String> {
    let g = identify(game_root, "");
    let mut skipped = Vec::new();
    let english = load_merged(&g, "en", &mut skipped)
        .ok_or_else(|| "no en.w3strings found".to_string())?;
    let keys: HashSet<u32> = english.keys.values().copied().collect();
    let ids: HashSet<u32> = english
        .strings
        .iter()
        .filter(|(_, text)| {
            !text.trim().is_empty()
                && text.chars().count() <= 80
                && !text.contains('<')
                && !text.contains('\n')
        })
        .map(|(&sid, _)| sid)
        .collect();

    let word_re = BytesRegex::new(r"[A-Za-z][A-Za-z0-9_\-]{2,80}").unwrap();
    let phrase_re = BytesRegex::new(r"[A-Za-z][A-Za-z0-9_\- ]{2,80}").unwrap();

    let mut found_keys: HashMap<u32, (String, BTreeSet<String>)> = HashMap::new();
    let mut journal: HashMap<u32, BTreeSet<String>> = HashMap::new();
    let mut entities: HashMap<u32, Vec<String>> = HashMap::new();

    let add_words = |data: &[u8],
                     source: &str,
                     use_phrase: bool,
                     prefixes: &[&str],
                     found: &mut HashMap<u32, (String, BTreeSet<String>)>| {
        let mut words: HashSet<String> = HashSet::new();
        for m in word_re.find_iter(data) {
            if let Ok(s) = std::str::from_utf8(m.as_bytes()) {
                words.insert(s.trim().to_ascii_lowercase());
            }
        }
        if use_phrase {
            for m in phrase_re.find_iter(data) {
                if let Ok(s) = std::str::from_utf8(m.as_bytes()) {
                    words.insert(s.trim().to_ascii_lowercase());
                }
            }
        }
        for w in words {
            for &prefix in prefixes {
                let full = format!("{prefix}{w}");
                let h = hash_key(&full);
                if keys.contains(&h) {
                    let entry = found
                        .entry(h)
                        .or_insert_with(|| (full, BTreeSet::new()));
                    entry.1.insert(source.to_string());
                }
            }
        }
    };

    let content_dir = game_root.join("content");
    let mut ws_files = Vec::new();
    let mut bundles = Vec::new();
    let mut stack = vec![content_dir];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
                if ext.eq_ignore_ascii_case("ws") {
                    ws_files.push(p);
                } else if ext.eq_ignore_ascii_case("bundle")
                    && std::fs::metadata(&p).is_ok_and(|m| m.len() <= 3_000_000_000)
                {
                    bundles.push(p);
                }
            }
        }
    }
    ws_files.sort();
    bundles.sort();

    for path in ws_files {
        if let Ok(bytes) = std::fs::read(&path) {
            add_words(&bytes, "ws", false, &[""], &mut found_keys);
        }
    }

    let wanted_exts = [
        ".xml", ".csv", ".w2ent", ".w2scene", ".w2phase", ".w2cutscene", ".w2comm", ".w2quest",
        ".journal", ".reddlc", ".w2em", ".w2qm",
    ];

    for bundle in bundles {
        let files = iter_bundle(&bundle, |name, size| {
            let low = name.to_ascii_lowercase();
            size <= 50_000_000 && wanted_exts.iter().any(|e| low.ends_with(e))
        })
        .map_err(|e| e.to_string())?;
        for f in files {
            let low = f.path.to_ascii_lowercase();
            let ext = Path::new(&low)
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| format!(".{e}"))
                .unwrap_or_default();
            if ext == ".xml" || ext == ".csv" {
                let base = Path::new(&low)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&low);
                add_words(&f.data, base, true, &[""], &mut found_keys);
            } else if ext == ".w2em" || ext == ".w2qm" {
                add_words(&f.data, &ext, false, &["", "map_location_"], &mut found_keys);
            } else {
                add_words(&f.data, &ext, false, &[""], &mut found_keys);
            }

            if ext == ".journal" {
                let parts: Vec<&str> = low.split('\\').collect();
                if let Some(pos) = parts[..parts.len().saturating_sub(1)]
                    .iter()
                    .position(|&p| p == "journal")
                {
                    if let Some(sec) = parts.get(pos + 1).filter(|_| pos + 1 < parts.len() - 1) {
                        for win in f.data.windows(8) {
                            if &win[..4] == b"\x08\x00\x00\x00" {
                                let sid = u32::from_le_bytes(win[4..8].try_into().unwrap());
                                if ids.contains(&sid) {
                                    journal.entry(sid).or_default().insert((*sec).to_string());
                                }
                            }
                        }
                    }
                }
            } else if ext == ".w2ent" {
                for win in f.data.windows(8) {
                    if &win[..4] == b"\x08\x00\x00\x00" {
                        let sid = u32::from_le_bytes(win[4..8].try_into().unwrap());
                        if ids.contains(&sid) {
                            let list = entities.entry(sid).or_default();
                            if list.len() < 10 && !list.contains(&f.path) {
                                list.push(f.path.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    let keys_out: BTreeMap<String, (&String, Vec<&String>)> = found_keys
        .iter()
        .map(|(h, (name, srcs))| (h.to_string(), (name, srcs.iter().collect())))
        .collect();
    let journal_out: BTreeMap<String, Vec<&String>> = journal
        .iter()
        .map(|(sid, secs)| (sid.to_string(), secs.iter().collect()))
        .collect();
    let entities_out: BTreeMap<String, &Vec<String>> = entities
        .iter()
        .map(|(sid, paths)| (sid.to_string(), paths))
        .collect();

    Ok(json!({
        "keys": keys_out,
        "journal": journal_out,
        "entities": entities_out,
    }))
}

pub fn run_cli() -> ExitCode {
    match run_inner() {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_positional_and_flag_game_paths() {
        let parsed = Cli::try_parse_from(["ThaiW3Setup", "status", "/games/w3"]).unwrap();
        match parsed.cmd {
            Commands::Status { game, path } => {
                assert_eq!(game, None);
                assert_eq!(path.as_deref(), Some("/games/w3"));
            }
            _ => panic!("expected Status command"),
        }

        let parsed = Cli::try_parse_from(["ThaiW3Setup", "status", "--game", "/games/w3"]).unwrap();
        match parsed.cmd {
            Commands::Status { game, path } => {
                assert_eq!(game.as_deref(), Some("/games/w3"));
                assert_eq!(path, None);
            }
            _ => panic!("expected Status command"),
        }

        let parsed = Cli::try_parse_from(["ThaiW3Setup", "status"]).unwrap();
        match parsed.cmd {
            Commands::Status { game, path } => {
                assert_eq!(game, None);
                assert_eq!(path, None);
            }
            _ => panic!("expected Status command"),
        }

        let parsed = Cli::try_parse_from(["ThaiW3Setup", "uninstall", "/games/w3"]).unwrap();
        match parsed.cmd {
            Commands::Uninstall { game, path } => {
                assert_eq!(game, None);
                assert_eq!(path.as_deref(), Some("/games/w3"));
            }
            _ => panic!("expected Uninstall command"),
        }

        let parsed = Cli::try_parse_from(["ThaiW3Setup", "check", "/games/w3"]).unwrap();
        match parsed.cmd {
            Commands::Check { game, path } => {
                assert_eq!(game, None);
                assert_eq!(path.as_deref(), Some("/games/w3"));
            }
            _ => panic!("expected Check command"),
        }

        assert!(Cli::try_parse_from([
            "ThaiW3Setup",
            "status",
            "--game",
            "/a",
            "/b",
        ])
        .is_err());

        let parsed = Cli::try_parse_from(["ThaiW3Setup", "custom"]).unwrap();
        match parsed.cmd {
            Commands::Custom { move_pos } => assert_eq!(move_pos, None),
            _ => panic!("expected Custom command"),
        }

        let parsed =
            Cli::try_parse_from(["ThaiW3Setup", "custom", "--move", "15", "7"]).unwrap();
        match parsed.cmd {
            Commands::Custom { move_pos } => assert_eq!(move_pos, Some(vec![15, 7])),
            _ => panic!("expected Custom command"),
        }
    }
}
