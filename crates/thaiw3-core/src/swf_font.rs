//! Minimal DefineFont3 reader, patcher, and glyph-outline exporter for 60fps Canvas2D previews.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::Serialize;
use thiserror::Error;

pub const EM: i32 = 1024 * 20;

const EMPTY_SHAPE: &[u8] = &[0x10, 0x00];
const EMPTY_RECT: &[u8] = &[0x00];

pub const CR2W_FILE_SIZES: [usize; 2] = [24, 28];
pub const CR2W_EXPORT_SIZE: usize = 385;
pub const CR2W_SWF_SIZE: usize = 597;

pub const FACE_DIALOG: &str = "Thai_Dialog";
pub const FACE_TITLE: &str = "Thai_Titles";
pub const FACE_BOOK: &str = "Thai_BooksF";

#[derive(Debug, Error)]
pub enum SwfFontError {
    #[error("{0}")]
    Invalid(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub(crate) struct Bits<'a> {
    pub data: &'a [u8],
    pub pos: usize,
    pub bit: u8,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos, bit: 0 }
    }

    pub fn u(&mut self, n: u8) -> Result<u32, SwfFontError> {
        let mut v = 0u32;
        for _ in 0..n {
            let byte = *self.data.get(self.pos).ok_or_else(|| {
                SwfFontError::Invalid("unexpected end of SWF bitstream".into())
            })?;
            v = (v << 1) | u32::from((byte >> (7 - self.bit)) & 1);
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.pos += 1;
            }
        }
        Ok(v)
    }

    pub fn s(&mut self, n: u8) -> Result<i32, SwfFontError> {
        let v = self.u(n)?;
        if n > 0 && (v & (1u32 << (n - 1))) != 0 {
            Ok((v as i64 - (1i64 << n)) as i32)
        } else {
            Ok(v as i32)
        }
    }
}

pub fn parse_shape(data: &[u8], steps: usize) -> Result<Vec<Vec<[f32; 2]>>, SwfFontError> {
    let mut b = Bits::new(data, 0);
    let fill_bits = b.u(4)? as u8;
    let line_bits = b.u(4)? as u8;
    let mut contours: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut x = 0i32;
    let mut y = 0i32;
    let mut cur: Vec<[f32; 2]> = Vec::new();

    loop {
        if b.u(1)? == 0 {
            let flags = b.u(5)?;
            if flags == 0 {
                break;
            }
            if (flags & 1) != 0 {
                let n = b.u(5)? as u8;
                x = b.s(n)?;
                y = b.s(n)?;
                if cur.len() > 2 {
                    contours.push(cur);
                }
                cur = vec![[x as f32, y as f32]];
            }
            if (flags & 2) != 0 {
                let _ = b.u(fill_bits)?;
            }
            if (flags & 4) != 0 {
                let _ = b.u(fill_bits)?;
            }
            if (flags & 8) != 0 {
                let _ = b.u(line_bits)?;
            }
            if (flags & 16) != 0 {
                break;
            }
            continue;
        }
        if cur.is_empty() {
            cur.push([x as f32, y as f32]);
        }
        if b.u(1)? != 0 {
            let n = (b.u(4)? + 2) as u8;
            if b.u(1)? != 0 {
                x += b.s(n)?;
                y += b.s(n)?;
            } else if b.u(1)? != 0 {
                y += b.s(n)?;
            } else {
                x += b.s(n)?;
            }
            cur.push([x as f32, y as f32]);
        } else {
            let n = (b.u(4)? + 2) as u8;
            let cx = x + b.s(n)?;
            let cy = y + b.s(n)?;
            let ax = cx + b.s(n)?;
            let ay = cy + b.s(n)?;
            for i in 1..=steps {
                let t = (i as f32) / (steps as f32);
                let mt = 1.0 - t;
                let px = mt * mt * (x as f32) + 2.0 * mt * t * (cx as f32) + t * t * (ax as f32);
                let py = mt * mt * (y as f32) + 2.0 * mt * t * (cy as f32) + t * t * (ay as f32);
                cur.push([px, py]);
            }
            x = ax;
            y = ay;
        }
    }
    if cur.len() > 2 {
        contours.push(cur);
    }
    Ok(contours)
}

#[derive(Debug, Clone)]
pub struct Font {
    pub name: String,
    pub bold: bool,
    pub italic: bool,
    pub ascent: i16,
    pub descent: i16,
    pub glyphs: HashMap<u32, usize>,
    pub shapes: Vec<Vec<u8>>,
    pub advances: Vec<i16>,
}

