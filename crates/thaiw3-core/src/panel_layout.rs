//! Readable description text in the journal, glossary, letter and notice board panels.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;

use flate2::write::ZlibEncoder;
use flate2::{Compression, Decompress, FlushDecompress, Status};
use thiserror::Error;

use crate::abc_patch::{constant_sets, DO_ABC};
use crate::bundle::{iter_bundle, BundleFile};
use crate::logo::{fix_crcs, read_cr2w, GUI_BUNDLE};
use crate::options::FontMix;
use crate::progress::ProgressCallback;
use crate::swf_font::{FACE_BOOK, FACE_DIALOG, FACE_TITLE};

pub const PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\glossary\\",
    "gameplay\\gui_new\\swf\\journal\\",
    "gameplay\\gui_new\\swf\\overlay\\panel_overlay.redswf",
    "gameplay\\gui_new\\swf\\noticeboard\\panel_noticeboard.redswf",
    "gameplay\\gui_new\\swf\\common\\componentslib.redswf",
    "gameplay\\gui_new\\swf\\common\\panel_common.redswf",
    "gameplay\\gui_new\\swf\\character\\panel_character.redswf",
    "gameplay\\gui_new\\swf\\loading\\",
    "gameplay\\gui_new\\swf\\mainmenu\\panel_recapmovies.redswf",
    "gameplay\\gui_new\\swf\\mainmenu\\panel_startupmovies.redswf",
    "gameplay\\gui_new\\swf\\witcher3\\hud_subtitles.redswf",
];

pub const STARTUP_BUNDLE: &str = "startup.bundle";
pub const STARTUP_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\inventory\\panel_inventory.redswf",
    "gameplay\\gui_new\\swf\\popups\\popup_tutorial.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_subtitles.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_dialog.redswf",
];

pub const DEFINE_EDIT_TEXT: u16 = 37;
pub const DEFINE_SPRITE: u16 = 39;
const PLACE_OBJECT2: u16 = 26;
const PLACE_OBJECT3: u16 = 70;
const SYMBOL_CLASS: u16 = 76;
pub const ALIGN_LEFT: u8 = 0;
pub const ALIGN_JUSTIFY: u8 = 3;
pub const TWIPS: i32 = 20;
pub const BODY_MIN_HEIGHT: i32 = 80 * TWIPS;
pub const BODY_LEADING: i16 = (16 * TWIPS) as i16;
pub const ROW_PANELS: &[&str] = &["gameplay\\gui_new\\swf\\common\\componentslib.redswf"];
pub const ROW_GAP: i32 = 8;
pub const TOOLTIP_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\common\\componentslib.redswf",
    "gameplay\\gui_new\\swf\\character\\panel_character.redswf",
];
pub const TOOLTIP_MIN_HEIGHT: i32 = 40 * TWIPS;

pub const DIALOG_STARTUP_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\hud\\hud_dialog.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_subtitles.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_oneliners.redswf",
];
pub const DIALOG_GUI_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\witcher3\\hud_subtitles.redswf",
];

pub const TITLE_STARTUP_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\hud\\hud_quests.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_journalupdate.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_questfeed.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_enemyfocus.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_bossfocus.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_minimap2.redswf",
];
pub const TITLE_GUI_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\worldmap\\panel_worldmap.redswf",
    "gameplay\\gui_new\\swf\\journal\\panel_journal_quests.redswf",
    "gameplay\\gui_new\\swf\\glossary\\panel_glossary_encyclopedia.redswf",
    "gameplay\\gui_new\\swf\\glossary\\panel_glossary_bestiary.redswf",
];

pub const BOOK_STARTUP_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\hud\\hud_areainfo.redswf",
    "gameplay\\gui_new\\swf\\hud\\hud_timelapse.redswf",
];
pub const BOOK_GUI_PANELS: &[&str] = &[
    "gameplay\\gui_new\\swf\\glossary\\panel_glossary_books.redswf",
    "gameplay\\gui_new\\swf\\noticeboard\\panel_noticeboard.redswf",
    "gameplay\\gui_new\\swf\\infopopup\\panel_infopopup.redswf",
    "gameplay\\gui_new\\swf\\poster\\panel_poster.redswf",
];

pub const OVERLAY_PANEL: &str = "gameplay\\gui_new\\swf\\overlay\\panel_overlay.redswf";
pub const BOOK_POPUP_SYMBOL: &str = "BookPopupRef";

