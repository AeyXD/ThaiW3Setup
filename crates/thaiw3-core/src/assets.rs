//! Font and Storybook bundles taken from w3tu, repacked for the target game.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::bundle::{read_bundle, write_bundle, BundleError, BundleFile};
use crate::metastore::{build_metastore, BundleLayout};
use crate::options::FontMix;
use crate::paths::assets_dir;
use crate::swf_font::{
    add_empty_glyph, alias_glyphs, embed_font_faces, SwfFontError, FACE_BOOK, FACE_DIALOG,
    FACE_TITLE,
};

pub const FONT_PATH: &str = "gameplay\\gui_new\\swf\\witcher3\\fonts_en.redswf";
pub const PREVIEW_SCENES: &[&str] = &[
    "dialog",
    "gameplay",
    "bestiary",
    "inventory",
    "book",
    "menu",
    "inline_names",
];
pub const BREAK_CHAR: char = '\u{200a}';
pub const NBSP_CHAR: char = '\u{00a0}';

pub fn glyph_aliases() -> HashMap<u16, u16> {
    HashMap::from([
        (0x0130, b'I' as u16),
        (0x0131, b'i' as u16),
        (NBSP_CHAR as u16, b' ' as u16),
    ])
}

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("{0}")]
    Invalid(String),
    #[error("Bundle error: {0}")]
    Bundle(#[from] BundleError),
    #[error("SWF font error: {0}")]
    Swf(#[from] SwfFontError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn font_bundle(font: &str) -> PathBuf {
    assets_dir().join("fonts").join(format!("{font}.bundle"))
}

pub fn storybook_bundle() -> PathBuf {
    assets_dir().join("storybook.bundle")
}

pub fn layout_background(name: &str) -> PathBuf {
    assets_dir().join("layout_bg").join(format!("{name}.jpg"))
}

pub fn help_image(name: &str) -> PathBuf {
    assets_dir().join("help").join(format!("{name}.jpg"))
}

/// Locate a clean 1920x1080 scene background under `assets/preview/` if present.
pub fn preview_image(scene: &str) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("preview");
        for ext in ["webp", "jpg", "jpeg", "png"] {
            let p = dev_dir.join(format!("{scene}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }

    let dir = assets_dir().join("preview");
    for ext in ["webp", "jpg", "jpeg", "png"] {
        let p = dir.join(format!("{scene}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Locate a dev-only reference screenshot (with original text) under `devtools/preview_refs/`.
#[cfg(debug_assertions)]
pub fn dev_preview_ref_image(scene: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("devtools")
        .join("preview_refs");
    for ext in ["png", "webp", "jpg", "jpeg"] {
        let p = dir.join(format!("{scene}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(not(debug_assertions))]
pub fn dev_preview_ref_image(_scene: &str) -> Option<PathBuf> {
    None
}

pub fn font_files(font: &str) -> Result<Vec<BundleFile>, AssetError> {
    let aliases = glyph_aliases();
    let mut files = Vec::new();
    for f in read_bundle(&font_bundle(font))? {
        if f.path == FONT_PATH {
            let with_break = add_empty_glyph(&f.data, BREAK_CHAR as u16)?;
            let patched = alias_glyphs(&with_break, &aliases)?;
            files.push(BundleFile {
                path: f.path,
                data: patched,
            });
        }
    }
    if files.is_empty() {
        return Err(AssetError::Invalid(format!(
            "ฟอนต์ {font} ไม่มีไฟล์ {FONT_PATH}"
        )));
    }
    Ok(files)
}

pub fn font_files_mixed(mix: &FontMix) -> Result<Vec<BundleFile>, AssetError> {
    let mut base = font_files(&mix.base)?;
    if !mix.is_mixed() {
        return Ok(base);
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
    base[0].data = embed_font_faces(&base[0].data, &extras)?;
    Ok(base)
}

pub fn storybook_files(_slot: &str) -> Result<Vec<BundleFile>, AssetError> {
    let files = read_bundle(&storybook_bundle())?;
    let en: Vec<BundleFile> = files
        .iter()
        .map(|f| BundleFile {
            path: f.path.replace("_tr.subs", "_en.subs"),
            data: f.data.clone(),
        })
        .collect();
    let mut all = files;
    all.extend(en);
    Ok(all)
}

pub fn write_mod_content(
    content_dir: &Path,
    files: &[BundleFile],
) -> Result<[&'static str; 2], AssetError> {
    fs::create_dir_all(content_dir)?;
    let (size, data_offset, entries) = write_bundle(&content_dir.join("blob0.bundle"), files)?;
    let meta = build_metastore(&BundleLayout {
        name: "blob0.bundle",
        size,
        data_offset,
        entries: &entries,
    });
    fs::write(content_dir.join("metadata.store"), meta)?;
    Ok(["blob0.bundle", "metadata.store"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::FONTS;
    use std::env;

    #[test]
    fn bundled_fonts_and_storybook_roundtrip_into_mod_content() {
        let tmp = env::temp_dir().join(format!("thaiw3_assets_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        for &(font, _) in FONTS {
            let files = font_files(font).unwrap();
            let out = tmp.join(font);
            let written = write_mod_content(&out, &files).unwrap();
            assert_eq!(written, ["blob0.bundle", "metadata.store"]);
            let back = read_bundle(&out.join("blob0.bundle")).unwrap();
            assert_eq!(files, back);
        }

        let sb = storybook_files("tr").unwrap();
        let tr_n = sb.iter().filter(|f| f.path.ends_with("_tr.subs")).count();
        let en_n = sb.iter().filter(|f| f.path.ends_with("_en.subs")).count();
        assert!(tr_n > 0 && tr_n == en_n);

        // Verify each storybook .subs file decodes as valid UTF-16LE/BE with BOM & numeric cue header.
        for f in &sb {
            assert!(f.data.len() >= 2);
            let units: Vec<u16> = if f.data.starts_with(&[0xFF, 0xFE]) {
                f.data[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect()
            } else if f.data.starts_with(&[0xFE, 0xFF]) {
                f.data[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect()
            } else {
                f.data
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect()
            };
            let text = String::from_utf16(&units).unwrap();
            assert!(!text.contains('\0'));
            let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap().trim();
            assert!(first_line.chars().all(|c| c.is_ascii_digit()));
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