impl Font {
    pub fn contours(&self, index: usize) -> Result<Vec<Vec<[f32; 2]>>, SwfFontError> {
        let shape = self
            .shapes
            .get(index)
            .ok_or_else(|| SwfFontError::Invalid("glyph index out of range".into()))?;
        parse_shape(shape, 6)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphOutline {
    pub advance: i16,
    pub contours: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontGlyphAtlas {
    pub name: String,
    pub em: i32,
    pub ascent: i16,
    pub descent: i16,
    pub glyphs: HashMap<u32, GlyphOutline>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFamilyAtlas {
    pub key: String,
    pub regular: FontGlyphAtlas,
    pub bold: Option<FontGlyphAtlas>,
    pub italic: Option<FontGlyphAtlas>,
}

/// Export glyph contours & advance widths as JSON-serializable outlines for 60fps Canvas2D rendering.
pub fn export_glyph_atlas(
    font: &Font,
    chars: Option<&str>,
) -> Result<FontGlyphAtlas, SwfFontError> {
    let mut glyphs = HashMap::new();
    let filter: Option<HashSet<u32>> =
        chars.map(|s| s.chars().map(|c| c as u32).collect());

    for (&code, &idx) in &font.glyphs {
        if let Some(ref set) = filter {
            if !set.contains(&code) {
                continue;
            }
        }
        let contours = font.contours(idx)?;
        let advance = font.advances.get(idx).copied().unwrap_or((EM / 2) as i16);
        glyphs.insert(code, GlyphOutline { advance, contours });
    }

    Ok(FontGlyphAtlas {
        name: font.name.clone(),
        em: EM,
        ascent: font.ascent,
        descent: font.descent,
        glyphs,
    })
}

pub(crate) fn swf_body(data: &[u8]) -> Result<Vec<u8>, SwfFontError> {
    for sig in [b"CFX", b"CWS", b"GFX", b"FWS"] {
        let mut search_from = 0usize;
        while let Some(rel) = data[search_from..].windows(3).position(|w| w == sig) {
            let i = search_from + rel;
            if let Some(&ver) = data.get(i + 3) {
                if (5..=40).contains(&ver) && i + 8 <= data.len() {
                    let body = &data[i + 8..];
                    if sig == b"CWS" || sig == b"CFX" {
                        let mut dec = ZlibDecoder::new(body);
                        let mut out = Vec::new();
                        if dec.read_to_end(&mut out).is_ok() {
                            return Ok(out);
                        }
                    } else {
                        return Ok(body.to_vec());
                    }
                }
            }
            search_from = i + 1;
        }
    }
    Err(SwfFontError::Invalid("no SWF data".into()))
}

pub(crate) fn tags(body: &[u8]) -> Vec<(u16, &[u8])> {
    if body.is_empty() {
        return Vec::new();
    }
    let nbits = (body[0] >> 3) as usize;
    let mut p = (5 + 4 * nbits).div_ceil(8) + 4;
    let mut out = Vec::new();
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
        out.push((code, &body[p..p + ln]));
        p += ln;
        if code == 0 {
            break;
        }
    }
    out
}

fn define_font3(d: &[u8]) -> Result<Font, SwfFontError> {
    if d.len() < 7 {
        return Err(SwfFontError::Invalid("truncated DefineFont3 tag".into()));
    }
    let flags = d[2];
    let nl = d[4] as usize;
    let name_end = d[5..5 + nl]
        .iter()
        .position(|&b| b == 0)
        .map(|i| 5 + i)
        .unwrap_or(5 + nl);
    let name: String = d[5..name_end].iter().map(|&b| b as char).collect();
    let mut p = 5 + nl;
    let n = u16::from_le_bytes([d[p], d[p + 1]]) as usize;
    p += 2;
    let table = p;
    let wide = (flags & 0x08) != 0;
    let size = if wide { 4 } else { 2 };
    let mut offsets = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let pos = table + i * size;
        let off = if wide {
            u32::from_le_bytes([d[pos], d[pos + 1], d[pos + 2], d[pos + 3]]) as usize
        } else {
            u16::from_le_bytes([d[pos], d[pos + 1]]) as usize
        };
        offsets.push(off);
    }
    let mut shapes = Vec::with_capacity(n);
    for i in 0..n {
        shapes.push(d[table + offsets[i]..table + offsets[i + 1]].to_vec());
    }
    p = table + offsets[n];
    let mut codes = Vec::with_capacity(n);
    if (flags & 0x04) != 0 {
        for _ in 0..n {
            codes.push(u16::from_le_bytes([d[p], d[p + 1]]) as u32);
            p += 2;
        }
    } else {
        for &b in &d[p..p + n] {
            codes.push(u32::from(b));
        }
        p += n;
    }
    let mut ascent = 0i16;
    let mut descent = 0i16;
    let mut advances = vec![(EM / 2) as i16; n];
    if (flags & 0x80) != 0 && p + 6 <= d.len() {
        ascent = i16::from_le_bytes([d[p], d[p + 1]]);
        descent = i16::from_le_bytes([d[p + 2], d[p + 3]]);
        p += 6;
        advances.clear();
        for _ in 0..n {
            advances.push(i16::from_le_bytes([d[p], d[p + 1]]));
            p += 2;
        }
    }
    let glyphs = codes.into_iter().enumerate().map(|(i, c)| (c, i)).collect();
    Ok(Font {
        name,
        bold: (flags & 0x01) != 0,
        italic: (flags & 0x02) != 0,
        ascent,
        descent,
        glyphs,
        shapes,
        advances,
    })
}

pub fn load_fonts(redswf: &[u8]) -> Result<Vec<Font>, SwfFontError> {
    let body = swf_body(redswf)?;
    let mut out = Vec::new();
    for (code, d) in tags(&body) {
        if code == 75 {
            out.push(define_font3(d)?);
        }
    }
    Ok(out)
}

pub fn best_font<'a>(fonts: &'a [Font], sample: &str) -> Option<&'a Font> {
    best_matching_font(fonts, sample, |_| true)
}

