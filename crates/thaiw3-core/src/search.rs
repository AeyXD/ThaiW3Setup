//! Fast in-memory search index across game English strings, Thai translations, and overrides.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::custom::{merged_overrides_for_search, Overrides};
use crate::game_detect::identify;
use crate::inline_names::InlineNameReplacer;
use crate::options::InstallOptions;
use crate::progress::{noop, scaled, ProgressCallback};
use crate::sheet::{get_translations_for_search, pending_rework_origin, CellOrigin, SheetError, Translations};
use crate::text_builder::{is_unused_dev_id, load_merged, thai_for};

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("{0}")]
    Invalid(String),
    #[error("Translation download error: {0}")]
    Sheet(#[from] SheetError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchFilter {
    All,
    Translated,
    Untranslated,
    Overrides,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchRow {
    pub id: u32,
    pub id_hex: String,
    pub en: String,
    pub th: String,
    pub is_translated: bool,
    pub has_override: bool,
    pub keep_english: bool,
    #[serde(default)]
    pub sheet_url: Option<String>,
    #[serde(default)]
    pub sheet_label: Option<String>,
    #[serde(default)]
    pub cell_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchPage {
    pub total_rows: usize,
    pub translated_rows: usize,
    pub untranslated_rows: usize,
    pub override_rows: usize,
    pub matching_rows: usize,
    pub rows: Vec<SearchRow>,
}

#[derive(Debug, Clone)]
pub struct SearchIndex {
    pub game_path: String,
    pub source: String,
    rows: Vec<SearchRow>,
    translated_rows: usize,
    untranslated_rows: usize,
    override_rows: usize,
}

fn resolve_origin(
    sid: u32,
    en: &str,
    tr: Option<&Translations>,
    thai: &HashMap<u32, String>,
    by_text: Option<&HashMap<String, String>>,
    overrides: &Overrides,
) -> Option<CellOrigin> {
    if overrides.keep_english.contains(&sid)
        || overrides.strings.get(&sid).is_some_and(|s| !s.is_empty())
    {
        if let Some(orig) = overrides.origins.get(&sid) {
            return Some(orig.clone());
        }
    }
    if thai.get(&sid).is_some_and(|s| !s.is_empty()) {
        if let Some(orig) = tr.and_then(|t| t.origin_for_id(sid)) {
            return Some(orig);
        }
    }
    if let Some(bt) = by_text {
        if !en.trim().is_empty() {
            let norm = crate::sheet::normalize(en);
            if bt.get(&norm).is_some_and(|s| !s.is_empty()) {
                if let Some(orig) = tr.and_then(|t| t.origin_for_text(en)) {
                    return Some(orig);
                }
            }
        }
    }
    if let Some(orig) = overrides.origins.get(&sid) {
        return Some(orig.clone());
    }
    tr.and_then(|t| t.origin_for_id(sid))
        .or_else(|| pending_rework_origin(sid))
}

impl SearchIndex {
    pub fn from_maps(
        game_path: String,
        source: String,
        english: &HashMap<u32, String>,
        thai: &HashMap<u32, String>,
        by_text: Option<&HashMap<String, String>>,
        overrides: &Overrides,
    ) -> Self {
        Self::build_internal(game_path, source, english, thai, by_text, overrides, None, None)
    }

    pub fn from_sources(
        game_path: String,
        english: &HashMap<u32, String>,
        tr: &Translations,
        overrides: &Overrides,
    ) -> Self {
        Self::build_internal(
            game_path,
            tr.source.clone(),
            english,
            &tr.thai,
            Some(&tr.by_text),
            overrides,
            Some(tr),
            None,
        )
    }

    pub fn from_sources_with_inline(
        game_path: String,
        english: &HashMap<u32, String>,
        tr: &Translations,
        overrides: &Overrides,
        inline_names: bool,
    ) -> Self {
        let replacer = inline_names
            .then(|| InlineNameReplacer::from_tab_names(&overrides.inline_tab_names))
            .filter(|r| !r.is_empty());
        Self::build_internal(
            game_path,
            tr.source.clone(),
            english,
            &tr.thai,
            Some(&tr.by_text),
            overrides,
            Some(tr),
            replacer.as_ref(),
        )
    }

    fn build_internal(
        game_path: String,
        source: String,
        english: &HashMap<u32, String>,
        thai: &HashMap<u32, String>,
        by_text: Option<&HashMap<String, String>>,
        overrides: &Overrides,
        tr_meta: Option<&Translations>,
        replacer: Option<&InlineNameReplacer>,
    ) -> Self {
        let mut ids: Vec<u32> = english.keys().copied().collect();
        ids.sort_unstable();

        let mut rows = Vec::with_capacity(ids.len());
        let mut translated_rows = 0usize;
        let mut untranslated_rows = 0usize;
        let mut override_rows = 0usize;

        for sid in ids {
            if is_unused_dev_id(sid) {
                continue;
            }
            let en = english.get(&sid).cloned().unwrap_or_default();
            let keep_english = overrides.keep_english.contains(&sid);
            let has_override =
                overrides.strings.contains_key(&sid) || overrides.keep_english.contains(&sid);
            let th_raw = thai_for(sid, &en, thai, by_text, overrides).unwrap_or("");
            let th_str = match replacer {
                Some(r) if !keep_english && !overrides.plain.contains(&sid) && !th_raw.is_empty() => {
                    r.replace(th_raw).into_owned()
                }
                _ => th_raw.to_string(),
            };
            let is_translated = !en.trim().is_empty() && !th_str.is_empty();

            if is_translated {
                translated_rows += 1;
            } else if !en.trim().is_empty() {
                untranslated_rows += 1;
            }
            if has_override {
                override_rows += 1;
            }

            let origin = resolve_origin(sid, &en, tr_meta, thai, by_text, overrides);
            let (sheet_url, sheet_label, cell_ref) = match origin {
                Some(orig) => (Some(orig.url()), Some(orig.label.clone()), Some(orig.cell_ref())),
                None => (None, None, None),
            };

            rows.push(SearchRow {
                id: sid,
                id_hex: format!("0x{sid:08x}"),
                en,
                th: th_str,
                is_translated,
                has_override,
                keep_english,
                sheet_url,
                sheet_label,
                cell_ref,
            });
        }

        Self {
            game_path,
            source,
            rows,
            translated_rows,
            untranslated_rows,
            override_rows,
        }
    }

    pub fn query(
        &self,
        text: &str,
        filter: SearchFilter,
        offset: usize,
        limit: usize,
    ) -> SearchPage {
        let q = text.trim().to_lowercase();
        let id_query: Option<u32> = if let Some(hex) = q.strip_prefix("0x") {
            u32::from_str_radix(hex, 16).ok()
        } else {
            q.parse::<u32>().ok()
        };

        let mut matches: Vec<&SearchRow> = Vec::new();
        for row in &self.rows {
            let filter_ok = match filter {
                SearchFilter::All => true,
                SearchFilter::Translated => row.is_translated,
                SearchFilter::Untranslated => !row.is_translated && !row.en.trim().is_empty(),
                SearchFilter::Overrides => row.has_override,
            };
            if !filter_ok {
                continue;
            }
            if !q.is_empty() {
                let id_match = id_query == Some(row.id) || row.id_hex.contains(&q);
                let text_match = id_match
                    || row.en.to_lowercase().contains(&q)
                    || row.th.to_lowercase().contains(&q);
                if !text_match {
                    continue;
                }
            }
            matches.push(row);
        }

        let matching_rows = matches.len();
        let page_rows = matches
            .into_iter()
            .skip(offset)
            .take(limit.max(1))
            .cloned()
            .collect();

        SearchPage {
            total_rows: self.rows.len(),
            translated_rows: self.translated_rows,
            untranslated_rows: self.untranslated_rows,
            override_rows: self.override_rows,
            matching_rows,
            rows: page_rows,
        }
    }
}

/// Build an in-memory searchable index from the game's `en.w3strings` plus downloaded translations & custom sheets.
pub fn build_search_index(
    opts: &InstallOptions,
    force_download: bool,
    progress: ProgressCallback<'_>,
) -> Result<SearchIndex, SearchError> {
    if opts.game_path.is_empty() {
        return Err(SearchError::Invalid("กรุณาเลือกโฟลเดอร์เกมก่อนค้นหา".into()));
    }
    let game = identify(Path::new(&opts.game_path), "");
    if !game.supported() {
        return Err(SearchError::Invalid(format!(
            "ไม่รองรับเกมในโฟลเดอร์นี้: {}",
            game.label()
        )));
    }

    progress(0.05, "อ่านไฟล์ข้อความภาษาอังกฤษของเกม...");
    let mut skipped = Vec::new();
    let english = load_merged(&game, "en", &mut skipped)
        .ok_or_else(|| SearchError::Invalid("ไม่พบไฟล์ en.w3strings ในโฟลเดอร์เกม".into()))?;

    let p_tr = scaled(progress, 0.15, 0.75);
    let tr = get_translations_for_search(force_download, true, &p_tr)?;
    let p_ov = scaled(progress, 0.75, 0.95);
    let mut overrides = merged_overrides_for_search(&opts.custom_sheets, force_download, &p_ov);
    overrides.apply_rework_priority(&tr);

    progress(1.0, "พร้อมค้นหา");
    let _ = noop;
    Ok(SearchIndex::from_sources_with_inline(
        game.path.to_string_lossy().into_owned(),
        &english.strings,
        &tr,
        &overrides,
        opts.inline_names,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::SheetOriginMeta;

    #[test]
    fn search_filters_by_text_id_and_kind() {
        let mut en = HashMap::new();
        en.insert(100, "Silver Sword".to_string());
        en.insert(200, "Steel Sword".to_string());
        en.insert(300, "Untranslated Potion".to_string());

        let mut thai = HashMap::new();
        thai.insert(100, "ดาบเงิน".to_string());

        let mut overrides = Overrides::default();
        overrides.strings.insert(200, "ดาบเหล็กปรับแต่ง".to_string());

        let idx = SearchIndex::from_maps(
            "G:\\W3".into(),
            "test".into(),
            &en,
            &thai,
            None,
            &overrides,
        );

        let all = idx.query("", SearchFilter::All, 0, 10);
        assert_eq!(all.total_rows, 3);
        assert_eq!(all.translated_rows, 2);
        assert_eq!(all.untranslated_rows, 1);
        assert_eq!(all.override_rows, 1);
        assert_eq!(all.matching_rows, 3);

        let by_id = idx.query("200", SearchFilter::All, 0, 10);
        assert_eq!(by_id.rows.len(), 1);
        assert_eq!(by_id.rows[0].th, "ดาบเหล็กปรับแต่ง");

        let by_thai = idx.query("ดาบเงิน", SearchFilter::Translated, 0, 10);
        assert_eq!(by_thai.rows.len(), 1);
        assert_eq!(by_thai.rows[0].id, 100);

        let untran = idx.query("", SearchFilter::Untranslated, 0, 10);
        assert_eq!(untran.rows.len(), 1);
        assert_eq!(untran.rows[0].id, 300);

        let ov = idx.query("", SearchFilter::Overrides, 0, 10);
        assert_eq!(ov.rows.len(), 1);
        assert_eq!(ov.rows[0].id, 200);
    }

    #[test]
    fn search_reflects_inline_names_toggle() {
        let mut en = HashMap::new();
        en.insert(100, "Geralt is here.".to_string());
        en.insert(200, "Geralt".to_string());
        en.insert(300, "Geralt".to_string());

        let mut tr = Translations::default();
        tr.thai.insert(100, "Geralt อยู่ที่นี่".to_string());

        let mut overrides = Overrides::default();
        let mut chars = HashMap::new();
        chars.insert("Geralt".to_string(), "เกรอลท์".to_string());
        overrides
            .inline_tab_names
            .insert(crate::options::TAB_CHARACTERS.to_string(), chars);
        overrides.plain.insert(200);
        overrides.strings.insert(200, "Geralt (เกรอลท์)".to_string());
        overrides.keep_english.insert(300);

        let idx_on = SearchIndex::from_sources_with_inline(
            "G:\\W3".into(),
            &en,
            &tr,
            &overrides,
            true,
        );
        let q_on = idx_on.query("เกรอลท์", SearchFilter::All, 0, 10);
        assert_eq!(q_on.rows.len(), 2); // id 100 and 200
        assert_eq!(idx_on.query("100", SearchFilter::All, 0, 10).rows[0].th, "เกรอลท์ อยู่ที่นี่");
        assert_eq!(idx_on.query("200", SearchFilter::All, 0, 10).rows[0].th, "Geralt (เกรอลท์)");
        assert_eq!(idx_on.query("300", SearchFilter::All, 0, 10).rows[0].th, "Geralt");

        let idx_off = SearchIndex::from_sources_with_inline(
            "G:\\W3".into(),
            &en,
            &tr,
            &overrides,
            false,
        );
        assert_eq!(idx_off.query("100", SearchFilter::All, 0, 10).rows[0].th, "Geralt อยู่ที่นี่");
    }

    #[test]
    fn search_resolves_sheet_cell_links_across_sources_and_untranslated_rows() {
        let mut en = HashMap::new();
        en.insert(10, "Main translated".to_string());
        en.insert(20, "Overridden line".to_string());
        en.insert(30, "Text matched line".to_string());
        en.insert(40, "Untranslated line".to_string());

        let mut tr = Translations {
            source: "test".into(),
            ..Default::default()
        };
        tr.origin_sheets.push(SheetOriginMeta {
            sheet_id: "MAIN_SHEET".into(),
            tab: "v4".into(),
            gid: Some(1810691290),
            col: "E".into(),
            label: "v4".into(),
        });
        tr.origin_sheets.push(SheetOriginMeta {
            sheet_id: "TEXT_SHEET".into(),
            tab: "content0".into(),
            gid: Some(0),
            col: "C".into(),
            label: "content0".into(),
        });

        tr.thai.insert(10, "แปลหลัก".into());
        tr.id_origins.insert(10, (0, 55));
        tr.thai.insert(20, "แปลหลักที่จะถูกทับ".into());
        tr.id_origins.insert(20, (0, 80));
        tr.by_text.insert("Text matched line".into(), "แปลจากข้อความ".into());
        tr.text_origins.insert("Text matched line".into(), (1, 120));
        // Row 40 exists in main sheet with empty translation column
        tr.id_origins.insert(40, (0, 210));

        let mut overrides = Overrides::default();
        overrides.strings.insert(20, "คำแปลเสริม".into());
        overrides.origins.insert(
            20,
            CellOrigin {
                sheet_id: "CUSTOM_SHEET".into(),
                tab: "".into(),
                gid: Some(0),
                col: "C".into(),
                row: 12,
                label: "ปรับปรุงการแปล".into(),
            },
        );

        let idx = SearchIndex::from_sources("G:\\W3".into(), &en, &tr, &overrides);
        let page = idx.query("", SearchFilter::All, 0, 10);

        let r10 = page.rows.iter().find(|r| r.id == 10).unwrap();
        assert_eq!(r10.sheet_label.as_deref(), Some("v4"));
        assert_eq!(r10.cell_ref.as_deref(), Some("E55"));
        assert_eq!(
            r10.sheet_url.as_deref(),
            Some("https://docs.google.com/spreadsheets/d/MAIN_SHEET/edit#gid=1810691290&range=E55")
        );

        let r20 = page.rows.iter().find(|r| r.id == 20).unwrap();
        assert_eq!(r20.sheet_label.as_deref(), Some("ปรับปรุงการแปล"));
        assert_eq!(r20.cell_ref.as_deref(), Some("C12"));
        assert_eq!(
            r20.sheet_url.as_deref(),
            Some("https://docs.google.com/spreadsheets/d/CUSTOM_SHEET/edit#gid=0&range=C12")
        );

        let r30 = page.rows.iter().find(|r| r.id == 30).unwrap();
        assert_eq!(r30.sheet_label.as_deref(), Some("content0"));
        assert_eq!(r30.cell_ref.as_deref(), Some("C120"));

        let r40 = page.rows.iter().find(|r| r.id == 40).unwrap();
        assert!(!r40.is_translated);
        assert_eq!(r40.sheet_label.as_deref(), Some("v4"));
        assert_eq!(r40.cell_ref.as_deref(), Some("E210"));
    }

    #[test]
    fn search_hides_unused_dev_ids_and_links_pending_rework_ids() {
        let mut en = HashMap::new();
        en.insert(412_838, "EXT. Dialogue with Sjusta.".to_string());
        en.insert(1_451_430, "Add Character".to_string());
        en.insert(1_486_815, "GRAPHICS ENGINEER".to_string());

        let tr = Translations::default();
        let overrides = Overrides::default();
        let idx = SearchIndex::from_sources("G:\\W3".into(), &en, &tr, &overrides);

        let all = idx.query("", SearchFilter::All, 0, 10);
        assert_eq!(all.total_rows, 2);
        assert_eq!(all.untranslated_rows, 2);
        assert!(!all.rows.iter().any(|r| r.id == 412_838));

        let ui = all.rows.iter().find(|r| r.id == 1_451_430).unwrap();
        assert!(!ui.is_translated);
        assert_eq!(ui.sheet_label.as_deref(), Some("UIHUD"));
        assert_eq!(ui.cell_ref.as_deref(), Some("C3338"));
        assert!(ui
            .sheet_url
            .as_deref()
            .is_some_and(|u| u.contains("gid=446476058&range=C3338")));

        let cr = all.rows.iter().find(|r| r.id == 1_486_815).unwrap();
        assert!(!cr.is_translated);
        assert_eq!(cr.sheet_label.as_deref(), Some("เครดิต"));
        assert_eq!(cr.cell_ref.as_deref(), Some("C2037"));
    }
}
