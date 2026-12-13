//! Inline replacement of English proper names inside translated Thai sentences.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use aho_corasick::{AhoCorasick, Input, MatchKind};
use serde::Deserialize;

use crate::options::{TAB_CHARACTERS, TAB_MONSTERS, TAB_PLACES};

pub const INLINE_NAME_TABS: &[&str] = &[TAB_CHARACTERS, TAB_PLACES, TAB_MONSTERS];

const INLINE_CONFIG_JSON: &str = include_str!("../data/inline_names.json");

#[derive(Debug, Deserialize)]
struct CuratedInlineConfig {
    aliases: HashMap<String, HashMap<String, String>>,
    owner_overrides: HashMap<String, String>,
    blocklist: HashSet<String>,
    skip_first_words: HashSet<String>,
}

fn curated_config() -> &'static CuratedInlineConfig {
    static CONFIG: OnceLock<CuratedInlineConfig> = OnceLock::new();
    CONFIG.get_or_init(|| {
        serde_json::from_str(INLINE_CONFIG_JSON).expect("valid inline_names.json")
    })
}

fn is_thai_char(c: char) -> bool {
    ('\u{0e00}'..='\u{0e7f}').contains(&c)
}

fn is_valid_left(seg: &str, start: usize) -> bool {
    if start == 0 {
        return true;
    }
    let Some(prev) = seg[..start].chars().next_back() else {
        return true;
    };
    if prev.is_ascii_alphabetic() {
        return false;
    }
    if prev == '\'' {
        let before_apos = seg[..start - 1].chars().next_back();
        if before_apos.is_some_and(|c| c.is_ascii_alphabetic()) {
            return false;
        }
    }
    true
}

fn is_valid_right(seg: &str, end: usize) -> bool {
    if end == seg.len() {
        return true;
    }
    let Some(next) = seg[end..].chars().next() else {
        return true;
    };
    if next.is_ascii_alphabetic() {
        return false;
    }
    if next == '\'' {
        let after_apos = seg[end + 1..].chars().next();
        if after_apos.is_some_and(|c| c.is_ascii_alphabetic()) {
            return false;
        }
    }
    true
}

#[derive(Debug, Clone, Default)]
pub struct InlineNameReplacer {
    ac: Option<AhoCorasick>,
    replacements: Vec<String>,
}

impl InlineNameReplacer {
    /// Build an inline-name replacer from the currently enabled community tabs (`en -> th`).
    pub fn from_tab_names(enabled_tabs: &HashMap<String, HashMap<String, String>>) -> Self {
        let cfg = curated_config();
        let mut entries: HashMap<String, String> = HashMap::new();

        // 1. Direct entries from enabled community tabs (live/cached sheet values).
        for &tab in INLINE_NAME_TABS {
            let Some(map) = enabled_tabs.get(tab) else {
                continue;
            };
            for (en_raw, th_raw) in map {
                let en = en_raw.trim();
                let th = th_raw.trim();
                if en.is_empty() || th.is_empty() || cfg.blocklist.contains(en) {
                    continue;
                }
                if let Some(owner) = cfg.owner_overrides.get(en) {
                    if owner != tab {
                        continue;
                    }
                }
                entries
                    .entry(en.to_string())
                    .or_insert_with(|| th.to_string());
            }
        }

        // 2. Auto-derive safe single-word first names from multi-word character names.
        if let Some(char_map) = enabled_tabs.get(TAB_CHARACTERS) {
            let mut derived: HashMap<String, String> = HashMap::new();
            let mut conflicts: HashSet<String> = HashSet::new();

            for (en_raw, th_raw) in char_map {
                let en = en_raw.trim();
                let th = th_raw.trim();
                if en.is_empty() || th.is_empty() || cfg.blocklist.contains(en) {
                    continue;
                }
                if let Some(owner) = cfg.owner_overrides.get(en) {
                    if owner != TAB_CHARACTERS {
                        continue;
                    }
                }
                let ew: Vec<&str> = en.split_whitespace().collect();
                let tw: Vec<&str> = th.split_whitespace().collect();
                if ew.len() < 2 || ew.len() != tw.len() {
                    continue;
                }
                let first_en = ew[0];
                let first_th = tw[0];
                if first_en.len() < 3
                    || !first_en.as_bytes()[0].is_ascii_uppercase()
                    || !first_en
                        .chars()
                        .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'')
                    || cfg.skip_first_words.contains(first_en)
                    || cfg.blocklist.contains(first_en)
                    || entries.contains_key(first_en)
                {
                    continue;
                }
                if conflicts.contains(first_en) {
                    continue;
                }
                if let Some(prev) = derived.get(first_en) {
                    if prev != first_th {
                        conflicts.insert(first_en.to_string());
                        derived.remove(first_en);
                    }
                } else {
                    derived.insert(first_en.to_string(), first_th.to_string());
                }
            }

            for (en, th) in derived {
                entries.entry(en).or_insert(th);
            }
        }