fn best_matching_font<'a, F>(fonts: &'a [Font], sample: &str, pred: F) -> Option<&'a Font>
where
    F: Fn(&Font) -> bool,
{
    fonts
        .iter()
        .filter(|f| pred(f))
        .max_by_key(|f| {
            let matched = sample
                .chars()
                .filter(|c| f.glyphs.contains_key(&(*c as u32)))
                .count();
            (matched, f.glyphs.len())
        })
}

/// Export Regular, Bold, and Italic glyph outlines for a bundled font family.
pub fn export_font_family_atlas(
    key: &str,
    fonts: &[Font],
    chars: Option<&str>,
) -> Result<FontFamilyAtlas, SwfFontError> {
    let sample = "เกรอลท์ ตัวอย่าง กขคง ABC";
    let reg_font = best_matching_font(fonts, sample, |f| !f.bold && !f.italic)
        .or_else(|| best_font(fonts, sample))
        .ok_or_else(|| SwfFontError::Invalid(format!("font {key} contains no DefineFont3 tag")))?;
    let bold_font = best_matching_font(fonts, sample, |f| f.bold && !f.italic);
    let italic_font = best_matching_font(fonts, sample, |f| !f.bold && f.italic);

    Ok(FontFamilyAtlas {
        key: key.to_string(),
        regular: export_glyph_atlas(reg_font, chars)?,
        bold: bold_font
            .map(|f| export_glyph_atlas(f, chars))
            .transpose()?,
        italic: italic_font
            .map(|f| export_glyph_atlas(f, chars))
            .transpose()?,
    })
}

pub fn text_width(font: &Font, text: &str, px: i32) -> f64 {
    let total: i32 = text
        .chars()
        .map(|c| {
            font.glyphs
                .get(&(c as u32))
                .and_then(|&idx| font.advances.get(idx))
                .map(|&a| i32::from(a))
                .unwrap_or(EM / 3)
        })
        .sum();
    f64::from(total) * f64::from(px) / f64::from(EM)
}

fn rect_len(data: &[u8], pos: usize) -> usize {
    (5 + 4 * (data[pos] >> 3) as usize).div_ceil(8)
}

struct Font3 {
    head: Vec<u8>,
    flags: u8,
    codes: Vec<u16>,
    shapes: Vec<Vec<u8>>,
    metrics: Vec<u8>,
    advances: Vec<i16>,
    bounds: Vec<Vec<u8>>,
    kerning: Vec<u8>,
}

impl Font3 {
    fn put(&mut self, code: u16, shape: Vec<u8>, advance: i16, bounds: Vec<u8>) {
        let at = if let Some(idx) = self.codes.iter().position(|&c| c == code) {
            idx
        } else {
            let idx = self
                .codes
                .iter()
                .position(|&c| c > code)
                .unwrap_or(self.codes.len());
            self.codes.insert(idx, code);
            self.shapes.insert(idx, Vec::new());
            self.advances.insert(idx, 0);
            self.bounds.insert(idx, Vec::new());
            idx
        };
        self.shapes[at] = shape;
        if (self.flags & 0x80) != 0 {
            self.advances[at] = advance;
            self.bounds[at] = bounds;
        }
    }