const NORMAL_FONT_CLASS: &[u8] = b"$NormalFont";
const ABC_NORMAL_FONT: &[u8] = b"\x0b$NormalFont";

#[derive(Debug, Error)]
pub enum LayoutError {
    #[error("{0}")]
    Invalid(String),
    #[error("Bundle error: {0}")]
    Bundle(#[from] crate::bundle::BundleError),
    #[error("CR2W error: {0}")]
    Logo(#[from] crate::logo::LogoError),
    #[error("ABC error: {0}")]
    Abc(#[from] crate::abc_patch::AbcError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextField {
    pub align: usize,
    pub text: usize,
    pub text_len: usize,
    pub height: i32,
    pub multiline: bool,
}

fn rect_len(d: &[u8], p: usize) -> usize {
    (5 + 4 * (d[p] >> 3) as usize).div_ceil(8)
}

fn rect_height(d: &[u8], p: usize) -> i32 {
    let nbits = (d[p] >> 3) as usize;
    let rlen = rect_len(d, p);
    let mut bits: u64 = 0;
    for &b in &d[p..p + rlen] {
        bits = (bits << 8) | u64::from(b);
    }
    bits >>= rlen * 8 - 5 - 4 * nbits;
    let mask = (1u64 << nbits) - 1;
    let signed = |v: u64| -> i32 {
        if nbits > 0 && ((v >> (nbits - 1)) & 1) != 0 {
            (v as i64 - (1i64 << nbits)) as i32
        } else {
            v as i32
        }
    };
    signed(bits & mask) - signed((bits >> nbits) & mask)
}

fn tag_spans(body: &[u8], mut p: usize, end: usize, out: &mut Vec<(u16, usize, usize)>) {
    while p + 2 <= end {
        let code_len = u16::from_le_bytes([body[p], body[p + 1]]);
        p += 2;
        let code = code_len >> 6;
        let mut ln = (code_len & 0x3F) as usize;
        if ln == 0x3F {
            if p + 4 > end {
                break;
            }
            ln = u32::from_le_bytes([body[p], body[p + 1], body[p + 2], body[p + 3]]) as usize;
            p += 4;
        }
        if p + ln > end {
            break;
        }
        out.push((code, p, ln));
        if code == DEFINE_SPRITE {
            tag_spans(body, p + 4, p + ln, out);
        }
        p += ln;
        if code == 0 {
            break;
        }
    }
}

pub fn text_fields(body: &[u8]) -> Vec<TextField> {
    let mut spans = Vec::new();
    tag_spans(body, rect_len(body, 0) + 4, body.len(), &mut spans);
    let mut found = Vec::new();

    for (code, start, _ln) in spans {
        if code != DEFINE_EDIT_TEXT {
            continue;
        }
        let height = rect_height(body, start + 2);
        let mut p = start + 2 + rect_len(body, start + 2);
        let f1 = body[p];
        let f2 = body[p + 1];
        p += 2;
        if (f2 & 0x20) == 0 {
            continue;
        }
        if (f1 & 0x01) != 0 {
            p += 2;
        }
        if (f2 & 0x80) != 0 {
            let nul = body[p..].iter().position(|&b| b == 0).unwrap_or(0);
            p += nul + 1;
        }
        if (f1 & 0x01) != 0 || (f2 & 0x80) != 0 {
            p += 2;
        }
        if (f1 & 0x04) != 0 {
            p += 4;
        }
        if (f1 & 0x02) != 0 {
            p += 2;
        }
        let align = p;
        let nul_var = body[p + 9..].iter().position(|&b| b == 0).unwrap_or(0);
        p = p + 9 + nul_var + 1;
        let text_len = if (f1 & 0x80) != 0 {
            body[p..].iter().position(|&b| b == 0).unwrap_or(0)
        } else {
            0
        };
        found.push(TextField {
            align,
            text: p,
            text_len,
            height,
            multiline: (f1 & 0x20) != 0,
        });
    }
    found
}

pub fn wanted_leading(f: &TextField, tooltips: bool) -> Option<i16> {
    if f.height >= BODY_MIN_HEIGHT || (tooltips && f.multiline && f.height >= TOOLTIP_MIN_HEIGHT) {
        Some(BODY_LEADING)
    } else {
        None
    }
}

pub fn row_padding_sites(body: &[u8]) -> Result<Vec<usize>, LayoutError> {
    let mut spans = Vec::new();
    tag_spans(body, rect_len(body, 0) + 4, body.len(), &mut spans);
    let mut sites = Vec::new();
    for (code, start, ln) in spans {
        if code == DO_ABC {
            sites.extend(constant_sets(body, start, start + ln, "itemPadding")?);
        }
    }
    Ok(sites)
}

fn space_rows(body: &mut [u8]) -> Result<usize, LayoutError> {
    let sites = row_padding_sites(body)?;
    for &site in &sites {
        let cur = i32::from(body[site] as i8);
        let next = (cur + ROW_GAP).min(127) as i8;
        body[site] = next as u8;
    }
    Ok(sites.len())
}

fn restyle(body: &mut [u8], tooltips: bool) -> Vec<TextField> {
    let mut changed = Vec::new();
    for f in text_fields(body) {
        let before = body[f.align..f.align + 9].to_vec();
        if body[f.align] == ALIGN_JUSTIFY {
            body[f.align] = ALIGN_LEFT;
        }
        if let Some(want) = wanted_leading(&f, tooltips) {
            let leading = i16::from_le_bytes([body[f.align + 7], body[f.align + 8]]);
            body[f.align + 7..f.align + 9].copy_from_slice(&leading.max(want).to_le_bytes());
        }
        if body[f.align..f.align + 9] != before[..] {
            changed.push(f);
        }
    }
    changed
}

/// Collect all `DefineEditText` character IDs reachable from a `SymbolClass` export name.
fn symbol_edit_text_ids(body: &[u8], symbol_name: &str) -> HashSet<u16> {
    let mut top_spans = Vec::new();
    let mut p = rect_len(body, 0) + 4;
    while p + 2 <= body.len() {
        let code_len = u16::from_le_bytes([body[p], body[p + 1]]);
        p += 2;
        let code = code_len >> 6;
        let mut ln = (code_len & 0x3F) as usize;
        if ln == 0x3F {
            if p + 4 > body.len() {
                break;
            }
            ln = u32::from_le_bytes([body[p], body[p + 1], body[p + 2], body[p + 3]]) as usize;
            p += 4;
        }
        if p + ln > body.len() {
            break;
        }
        top_spans.push((code, p, ln));
        p += ln;
        if code == 0 {
            break;
        }
    }

    let mut roots = Vec::new();
    let mut sprites: HashMap<u16, Vec<u16>> = HashMap::new();
    let mut all_edits = HashSet::new();

    for (code, start, ln) in top_spans {
        let end = start + ln;
        match code {
            SYMBOL_CLASS if ln >= 2 => {
                let count = u16::from_le_bytes([body[start], body[start + 1]]) as usize;
                let mut q = start + 2;
                for _ in 0..count {
                    if q + 2 > end {
                        break;
                    }
                    let cid = u16::from_le_bytes([body[q], body[q + 1]]);
                    q += 2;
                    let Some(nul) = body[q..end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    if &body[q..q + nul] == symbol_name.as_bytes() {
                        roots.push(cid);
                    }
                    q += nul + 1;
                }
            }
            DEFINE_SPRITE if ln >= 4 => {
                let sid = u16::from_le_bytes([body[start], body[start + 1]]);
                let mut sub_spans = Vec::new();
                tag_spans(body, start + 4, end, &mut sub_spans);
                let mut children = Vec::new();
                for (t2, s2, l2) in sub_spans {
                    if t2 == PLACE_OBJECT2 && l2 >= 5 && (body[s2] & 0x02) != 0 {
                        children.push(u16::from_le_bytes([body[s2 + 3], body[s2 + 4]]));
                    } else if t2 == PLACE_OBJECT3 && l2 >= 6 && (body[s2] & 0x02) != 0 {
                        children.push(u16::from_le_bytes([body[s2 + 4], body[s2 + 5]]));
                    }
                }
                sprites.insert(sid, children);
            }
            DEFINE_EDIT_TEXT if ln >= 2 => {
                all_edits.insert(u16::from_le_bytes([body[start], body[start + 1]]));
            }
            _ => {}
        }
    }

    let mut visited = HashSet::new();
    let mut result = HashSet::new();
    while let Some(cur) = roots.pop() {
        if !visited.insert(cur) {
            continue;
        }
        if all_edits.contains(&cur) {
            result.insert(cur);
        }
        if let Some(children) = sprites.get(&cur) {
            roots.extend(children.iter().copied());
        }
    }
    result
}

/// Replace `FontClass` `"$NormalFont"` in `DefineEditText` tags (including non-layout fields).
pub fn rewrite_font_class(
    body: &mut [u8],
    new_face: &str,
    only_ids: Option<&HashSet<u16>>,
) -> usize {
    if new_face.len() != NORMAL_FONT_CLASS.len() {
        return 0;
    }
    let mut spans = Vec::new();
    tag_spans(body, rect_len(body, 0) + 4, body.len(), &mut spans);
    let mut count = 0usize;

    for (code, start, ln) in spans {
        let end = start + ln;
        if code == DO_ABC && only_ids.is_none() {
            let mut pos = start;
            while pos + ABC_NORMAL_FONT.len() <= end {
                if let Some(rel) = body[pos..end]
                    .windows(ABC_NORMAL_FONT.len())
                    .position(|w| w == ABC_NORMAL_FONT)
                {
                    let idx = pos + rel;
                    body[idx + 1..idx + 1 + NORMAL_FONT_CLASS.len()]
                        .copy_from_slice(new_face.as_bytes());
                    count += 1;
                    pos = idx + ABC_NORMAL_FONT.len();
                } else {
                    break;
                }
            }
            continue;
        }
        if code != DEFINE_EDIT_TEXT {
            continue;
        }
        if start + 2 > end {
            continue;
        }
        let eid = u16::from_le_bytes([body[start], body[start + 1]]);
        if only_ids.is_some_and(|set| !set.contains(&eid)) {
            continue;
        }
        let rlen = rect_len(body, start + 2);
        let mut p = start + 2 + rlen;
        if p + 2 > end {
            continue;
        }
        let f1 = body[p];
        let f2 = body[p + 1];
        p += 2;
        if (f1 & 0x01) != 0 {
            p += 2;
        }
        if (f2 & 0x80) != 0 && p < end {
            if let Some(nul) = body[p..end].iter().position(|&b| b == 0) {
                if &body[p..p + nul] == NORMAL_FONT_CLASS {
                    body[p..p + NORMAL_FONT_CLASS.len()].copy_from_slice(new_face.as_bytes());
                    count += 1;
                }
            }
        }
    }
    count
}

fn decompress_zlib_with_consumed(src: &[u8]) -> Result<(Vec<u8>, usize), LayoutError> {
    let mut dec = Decompress::new(true);
    let mut out = Vec::with_capacity(src.len() * 3);
    let mut buf = [0u8; 32 * 1024];
    loop {
        let in_pos = dec.total_in() as usize;
        let before_out = dec.total_out();
        let status = dec
            .decompress(&src[in_pos..], &mut buf, FlushDecompress::None)
            .map_err(|e| LayoutError::Invalid(format!("zlib decompress error: {e}")))?;
        let produced = (dec.total_out() - before_out) as usize;
        out.extend_from_slice(&buf[..produced]);
        if matches!(status, Status::StreamEnd) {
            break;
        }
        if dec.total_in() as usize >= src.len() && produced == 0 {
            return Err(LayoutError::Invalid("truncated SWF zlib stream".into()));
        }
    }
    Ok((out, dec.total_in() as usize))
}

fn compress_fitting(body: &[u8], max_len: usize) -> Result<Vec<u8>, LayoutError> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    enc.write_all(body)?;
    let fast = enc.finish()?;
    if fast.len() <= max_len {
        return Ok(fast);
    }

    if let Some(iters) = std::num::NonZeroU64::new(5) {
        let opts = zopfli::Options {
            iteration_count: iters,
            ..Default::default()
        };
        let mut tight = Vec::new();
        zopfli::compress(opts, zopfli::Format::Zlib, body, &mut tight)?;
        if tight.len() <= max_len {
            return Ok(tight);
        }
    }

    let mut tight = Vec::new();
    zopfli::compress(zopfli::Options::default(), zopfli::Format::Zlib, body, &mut tight)?;
    Ok(tight)
}

pub fn restyle_panel(
    data: &[u8],
    rows: bool,
    tooltips: bool,
    texts: Option<&dyn Fn(&[u8]) -> Option<Vec<u8>>>,
    layout: bool,
) -> Result<Option<Vec<u8>>, LayoutError> {
    restyle_panel_with_font(data, rows, tooltips, texts, layout, None)
}

pub fn restyle_panel_with_font(
    data: &[u8],
    rows: bool,
    tooltips: bool,
    texts: Option<&dyn Fn(&[u8]) -> Option<Vec<u8>>>,
    layout: bool,
    font_face: Option<(&str, Option<&str>)>,
) -> Result<Option<Vec<u8>>, LayoutError> {
    let cr2w = read_cr2w(data)?;
    let resource = cr2w
        .exports
        .iter()
        .find(|e| e.cls == "CSwfResource")
        .ok_or_else(|| LayoutError::Invalid("no CSwfResource".into()))?;
    let search_end = resource.offset + resource.size;
    let rel = data[resource.props_end..search_end]
        .windows(3)
        .position(|w| w == b"CFX")
        .ok_or_else(|| LayoutError::Invalid("no compressed SWF".into()))?;
    let at = resource.props_end + rel;

    let (mut body, stream_len) = decompress_zlib_with_consumed(&data[at + 8..search_end])?;
    let mut rewritten = false;
    if let Some(rewrite_fn) = texts {
        if let Some(next_body) = rewrite_fn(&body) {
            body = next_body;
            rewritten = true;
        }
    }
    let fields = if layout { restyle(&mut body, tooltips) } else { Vec::new() };
    let spaced = if rows && layout { space_rows(&mut body)? } else { 0 };
    let font_rewritten = font_face
        .map(|(face, symbol_scope)| {
            if let Some(sym) = symbol_scope {
                let ids = symbol_edit_text_ids(&body, sym);
                rewrite_font_class(&mut body, face, Some(&ids))
            } else {
                rewrite_font_class(&mut body, face, None)
            }
        })
        .unwrap_or(0);
    if fields.is_empty() && spaced == 0 && !rewritten && font_rewritten == 0 {
        return Ok(None);
    }

    let mut stream = compress_fitting(&body, stream_len)?;
    if stream.len() > stream_len {
        let fallback_fields = if fields.is_empty() {
            text_fields(&body)
        } else {
            fields
        };
        for f in &fallback_fields {
            for b in &mut body[f.text..f.text + f.text_len] {
                *b = b' ';
            }
        }
        stream = compress_fitting(&body, stream_len)?;
    }
    if stream.len() > stream_len {
        return Err(LayoutError::Invalid(format!(
            "recompressed SWF is {} bytes larger",
            stream.len() - stream_len
        )));
    }

    let mut out = data.to_vec();
    out[at + 4..at + 8].copy_from_slice(&((body.len() + 8) as u32).to_le_bytes());
    out[at + 8..at + 8 + stream.len()].copy_from_slice(&stream);
    for b in &mut out[at + 8 + stream.len()..at + 8 + stream_len] {
        *b = 0;
    }
    let mut changed = HashSet::new();
    changed.insert(resource.index);
    fix_crcs(&mut out, &cr2w, &changed);
    Ok(Some(out))
}

pub fn mix_face_for_panel(path: &str, mix: &FontMix) -> Option<(&'static str, Option<&'static str>)> {
    if mix.dialog.is_some()
        && (DIALOG_STARTUP_PANELS.contains(&path) || DIALOG_GUI_PANELS.contains(&path))
    {
        return Some((FACE_DIALOG, None));
    }
    if mix.title.is_some()
        && (TITLE_STARTUP_PANELS.contains(&path) || TITLE_GUI_PANELS.contains(&path))
    {
        return Some((FACE_TITLE, None));
    }
    if mix.book.is_some() {
        if path == OVERLAY_PANEL {
            return Some((FACE_BOOK, Some(BOOK_POPUP_SYMBOL)));
        }
        if BOOK_STARTUP_PANELS.contains(&path) || BOOK_GUI_PANELS.contains(&path) {
            return Some((FACE_BOOK, None));
        }
    }
    None
}

pub fn panel_files(
    content0: &Path,
    progress: ProgressCallback<'_>,
) -> Result<Vec<BundleFile>, LayoutError> {
    panel_files_with_mix(content0, &FontMix::single(""), progress)
}

pub fn panel_files_with_mix(
    content0: &Path,
    mix: &FontMix,
    progress: ProgressCallback<'_>,
) -> Result<Vec<BundleFile>, LayoutError> {
    let mut found = iter_bundle(&content0.join("bundles").join(GUI_BUNDLE), |n, _| {
        n.ends_with(".redswf")
            && (PANELS.iter().any(|p| n.starts_with(p)) || mix_face_for_panel(n, mix).is_some())
    })?;
    found.extend(iter_bundle(
        &content0.join("bundles").join(STARTUP_BUNDLE),
        |n, _| STARTUP_PANELS.contains(&n) || mix_face_for_panel(n, mix).is_some(),
    )?);

    let mut files = Vec::new();
    for f in found {
        let name = f.path.rsplit('\\').next().unwrap_or(&f.path);
        progress(0.0, &format!("จัดรูปแบบข้อความ {name}..."));
        let do_layout =
            PANELS.iter().any(|p| f.path.starts_with(p)) || STARTUP_PANELS.contains(&f.path.as_str());
        let rows = ROW_PANELS.contains(&f.path.as_str());
        let tooltips = TOOLTIP_PANELS.contains(&f.path.as_str());
        let font_face = mix_face_for_panel(&f.path, mix);
        match restyle_panel_with_font(&f.data, rows, tooltips, None, do_layout, font_face) {
            Ok(Some(data)) => files.push(BundleFile { path: f.path, data }),
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(panel = name, %err, "panel left as is");
            }
        }
    }
    if files.is_empty() {
        return Err(LayoutError::Invalid(format!(
            "no text panels restyled in {GUI_BUNDLE}"
        )));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swf(data: &[u8]) -> Vec<u8> {
        let at = data.windows(3).position(|w| w == b"CFX").unwrap();
        decompress_zlib_with_consumed(&data[at + 8..]).unwrap().0
    }

    #[test]
    fn real_game_panel_files_restyle_all_expected_panels() {
        let content0 = Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\The Witcher 3\content\content0");
        if !content0.join("bundles").join(GUI_BUNDLE).is_file() {
            return;
        }

        let mut orig = iter_bundle(&content0.join("bundles").join(GUI_BUNDLE), |n, _| {
            PANELS.iter().any(|p| n.starts_with(p))
        })
        .unwrap();
        orig.extend(
            iter_bundle(&content0.join("bundles").join(STARTUP_BUNDLE), |n, _| {
                STARTUP_PANELS.contains(&n)
            })
            .unwrap(),
        );

        let files = panel_files(content0, &crate::progress::noop).unwrap();
        let names: Vec<&str> = files
            .iter()
            .map(|f| f.path.rsplit('\\').next().unwrap())
            .collect();

        for want in [
            "panel_glossary_bestiary.redswf",
            "panel_glossary_encyclopedia.redswf",
            "panel_glossary_main.redswf",
            "panel_glossary_storybook.redswf",
            "panel_glossary_books.redswf",
            "panel_journal_quests.redswf",
            "panel_overlay.redswf",
            "panel_noticeboard.redswf",
            "componentslib.redswf",
            "panel_common.redswf",
            "panel_inventory.redswf",
            "popup_tutorial.redswf",
            "loadingscreen.redswf",
            "panel_recapmovies.redswf",
            "panel_startupmovies.redswf",
            "hud_subtitles.redswf",
            "hud_dialog.redswf",
            "panel_character.redswf",
            "panel_loading_velen.redswf",
            "panel_loading_bob.redswf",
            "panel_loading_skellige.redswf",
        ] {
            assert!(names.contains(&want), "missing panel {want}");
        }

        let mut found_row_padding = false;
        for f in &files {
            let o = orig.iter().find(|x| x.path == f.path).unwrap();
            assert_eq!(f.data.len(), o.data.len());
            let before = swf(&o.data);
            let after = swf(&f.data);
            assert_eq!(before.len(), after.len());

            let before_fields = text_fields(&before);
            let after_fields = text_fields(&after);
            let mut allowed = HashSet::new();
            for (a, b) in before_fields.iter().zip(after_fields.iter()) {
                assert_ne!(after[b.align], ALIGN_JUSTIFY);
                let lead = i16::from_le_bytes([after[b.align + 7], after[b.align + 8]]);
                if let Some(want) = wanted_leading(a, TOOLTIP_PANELS.contains(&f.path.as_str())) {
                    assert!(lead >= want);
                } else {
                    let prev_lead = i16::from_le_bytes([before[a.align + 7], before[a.align + 8]]);
                    assert_eq!(lead, prev_lead);
                }
                if before[a.align..a.align + 9] != after[b.align..b.align + 9] {
                    allowed.extend(a.align..a.align + 9);
                    allowed.extend(a.text..a.text + a.text_len);
                }
            }
            if ROW_PANELS.contains(&f.path.as_str()) {
                let sites = row_padding_sites(&before).unwrap();
                if !sites.is_empty() {
                    found_row_padding = true;
                }
                for site in sites {
                    assert_eq!(
                        i32::from(after[site] as i8),
                        i32::from(before[site] as i8) + ROW_GAP
                    );
                    allowed.insert(site);
                }
            }
            for i in 0..before.len() {
                if before[i] != after[i] {
                    assert!(allowed.contains(&i), "unexpected byte change at {i} in {}", f.path);
                }
            }
        }
        assert!(found_row_padding);
    }

    #[test]
    fn real_game_panel_files_with_mix_rewrites_font_classes() {
        let content0 = Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\The Witcher 3\content\content0");
        if !content0.join("bundles").join(GUI_BUNDLE).is_file() {
            return;
        }

        let mix = FontMix {
            base: "CSPraKas".into(),
            dialog: Some("Prompt".into()),
            title: Some("Mahaniyom".into()),
            book: Some("Srisakdi".into()),
        };

        let files = panel_files_with_mix(content0, &mix, &crate::progress::noop).unwrap();
        let mut seen = HashSet::new();
        for f in &files {
            assert!(seen.insert(f.path.clone()), "duplicate panel {}", f.path);
            if let Some((expected_face, symbol_scope)) = mix_face_for_panel(&f.path, &mix) {
                let body = swf(&f.data);
                let mut spans = Vec::new();
                tag_spans(&body, rect_len(&body, 0) + 4, body.len(), &mut spans);
                let mut found_face = 0usize;
                let mut kept_normal = 0usize;
                for (code, start, ln) in spans {
                    if code != DEFINE_EDIT_TEXT {
                        continue;
                    }
                    let end = start + ln;
                    let mut p = start + 2 + rect_len(&body, start + 2);
                    let f1 = body[p];
                    let f2 = body[p + 1];
                    p += 2;
                    if (f1 & 0x01) != 0 {
                        p += 2;
                    }
                    if (f2 & 0x80) != 0 && p < end {
                        let nul = body[p..end].iter().position(|&b| b == 0).unwrap();
                        let fc = &body[p..p + nul];
                        if symbol_scope.is_none() {
                            assert_ne!(fc, NORMAL_FONT_CLASS, "unreplaced $NormalFont in {}", f.path);
                        } else if fc == NORMAL_FONT_CLASS {
                            kept_normal += 1;
                        }
                        if fc == expected_face.as_bytes() {
                            found_face += 1;
                        }
                    }
                }
                if symbol_scope.is_some() {
                    assert!(found_face >= 3, "expected >=3 {expected_face} fields in {}", f.path);
                    assert!(kept_normal > 0, "expected unrelated popups to keep $NormalFont in {}", f.path);
                } else {
                    assert!(found_face > 0, "expected {expected_face} in {}", f.path);
                    if f.path.ends_with("hud_areainfo.redswf") || f.path.ends_with("hud_timelapse.redswf") {
                        assert!(
                            !body.windows(ABC_NORMAL_FONT.len()).any(|w| w == ABC_NORMAL_FONT),
                            "expected DoABC $NormalFont replaced in {}",
                            f.path
                        );
                        assert!(
                            body.windows(12).any(|w| w == b"\x0bThai_BooksF"),
                            "expected DoABC Thai_BooksF in {}",
                            f.path
                        );
                    }
                }
            }
        }

        for required in [
            "gameplay\\gui_new\\swf\\hud\\hud_dialog.redswf",
            "gameplay\\gui_new\\swf\\hud\\hud_areainfo.redswf",
            "gameplay\\gui_new\\swf\\hud\\hud_timelapse.redswf",
            "gameplay\\gui_new\\swf\\hud\\hud_quests.redswf",
            "gameplay\\gui_new\\swf\\worldmap\\panel_worldmap.redswf",
            "gameplay\\gui_new\\swf\\glossary\\panel_glossary_books.redswf",
            "gameplay\\gui_new\\swf\\noticeboard\\panel_noticeboard.redswf",
            "gameplay\\gui_new\\swf\\infopopup\\panel_infopopup.redswf",
            OVERLAY_PANEL,
        ] {
            assert!(seen.contains(required), "missing mixed panel {required}");
        }
    }
}