        // 3. Curated aliases for enabled tabs (community sheet entries already inserted take precedence).
        for &tab in INLINE_NAME_TABS {
            if !enabled_tabs.contains_key(tab) {
                continue;
            }
            if let Some(aliases) = cfg.aliases.get(tab) {
                for (en, th) in aliases {
                    let en = en.trim();
                    let th = th.trim();
                    if en.is_empty() || th.is_empty() || cfg.blocklist.contains(en) {
                        continue;
                    }
                    entries
                        .entry(en.to_string())
                        .or_insert_with(|| th.to_string());
                }
            }
        }

        if entries.is_empty() {
            return Self::default();
        }

        let mut pairs: Vec<(String, String)> = entries.into_iter().collect();
        pairs.sort_by(|a, b| a.0.cmp(&b.0));

        let patterns: Vec<String> = pairs.iter().map(|(en, _)| en.clone()).collect();
        let replacements: Vec<String> = pairs.into_iter().map(|(_, th)| th).collect();

        let ac = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .build(&patterns)
            .expect("valid inline name patterns");

        Self {
            ac: Some(ac),
            replacements,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ac.is_none()
    }

    /// Thai replacement strings, used to teach `ThaiWrapper` not to split inside translated names.
    pub fn thai_words(&self) -> impl Iterator<Item = &str> {
        self.replacements.iter().map(String::as_str)
    }

    /// Replace English proper names inside a Thai sentence while leaving tags and non-Thai text intact.
    pub fn replace<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let Some(ac) = self.ac.as_ref() else {
            return Cow::Borrowed(text);
        };
        if !text.chars().any(is_thai_char) || !text.bytes().any(|b| b.is_ascii_uppercase()) {
            return Cow::Borrowed(text);
        }

        let mut out: Option<String> = None;
        let mut cursor = 0usize;

        while cursor < text.len() {
            let rest = &text[cursor..];
            match rest.find('<') {
                None => {
                    self.replace_segment(text, cursor, text.len(), ac, &mut out);
                    break;
                }
                Some(rel_lt) => {
                    if rel_lt > 0 {
                        self.replace_segment(text, cursor, cursor + rel_lt, ac, &mut out);
                    }
                    let tag_start = cursor + rel_lt;
                    let after_lt = &text[tag_start..];
                    if after_lt.starts_with("<<") {
                        if let Some(close) = after_lt[2..].find(">>") {
                            let tag_end = tag_start + 2 + close + 2;
                            if let Some(buf) = out.as_mut() {
                                buf.push_str(&text[tag_start..tag_end]);
                            }
                            cursor = tag_end;
                            continue;
                        }
                    } else if let Some(close) = after_lt[1..].find('>') {
                        let tag_end = tag_start + 1 + close + 1;
                        if let Some(buf) = out.as_mut() {
                            buf.push_str(&text[tag_start..tag_end]);
                        }
                        cursor = tag_end;
                        continue;
                    }

                    // Unclosed `<` — treat the remainder as plain text.
                    self.replace_segment(text, tag_start, text.len(), ac, &mut out);
                    break;
                }
            }
        }