    fn glyph(&self, code: u16) -> Option<(&[u8], i16, &[u8])> {
        let idx = self.codes.iter().position(|&c| c == code)?;
        Some((&self.shapes[idx], self.advances[idx], &self.bounds[idx]))
    }
}

fn read_font3(d: &[u8]) -> Result<Font3, SwfFontError> {
    if d.len() < 7 {
        return Err(SwfFontError::Invalid("truncated DefineFont3".into()));
    }
    let flags = d[2];
    let nl = d[4] as usize;
    let p = 5 + nl;
    let n = u16::from_le_bytes([d[p], d[p + 1]]) as usize;
    let table = p + 2;
    let wide = (flags & 0x08) != 0;
    let size = if wide { 4 } else { 2 };
    let mut offsets = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let pos = table + i * size;
        let off = if wide {
            u32::from_le_bytes([d[pos], d[pos + 1], d[pos + 2], d[pos + 3]]) as usize
        } else {
            u16::from_le_bytes([d[pos], d[pos + 1]]) as usize
        };
        offsets.push(off);
    }
    let mut shapes = Vec::with_capacity(n);
    for i in 0..n {
        shapes.push(d[table + offsets[i]..table + offsets[i + 1]].to_vec());
    }
    let mut p = table + offsets[n];
    if (flags & 0x04) == 0 {
        return Err(SwfFontError::Invalid(
            "DefineFont3 without wide codes".into(),
        ));
    }
    let mut codes = Vec::with_capacity(n);
    for _ in 0..n {
        codes.push(u16::from_le_bytes([d[p], d[p + 1]]));
        p += 2;
    }
    let mut metrics = Vec::new();
    let mut advances = vec![0i16; n];
    let mut bounds = vec![Vec::new(); n];
    if (flags & 0x80) != 0 {
        metrics = d[p..p + 6].to_vec();
        p += 6;
        advances.clear();
        for _ in 0..n {
            advances.push(i16::from_le_bytes([d[p], d[p + 1]]));
            p += 2;
        }
        bounds.clear();
        for _ in 0..n {
            let ln = rect_len(d, p);
            bounds.push(d[p..p + ln].to_vec());
            p += ln;
        }
    }
    Ok(Font3 {
        head: d[..5 + nl].to_vec(),
        flags,
        codes,
        shapes,
        metrics,
        advances,
        bounds,
        kerning: d[p..].to_vec(),
    })
}

fn write_font3(f: &Font3) -> Vec<u8> {
    let n = f.codes.len();
    let mut flags = f.flags;
    let mut wide = (flags & 0x08) != 0;
    let shapes_sum: usize = f.shapes.iter().map(Vec::len).sum();
    if !wide && (n + 1) * 2 + shapes_sum > 0xFFFF {
        wide = true;
        flags |= 0x08;
    }
    let size = if wide { 4 } else { 2 };
    let mut pos = (n + 1) * size;
    let mut table = Vec::with_capacity((n + 1) * size);
    for s in &f.shapes {
        if wide {
            table.extend_from_slice(&(pos as u32).to_le_bytes());
        } else {
            table.extend_from_slice(&(pos as u16).to_le_bytes());
        }
        pos += s.len();
    }
    if wide {
        table.extend_from_slice(&(pos as u32).to_le_bytes());
    } else {
        table.extend_from_slice(&(pos as u16).to_le_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(&f.head[..2]);
    out.push(flags);
    out.extend_from_slice(&f.head[3..]);
    out.extend_from_slice(&(n as u16).to_le_bytes());
    out.extend_from_slice(&table);
    for s in &f.shapes {
        out.extend_from_slice(s);
    }
    for &c in &f.codes {
        out.extend_from_slice(&c.to_le_bytes());
    }
    if (flags & 0x80) != 0 {
        out.extend_from_slice(&f.metrics);
        for &a in &f.advances {
            out.extend_from_slice(&a.to_le_bytes());
        }
        for b in &f.bounds {
            out.extend_from_slice(b);
        }
        out.extend_from_slice(&f.kerning);
    }
    out
}

fn add_glyph_font3(d: &[u8], code: u16) -> Result<Option<Vec<u8>>, SwfFontError> {
    let mut f = read_font3(d)?;
    if f.codes.contains(&code) {
        return Ok(None);
    }
    f.put(code, EMPTY_SHAPE.to_vec(), 0, EMPTY_RECT.to_vec());
    Ok(Some(write_font3(&f)))
}

fn alias_glyphs_font3(
    d: &[u8],
    aliases: &HashMap<u16, u16>,
) -> Result<Option<Vec<u8>>, SwfFontError> {
    let mut f = read_font3(d)?;
    let mut changed = false;
    let mut pairs: Vec<(u16, u16)> = aliases.iter().map(|(&k, &v)| (k, v)).collect();
    pairs.sort_unstable();
    for (code, target) in pairs {
        let Some((t_shape, t_adv, t_bounds)) = f.glyph(target) else {
            continue;
        };
        let t_shape = t_shape.to_vec();
        let t_bounds = t_bounds.to_vec();
        let same = f
            .glyph(code)
            .is_some_and(|(s, a, b)| s == t_shape.as_slice() && a == t_adv && b == t_bounds.as_slice());
        if !same {
            f.put(code, t_shape, t_adv, t_bounds);
            changed = true;
        }
    }
    Ok(if changed { Some(write_font3(&f)) } else { None })
}

pub fn add_empty_glyph(redswf: &[u8], code: u16) -> Result<Vec<u8>, SwfFontError> {
    edit_fonts(redswf, &mut |d| add_glyph_font3(d, code))
}

pub fn alias_glyphs(redswf: &[u8], aliases: &HashMap<u16, u16>) -> Result<Vec<u8>, SwfFontError> {
    edit_fonts(redswf, &mut |d| alias_glyphs_font3(d, aliases))
}

fn blank_glyphs_font3(d: &[u8]) -> Result<Option<Vec<u8>>, SwfFontError> {
    let mut f = read_font3(d)?;
    let has_layout = (f.flags & 0x80) != 0;
    let mut changed = false;
    for i in 0..f.shapes.len() {
        if f.shapes[i] != EMPTY_SHAPE {
            f.shapes[i] = EMPTY_SHAPE.to_vec();
            changed = true;
        }
        if has_layout && f.bounds[i] != EMPTY_RECT {
            f.bounds[i] = EMPTY_RECT.to_vec();
            changed = true;
        }
    }
    Ok(if changed { Some(write_font3(&f)) } else { None })
}

/// Replace all glyph outlines with empty shapes while preserving advances for clean UI captures.
pub fn blank_glyphs(redswf: &[u8]) -> Result<Vec<u8>, SwfFontError> {
    edit_fonts(redswf, &mut blank_glyphs_font3)
}

pub fn merge_glyphs(target: &[u8], source: &[u8]) -> Result<Vec<u8>, SwfFontError> {
    let src_body = swf_body(source)?;
    let mut donors: HashMap<u8, Font3> = HashMap::new();
    for (code, d) in tags(&src_body) {
        if code == 75 {
            let f = read_font3(d)?;
            donors.entry(f.flags & 0x03).or_insert(f);
        }
    }
    if donors.is_empty() {
        return Err(SwfFontError::Invalid("source has no DefineFont3".into()));
    }

    edit_fonts(target, &mut |d| {
        let mut f = read_font3(d)?;
        let src = donors
            .get(&(f.flags & 0x03))
            .or_else(|| donors.get(&0))
            .or_else(|| donors.values().next())
            .unwrap();
        let have: HashSet<u16> = f.codes.iter().copied().collect();
        let missing: Vec<usize> = src
            .codes
            .iter()
            .enumerate()
            .filter_map(|(i, c)| if !have.contains(c) { Some(i) } else { None })
            .collect();
        if missing.is_empty() {
            return Ok(None);
        }
        for i in missing {
            let bounds = if src.bounds[i].is_empty() {
                EMPTY_RECT.to_vec()
            } else {
                src.bounds[i].clone()
            };
            f.put(src.codes[i], src.shapes[i].clone(), src.advances[i], bounds);
        }
        Ok(Some(write_font3(&f)))
    })
}

fn edit_fonts<F>(redswf: &[u8], edit: &mut F) -> Result<Vec<u8>, SwfFontError>
where
    F: FnMut(&[u8]) -> Result<Option<Vec<u8>>, SwfFontError>,
{
    let at = CR2W_SWF_SIZE + 4;
    if redswf.len() < at + 8 {
        return Err(SwfFontError::Invalid("not a fonts redswf".into()));
    }
    let sig = &redswf[at..at + 3];
    if sig != b"FWS" && sig != b"GFX" && sig != b"CWS" && sig != b"CFX" {
        return Err(SwfFontError::Invalid("not a fonts redswf".into()));
    }
    let stored = u32::from_le_bytes(redswf[CR2W_SWF_SIZE..at].try_into().unwrap()) as usize;
    let packed = sig == b"CWS" || sig == b"CFX";
    let raw = &redswf[at..at + stored];
    let swf = if packed {
        let mut out = raw[..8].to_vec();
        let mut dec = ZlibDecoder::new(&raw[8..]);
        dec.read_to_end(&mut out)?;
        out
    } else {
        raw.to_vec()
    };

    let nbits = (swf[8] >> 3) as usize;
    let mut p = 8 + (5 + 4 * nbits).div_ceil(8) + 4;
    let mut out_body = Vec::with_capacity(swf.len());
    out_body.extend_from_slice(&swf[8..p]);
    let mut changed = false;

    while p + 2 <= swf.len() {
        let code_len = u16::from_le_bytes([swf[p], swf[p + 1]]);
        let tag = code_len >> 6;
        let mut ln = (code_len & 0x3F) as usize;
        let mut hp = p + 2;
        if ln == 0x3F {
            ln = u32::from_le_bytes(swf[hp..hp + 4].try_into().unwrap()) as usize;
            hp += 4;
        }
        let body = &swf[hp..hp + ln];
        let new = if tag == 75 { edit(body)? } else { None };
        if let Some(new_body) = new {
            let hdr = ((tag << 6) | 0x3F).to_le_bytes();
            out_body.extend_from_slice(&hdr);
            out_body.extend_from_slice(&(new_body.len() as u32).to_le_bytes());
            out_body.extend_from_slice(&new_body);
            changed = true;
        } else {
            out_body.extend_from_slice(&swf[p..hp + ln]);
        }
        p = hp + ln;
        if tag == 0 {
            break;
        }
    }

    if !changed {
        return Ok(redswf.to_vec());
    }

    let mut new_swf = Vec::new();
    new_swf.extend_from_slice(&swf[..4]);
    new_swf.extend_from_slice(&((out_body.len() + 8) as u32).to_le_bytes());
    if packed {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&out_body)?;
        new_swf.extend_from_slice(&enc.finish()?);
    } else {
        new_swf.extend_from_slice(&out_body);
    }

    let delta = new_swf.len() as i64 - stored as i64;
    let mut head = redswf[..at].to_vec();
    for off in [
        CR2W_FILE_SIZES[0],
        CR2W_FILE_SIZES[1],
        CR2W_EXPORT_SIZE,
        CR2W_SWF_SIZE,
    ] {
        let cur = u32::from_le_bytes(head[off..off + 4].try_into().unwrap()) as i64;
        let updated = (cur + delta) as u32;
        head[off..off + 4].copy_from_slice(&updated.to_le_bytes());
    }

    let mut result = Vec::with_capacity(head.len() + new_swf.len() + (redswf.len() - at - stored));
    result.extend_from_slice(&head);
    result.extend_from_slice(&new_swf);
    result.extend_from_slice(&redswf[at + stored..]);
    Ok(result)
}

fn clone_define_font3(d: &[u8], new_id: u16, new_name: &str) -> Result<Vec<u8>, SwfFontError> {
    if d.len() < 5 {
        return Err(SwfFontError::Invalid("truncated DefineFont3 tag".into()));
    }
    let old_nl = d[4] as usize;
    if 5 + old_nl > d.len() {
        return Err(SwfFontError::Invalid("truncated DefineFont3 name".into()));
    }
    let trailing_nul = old_nl > 0 && d[5 + old_nl - 1] == 0;
    let mut name_bytes = new_name.as_bytes().to_vec();
    if trailing_nul {
        name_bytes.push(0);
    }
    if name_bytes.len() > 255 {
        return Err(SwfFontError::Invalid("font name too long".into()));
    }
    let mut out = Vec::with_capacity(5 + name_bytes.len() + (d.len() - (5 + old_nl)));
    out.extend_from_slice(&new_id.to_le_bytes());
    out.push(d[2]);
    out.push(d[3]);
    out.push(name_bytes.len() as u8);
    out.extend_from_slice(&name_bytes);
    out.extend_from_slice(&d[5 + old_nl..]);
    Ok(out)
}

/// Embed cloned `DefineFont3` tags from `(face_name, redswf)` pairs into `base_redswf`.
pub fn embed_font_faces(base_redswf: &[u8], extras: &[(&str, &[u8])]) -> Result<Vec<u8>, SwfFontError> {
    if extras.is_empty() {
        return Ok(base_redswf.to_vec());
    }

    let mut cloned_tags = Vec::new();
    let mut next_id: u16 = 100;
    for &(face_name, extra_redswf) in extras {
        let extra_body = swf_body(extra_redswf)?;
        let mut found_any = false;
        for (code, d) in tags(&extra_body) {
            if code == 75 {
                cloned_tags.push(clone_define_font3(d, next_id, face_name)?);
                next_id = next_id
                    .checked_add(1)
                    .ok_or_else(|| SwfFontError::Invalid("SWF character ID overflow".into()))?;
                found_any = true;
            }
        }
        if !found_any {
            return Err(SwfFontError::Invalid(format!(
                "extra font for {face_name} has no DefineFont3 tag"
            )));
        }
    }

    let at = CR2W_SWF_SIZE + 4;
    if base_redswf.len() < at + 8 {
        return Err(SwfFontError::Invalid("not a fonts redswf".into()));
    }
    let sig = &base_redswf[at..at + 3];
    if sig != b"FWS" && sig != b"GFX" && sig != b"CWS" && sig != b"CFX" {
        return Err(SwfFontError::Invalid("not a fonts redswf".into()));
    }
    let stored = u32::from_le_bytes(base_redswf[CR2W_SWF_SIZE..at].try_into().unwrap()) as usize;
    let packed = sig == b"CWS" || sig == b"CFX";
    let raw = &base_redswf[at..at + stored];
    let swf = if packed {
        let mut out = raw[..8].to_vec();
        let mut dec = ZlibDecoder::new(&raw[8..]);
        dec.read_to_end(&mut out)?;
        out
    } else {
        raw.to_vec()
    };

    let nbits = (swf[8] >> 3) as usize;
    let mut p = 8 + (5 + 4 * nbits).div_ceil(8) + 4;
    let mut out_body = Vec::with_capacity(swf.len() + cloned_tags.iter().map(|t| t.len() + 6).sum::<usize>());
    out_body.extend_from_slice(&swf[8..p]);
    let mut inserted = false;

    while p + 2 <= swf.len() {
        let code_len = u16::from_le_bytes([swf[p], swf[p + 1]]);
        let tag = code_len >> 6;
        let mut ln = (code_len & 0x3F) as usize;
        let mut hp = p + 2;
        if ln == 0x3F {
            ln = u32::from_le_bytes(swf[hp..hp + 4].try_into().unwrap()) as usize;
            hp += 4;
        }
        if !inserted && (tag == 1 || tag == 0) {
            for tag_body in &cloned_tags {
                let hdr = ((75u16 << 6) | 0x3F).to_le_bytes();
                out_body.extend_from_slice(&hdr);
                out_body.extend_from_slice(&(tag_body.len() as u32).to_le_bytes());
                out_body.extend_from_slice(tag_body);
            }
            inserted = true;
        }
        out_body.extend_from_slice(&swf[p..hp + ln]);
        p = hp + ln;
        if tag == 0 {
            break;
        }
    }
    if !inserted {
        for tag_body in &cloned_tags {
            let hdr = ((75u16 << 6) | 0x3F).to_le_bytes();
            out_body.extend_from_slice(&hdr);
            out_body.extend_from_slice(&(tag_body.len() as u32).to_le_bytes());
            out_body.extend_from_slice(tag_body);
        }
    }

    let mut new_swf = Vec::new();
    new_swf.extend_from_slice(&swf[..4]);
    new_swf.extend_from_slice(&((out_body.len() + 8) as u32).to_le_bytes());
    if packed {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&out_body)?;
        new_swf.extend_from_slice(&enc.finish()?);
    } else {
        new_swf.extend_from_slice(&out_body);
    }

    let delta = new_swf.len() as i64 - stored as i64;
    let mut head = base_redswf[..at].to_vec();
    for off in [
        CR2W_FILE_SIZES[0],
        CR2W_FILE_SIZES[1],
        CR2W_EXPORT_SIZE,
        CR2W_SWF_SIZE,
    ] {
        let cur = u32::from_le_bytes(head[off..off + 4].try_into().unwrap()) as i64;
        let updated = (cur + delta) as u32;
        head[off..off + 4].copy_from_slice(&updated.to_le_bytes());
    }

    let mut result = Vec::with_capacity(head.len() + new_swf.len() + (base_redswf.len() - at - stored));
    result.extend_from_slice(&head);
    result.extend_from_slice(&new_swf);
    result.extend_from_slice(&base_redswf[at + stored..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::font_files;
    use crate::options::FONTS;

    #[test]
    fn all_bundled_fonts_load_and_export_thai_glyph_atlas() {
        let sample = "เกรอลท์: ข้าไม่ได้มาเพื่อเล่น [Geralt: Not here to play]";
        for &(key, _) in FONTS {
            let files = font_files(key).unwrap();
            let fonts = load_fonts(&files[0].data).unwrap();
            assert!(!fonts.is_empty(), "{key} has no DefineFont3");
            let best = best_font(&fonts, sample).unwrap();
            assert!(
                best.glyphs.contains_key(&('ก' as u32)),
                "{key}: Thai glyph missing"
            );
            assert!(text_width(best, sample, 30) > 100.0);

            let atlas = export_glyph_atlas(best, Some(sample)).unwrap();
            let k_glyph = atlas.glyphs.get(&('ก' as u32)).unwrap();
            assert!(k_glyph.advance > 0);
            assert!(!k_glyph.contours.is_empty());
        }
    }

    #[test]
    fn all_bundled_fonts_export_regular_bold_italic_family() {
        let sample = "เกรอลท์ ตัวอย่าง ABC";
        for &(key, _) in FONTS {
            let files = font_files(key).unwrap();
            let fonts = load_fonts(&files[0].data).unwrap();
            let fam = export_font_family_atlas(key, &fonts, Some(sample)).unwrap();

            let reg_k = fam.regular.glyphs.get(&('ก' as u32)).expect("regular ก");
            assert!(!reg_k.contours.is_empty(), "{key}: regular ก empty");

            let bold = fam.bold.as_ref().expect("bold variant present");
            let bold_k = bold.glyphs.get(&('ก' as u32)).expect("bold ก");
            assert!(!bold_k.contours.is_empty(), "{key}: bold ก empty");

            let italic = fam.italic.as_ref().expect("italic variant present");
            let italic_k = italic.glyphs.get(&('ก' as u32)).expect("italic ก");
            assert!(!italic_k.contours.is_empty(), "{key}: italic ก empty");
        }
    }

    #[test]
    fn blank_glyphs_clears_shapes_and_preserves_advances() {
        let files = font_files("CSPraKas").unwrap();
        let orig_fonts = load_fonts(&files[0].data).unwrap();
        let blanked_data = blank_glyphs(&files[0].data).unwrap();
        let blanked_fonts = load_fonts(&blanked_data).unwrap();

        assert_eq!(orig_fonts.len(), blanked_fonts.len());
        for (orig, blank) in orig_fonts.iter().zip(blanked_fonts.iter()) {
            assert_eq!(orig.glyphs.len(), blank.glyphs.len());
            assert_eq!(orig.advances, blank.advances);
            for idx in 0..blank.shapes.len() {
                assert!(
                    blank.contours(idx).unwrap().is_empty(),
                    "expected empty contours at glyph {idx} of {}",
                    blank.name
                );
            }
        }
    }

    #[test]
    fn embed_font_faces_packs_all_variants_with_thai_glyphs() {
        let base = font_files("CSPraKas").unwrap();
        let dlg = font_files("Prompt").unwrap();
        let ttl = font_files("Mahaniyom").unwrap();
        let bk = font_files("Srisakdi").unwrap();

        let mixed = embed_font_faces(
            &base[0].data,
            &[
                (FACE_DIALOG, &dlg[0].data),
                (FACE_TITLE, &ttl[0].data),
                (FACE_BOOK, &bk[0].data),
            ],
        )
        .unwrap();

        let fonts = load_fonts(&mixed).unwrap();
        assert_eq!(fonts.len(), 12);
        for face in ["PF Din Text Cond Pro", FACE_DIALOG, FACE_TITLE, FACE_BOOK] {
            let group: Vec<&Font> = fonts.iter().filter(|f| f.name == face).collect();
            assert_eq!(group.len(), 3, "expected 3 variants for {face}");
            assert!(group.iter().any(|f| !f.bold && !f.italic));
            assert!(group.iter().any(|f| f.bold && !f.italic));
            assert!(group.iter().any(|f| !f.bold && f.italic));
            for f in group {
                assert!(
                    f.glyphs.contains_key(&('ก' as u32)),
                    "missing Thai glyph in {face}"
                );
            }
        }
    }
}