        match out {
            Some(buf) => Cow::Owned(buf),
            None => Cow::Borrowed(text),
        }
    }

    fn replace_segment(
        &self,
        full: &str,
        seg_start: usize,
        seg_end: usize,
        ac: &AhoCorasick,
        out: &mut Option<String>,
    ) {
        let seg = &full[seg_start..seg_end];
        let mut pos = 0usize;
        let mut emit_from = 0usize;

        while pos < seg.len() {
            let Some(m) = ac.find(Input::new(seg).span(pos..seg.len())) else {
                break;
            };
            let m_start = m.start();
            let m_end = m.end();

            if is_valid_left(seg, m_start) && is_valid_right(seg, m_end) {
                let buf = out.get_or_insert_with(|| {
                    let mut s = String::with_capacity(full.len());
                    s.push_str(&full[..seg_start]);
                    s
                });
                buf.push_str(&seg[emit_from..m_start]);
                buf.push_str(&self.replacements[m.pattern().as_usize()]);
                emit_from = m_end;
                pos = m_end;
            } else {
                // Advance past the first char of the rejected match so overlapping/later matches are still found.
                let step = seg[m_start..].chars().next().map_or(1, char::len_utf8);
                pos = m_start + step;
            }
        }

        if let Some(buf) = out.as_mut() {
            buf.push_str(&seg[emit_from..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom::{bundled_path, load_custom};
    use crate::options::COMMUNITY_ID;

    fn sample_tabs() -> HashMap<String, HashMap<String, String>> {
        let mut chars = HashMap::new();
        chars.insert("Geralt".into(), "เกรอลท์".into());
        chars.insert("Yennefer".into(), "เยนเนเฟอร์".into());
        chars.insert("Anna".into(), "แอนนา".into());
        chars.insert("Anna Henrietta".into(), "แอนนา เฮนเรียตตา".into());
        chars.insert("Dettlaff van der Eretein".into(), "เดตต์ลัฟฟ์ ฟอน เดอร์ เอเรทีน".into());
        chars.insert("Olgierd von Everec".into(), "โอลเกียร์ด ฟอน เอเวอเร็ก".into());
        chars.insert("Zoltan Chivay".into(), "โซลตัน ชิวาย".into());
        chars.insert("Avallac'h".into(), "อาวัลลัคฮ์".into());
        chars.insert("The Bloody Baron".into(), "บลัดดี้ บารอน".into());
        chars.insert("Baron".into(), "บารอน".into());
        chars.insert("Duke".into(), "ดยุก".into());
        chars.insert("Ghost".into(), "วิญญาณ".into());
        chars.insert("Troll".into(), "โทรลล์ตัวละคร".into());

        let mut places = HashMap::new();
        places.insert("Novigrad".into(), "โนวิกราด".into());
        places.insert("Velen".into(), "เวเลน".into());

        let mut monsters = HashMap::new();
        monsters.insert("Drowner".into(), "ดราวเนอร์".into());
        monsters.insert("Anna".into(), "แอนนา (มอนสเตอร์)".into());

        HashMap::from([
            (TAB_CHARACTERS.into(), chars),
            (TAB_PLACES.into(), places),
            (TAB_MONSTERS.into(), monsters),
        ])
    }

    #[test]
    fn longest_match_boundaries_and_adjacent_thai() {
        let r = InlineNameReplacer::from_tab_names(&sample_tabs());

        // Longest match: Anna Henrietta before Anna, Bloody Baron before Baron
        assert_eq!(
            r.replace("วางดอกไม้บนหลุมศพของ Anna Henrietta และ Anna"),
            "วางดอกไม้บนหลุมศพของ แอนนา เฮนเรียตตา และ แอนนา"
        );
        assert_eq!(
            r.replace("ข้ากำลังตามหาลูกสาวของ Bloody Baron"),
            "ข้ากำลังตามหาลูกสาวของ บลัดดี้ บารอน"
        );

        // Word boundary & apostrophes: Yen must not match inside Yennefer; Syanna/Orianna stay untouched
        assert_eq!(
            r.replace("Yennefer และ Yen คุยกับ Syanna และ Orianna"),
            "เยนเนเฟอร์ และ เยน คุยกับ Syanna และ Orianna"
        );
        // Adjacent Thai without spaces
        assert_eq!(r.replace("ดาบของGeraltหายไป"), "ดาบของเกรอลท์หายไป");
        // Apostrophe inside name
        assert_eq!(r.replace("ต้องไปหา Avallac'h และ Gaunter O'Dimm"), "ต้องไปหา อาวัลลัคฮ์ และ กอนเตอร์ โอดิม");
    }

    #[test]
    fn tag_safety_and_non_thai_skip() {
        let r = InlineNameReplacer::from_tab_names(&sample_tabs());

        // Pure English is untouched
        assert_eq!(r.replace("Geralt went to Novigrad."), "Geralt went to Novigrad.");

        // HTML tags and W3 <<...>> tags are preserved
        assert_eq!(
            r.replace("<font color=\"#Geralt\">Geralt</font> กด <<IK_Geralt>> เพื่อไป Novigrad<br>หา Drowner"),
            "<font color=\"#Geralt\">เกรอลท์</font> กด <<IK_Geralt>> เพื่อไป โนวิกราด<br>หา ดราวเนอร์"
        );
    }

    #[test]
    fn auto_derive_aliases_blocklist_and_ownership() {
        let tabs = sample_tabs();
        let r = InlineNameReplacer::from_tab_names(&tabs);

        // Auto-derived first names (from 4-word / 3-word / 2-word names with matching word count)
        assert_eq!(
            r.replace("Dettlaff กับ Olgierd และ Zoltan ไป Kaer Morhen ใน Nilfgaard"),
            "เดตต์ลัฟฟ์ กับ โอลเกียร์ด และ โซลตัน ไป แคร์ มอร์เฮน ใน นิลฟ์การ์ด"
        );

        // Blocklisted generic words are not replaced standalone
        assert_eq!(
            r.replace("ท่าน Baron และ Duke เห็น Ghost ที่นั่น"),
            "ท่าน Baron และ Duke เห็น Ghost ที่นั่น"
        );

        // Ownership: Troll belongs to monsters, not characters
        let only_chars = HashMap::from([(TAB_CHARACTERS.into(), tabs[TAB_CHARACTERS].clone())]);
        let r_chars = InlineNameReplacer::from_tab_names(&only_chars);
        assert_eq!(r_chars.replace("พวก Troll มาแล้ว"), "พวก Troll มาแล้ว");

        let only_monsters = HashMap::from([(TAB_MONSTERS.into(), tabs[TAB_MONSTERS].clone())]);
        let r_monsters = InlineNameReplacer::from_tab_names(&only_monsters);
        assert_eq!(r_monsters.replace("พวก Troll และ Wild Hunt มาแล้ว"), "พวก โทรลล์ และ ไวลด์ฮันต์ มาแล้ว");
        // Anna belongs to characters, so monsters-only must not replace Anna
        assert_eq!(r_monsters.replace("สวัสดี Anna"), "สวัสดี Anna");
    }

    #[test]
    fn community_sheet_takes_precedence_over_curated_alias() {
        let mut tabs = sample_tabs();
        tabs.get_mut(TAB_PLACES)
            .unwrap()
            .insert("Nilfgaard".into(), "นิลฟ์การ์ดจากชีต".into());
        let r = InlineNameReplacer::from_tab_names(&tabs);
        assert_eq!(r.replace("ทหารจาก Nilfgaard"), "ทหารจาก นิลฟ์การ์ดจากชีต");
    }

    #[test]
    fn bundled_community_tabs_smoke_test() {
        let mut tabs = HashMap::new();
        for &tab in INLINE_NAME_TABS {
            let p = bundled_path(COMMUNITY_ID, tab);
            if p.is_file() {
                let (data, _, _) = load_custom(&p).expect("load bundled custom tab");
                let mut map = HashMap::new();
                for (&sid, th_raw) in &data.thai {
                    let th = th_raw.trim();
                    if th.is_empty() {
                        continue;
                    }
                    if let Some(dbl) = data.strings.get(&sid) {
                        if let Some(en) = dbl.trim().strip_suffix(&format!(" ({th})")) {
                            let en = en.trim();
                            if !en.is_empty() {
                                map.insert(en.to_string(), th.to_string());
                            }
                        }
                    }
                }
                tabs.insert(tab.to_string(), map);
            }
        }
        assert_eq!(tabs.len(), 3);
        let r = InlineNameReplacer::from_tab_names(&tabs);
        assert_eq!(
            r.replace("Geralt และ Yen เดินทางจาก Velen ไป Novigrad เพื่อพบ Dettlaff และสู้กับ Drowner"),
            "เกรอลท์ และ เยน เดินทางจาก เวเลน ไป โนวิกราด เพื่อพบ เดตต์ลัฟฟ์ และสู้กับ ดราวเนอร์"
        );
    }
}
