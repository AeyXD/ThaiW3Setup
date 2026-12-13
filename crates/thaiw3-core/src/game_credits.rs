//! Inject ThaiW3Setup contributor credits into the game's `credits*.csv` files.

use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

use crate::bundle::{iter_bundle, BundleError, BundleFile};
use crate::panel_layout::STARTUP_BUNDLE;

pub const CREDIT_CSVS: &[&str] = &[
    "gameplay\\globals\\credits.csv",
    "gameplay\\globals\\credits_ep1.csv",
    "gameplay\\globals\\credits_ep2.csv",
    "gameplay\\globals\\credits_ng.csv",
    "gameplay\\globals\\credits_tw3re.csv",
];

const MARKER: &str = "THAI LOCALIZATION (COMMUNITY)";
const GROUP_LINE: &str = "THAIW3SETUP & THE WITCHER THAILAND";
const CREDITS_JSON: &str = include_str!("../data/credits.json");

#[derive(Debug, Deserialize)]
struct CreditMember {
    name: String,
    #[allow(dead_code)]
    role: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreditSection {
    subtitle: String,
    members: Vec<CreditMember>,
}

#[derive(Debug, Deserialize)]
struct FontCredit {
    name: String,
    credit: String,
}

#[derive(Debug, Deserialize)]
struct CreditsData {
    sections: Vec<CreditSection>,
    #[serde(default)]
    fonts: Vec<FontCredit>,
}

#[derive(Debug, Error)]
pub enum CreditsError {
    #[error("Bundle error: {0}")]
    Bundle(#[from] BundleError),
    #[error("Invalid credits.json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CsvEncoding {
    Utf16LeBom,
    Utf8Bom,
    Utf8,
}

fn sanitize_cell(s: &str) -> String {
    s.replace('\r', "")
        .replace([';', '\n'], " ")
        .trim()
        .to_uppercase()
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn thai_block(section_id: &str, data: &CreditsData) -> Vec<String> {
    let blank = format!("{section_id};;;;;;");
    let mut rows = vec![
        format!("{section_id};;{MARKER};;;;"),
        blank.clone(),
        blank.clone(),
        format!("{section_id};{GROUP_LINE};;;;;"),
        blank.clone(),
        blank.clone(),
    ];

    for sec in &data.sections {
        if sec.members.is_empty() {
            continue;
        }
        rows.push(format!(
            "{section_id};;{};;;;",
            sanitize_cell(&sec.subtitle)
        ));
        for member in &sec.members {
            rows.push(format!("{section_id};{};;;;;", sanitize_cell(&member.name)));
        }
        rows.push(blank.clone());
    }

    if !data.fonts.is_empty() {
        rows.push(format!("{section_id};;TYPOGRAPHY;;;;"));
        for font in &data.fonts {
            rows.push(format!(
                "{section_id};{};;;;;",
                sanitize_cell(&format!("{} - {}", font.name, font.credit))
            ));
        }
        rows.push(blank.clone());
    }

    rows.push(blank.clone());
    rows.push(blank);
    rows
}

fn decode_csv(bytes: &[u8]) -> Result<(String, CsvEncoding), CreditsError> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        if rest.len() % 2 != 0 {
            return Err(CreditsError::Invalid(
                "UTF-16LE credits CSV has odd byte length".into(),
            ));
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16(&units)
            .map_err(|e| CreditsError::Invalid(format!("invalid UTF-16LE credits CSV: {e}")))?;
        Ok((text, CsvEncoding::Utf16LeBom))
    } else if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text = std::str::from_utf8(rest)
            .map_err(|e| CreditsError::Invalid(format!("invalid UTF-8 credits CSV: {e}")))?;
        Ok((text.to_string(), CsvEncoding::Utf8Bom))
    } else {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| CreditsError::Invalid(format!("invalid UTF-8 credits CSV: {e}")))?;
        Ok((text.to_string(), CsvEncoding::Utf8))
    }
}

fn encode_csv(text: &str, enc: CsvEncoding) -> Vec<u8> {
    match enc {
        CsvEncoding::Utf16LeBom => {
            let mut out = Vec::with_capacity(2 + text.len() * 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        CsvEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + text.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        CsvEncoding::Utf8 => text.as_bytes().to_vec(),
    }
}

fn is_section_blank(line: &str, section_id: &str) -> bool {
    let cols: Vec<&str> = line.split(';').collect();
    !cols.is_empty()
        && cols[0].trim() == section_id
        && cols[1..].iter().all(|c| c.trim().is_empty())
}

fn inject_csv(text: &str, data: &CreditsData) -> Option<String> {
    if text.contains(MARKER) {
        return None;
    }

    let trailing_nl = text.ends_with('\n');
    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    if trailing_nl && lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }

    let mut found = None;
    for (idx, line) in lines.iter().enumerate() {
        let cols: Vec<&str> = line.split(';').collect();
        if cols.len() >= 3
            && cols[0].trim().parse::<i32>().is_ok_and(|id| id > 0)
            && cols[2].trim() == "SCROLLING"
        {
            found = Some((idx, cols[0].trim().to_string()));
            break;
        }
    }
    let (scroll_idx, section_id) = found?;

    let mut insert_at = scroll_idx + 1;
    if let Some(next_line) = lines.get(insert_at) {
        let cols: Vec<&str> = next_line.split(';').collect();
        if cols.len() >= 3
            && cols[0].trim() == section_id
            && cols[2].trim() == "credits_SAPKOWSKI"
        {
            insert_at += 1;
            while insert_at < lines.len() && is_section_blank(&lines[insert_at], &section_id) {
                insert_at += 1;
            }
        }
    }

    lines.splice(insert_at..insert_at, thai_block(&section_id, data));

    let mut out = lines.join(line_ending);
    if trailing_nl {
        out.push_str(line_ending);
    }
    Some(out)
}

/// Read the player's `credits*.csv` files from `startup.bundle` and inject the
/// Thai localization credits block at the start of the scrolling section.
pub fn credits_files(content0: &Path) -> Result<Vec<BundleFile>, CreditsError> {
    let data: CreditsData = serde_json::from_str(CREDITS_JSON)?;
    let bundle_path = content0.join("bundles").join(STARTUP_BUNDLE);
    let found = iter_bundle(&bundle_path, |name, _| CREDIT_CSVS.contains(&name))?;

    let mut out = Vec::new();
    for file in found {
        match decode_csv(&file.data) {
            Ok((text, enc)) => match inject_csv(&text, &data) {
                Some(updated) => out.push(BundleFile {
                    path: file.path,
                    data: encode_csv(&updated, enc),
                }),
                None => {
                    tracing::warn!(path = file.path, "credits CSV skipped (no SCROLLING or already injected)");
                }
            },
            Err(err) => {
                tracing::warn!(path = file.path, %err, "credits CSV decode failed");
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_credits_data() -> CreditsData {
        serde_json::from_str(CREDITS_JSON).unwrap()
    }

    #[test]
    fn injects_after_sapkowski_in_scrolling_only_csv() {
        let orig = concat!(
            "sectionID;Name;Title;x;y;time;delay\n",
            "11;;SCROLLING;;;;\n",
            "11;;credits_SAPKOWSKI;;;;\n",
            "11;;;;;;\n",
            "11;;;;;;\n",
            "11;;;;;;\n",
            "11;;;;;;\n",
            "11;;credits_DIRECTORS;;;;\n",
            "11;ADAM BADOWSKI;;;;;\n",
        );
        let raw = encode_csv(orig, CsvEncoding::Utf16LeBom);
        let (decoded, enc) = decode_csv(&raw).unwrap();
        assert_eq!(enc, CsvEncoding::Utf16LeBom);

        let data = test_credits_data();
        let injected = inject_csv(&decoded, &data).unwrap();
        let out_bytes = encode_csv(&injected, enc);
        assert!(out_bytes.starts_with(&[0xFF, 0xFE]));

        let (back, _) = decode_csv(&out_bytes).unwrap();
        assert!(!back.contains("\r\n"));
        assert!(back.ends_with('\n'));

        let lines: Vec<&str> = back.lines().collect();
        let sapk_idx = lines
            .iter()
            .position(|l| l.contains("credits_SAPKOWSKI"))
            .unwrap();
        let marker_idx = lines.iter().position(|l| l.contains(MARKER)).unwrap();
        let dir_idx = lines
            .iter()
            .position(|l| l.contains("credits_DIRECTORS"))
            .unwrap();

        assert_eq!(marker_idx, sapk_idx + 5);
        assert!(dir_idx > marker_idx);
        assert!(lines[dir_idx - 1] == "11;;;;;;");
        assert!(lines[dir_idx - 2] == "11;;;;;;");
        assert!(lines[dir_idx - 3] == "11;;;;;;");

        // Idempotent on second run
        assert!(inject_csv(&back, &data).is_none());
    }

    #[test]
    fn injects_right_after_scrolling_when_sapkowski_is_in_intro_cards() {
        let orig = concat!(
            "sectionID;Name;Title;x;y;time;delay\n",
            "1;;credits_SAPKOWSKI;94;590;8;2\n",
            ";;;;;;\n",
            "10;JAKUB KUTRZUBA;credits_ENGINE_QA_LEAD;202;360;5;1\n",
            ";;;;;;\n",
            "11;;SCROLLING;;;;\n",
            "11;;CD PROJEKT RED;;;;\n",
        );
        let data = test_credits_data();
        let updated = inject_csv(orig, &data).unwrap();
        let lines: Vec<&str> = updated.lines().collect();

        assert_eq!(lines[1], "1;;credits_SAPKOWSKI;94;590;8;2");
        assert_eq!(lines[3], "10;JAKUB KUTRZUBA;credits_ENGINE_QA_LEAD;202;360;5;1");
        assert_eq!(lines[5], "11;;SCROLLING;;;;");
        assert_eq!(lines[6], format!("11;;{MARKER};;;;"));
        let cdpr_idx = lines
            .iter()
            .position(|l| l == &"11;;CD PROJEKT RED;;;;")
            .unwrap();
        assert!(cdpr_idx > 6);
    }

    #[test]
    fn sanitizes_semicolons_html_and_uppercases_latin_preserving_thai() {
        assert_eq!(
            sanitize_cell("  F0rD; <AeyXD>\nภาคภูมิ ใจเสนอ "),
            "F0RD  &lt;AEYXD&gt; ภาคภูมิ ใจเสนอ"
        );
    }

    #[test]
    fn returns_none_when_no_scrolling_section() {
        let orig = "sectionID;Name;Title;x;y;time;delay\n1;;credits_SAPKOWSKI;94;590;8;2\n";
        assert!(inject_csv(orig, &test_credits_data()).is_none());
    }

    #[test]
    fn real_game_credits_files_inject_all() {
        let content0 = Path::new(
            r"C:\Program Files (x86)\Steam\steamapps\common\The Witcher 3\content\content0",
        );
        if !content0.join("bundles").join(STARTUP_BUNDLE).is_file() {
            return;
        }

        let orig = iter_bundle(&content0.join("bundles").join(STARTUP_BUNDLE), |n, _| {
            CREDIT_CSVS.contains(&n)
        })
        .unwrap();
        assert_eq!(orig.len(), CREDIT_CSVS.len());

        let data = test_credits_data();
        let expected_block_len = thai_block("11", &data).len();
        let files = credits_files(content0).unwrap();
        assert_eq!(files.len(), CREDIT_CSVS.len());

        for orig_file in &orig {
            let out_file = files
                .iter()
                .find(|f| f.path == orig_file.path)
                .unwrap_or_else(|| panic!("missing {}", orig_file.path));
            let (orig_text, _) = decode_csv(&orig_file.data).unwrap();
            let (out_text, out_enc) = decode_csv(&out_file.data).unwrap();
            assert_eq!(out_enc, CsvEncoding::Utf16LeBom);

            let orig_lines: Vec<&str> = orig_text.lines().collect();
            let out_lines: Vec<&str> = out_text.lines().collect();
            assert_eq!(out_lines.len(), orig_lines.len() + expected_block_len);

            assert!(out_text.contains(MARKER));
            assert!(out_text.contains("AEYXD"));
            assert!(out_text.contains("ภาคภูมิ ใจเสนอ"));
            assert!(out_text.contains("F0RD (PEERASAK SAETAN)"));
            assert!(!out_text.contains("พีรศักดิ์"));
            assert!(out_text.contains("11;;TYPOGRAPHY;;;;"));
            assert!(out_text.contains("11;CS PRAKAS - ออกแบบโดย คุณชนก สามิติ;;;;;"));
            assert!(out_text.contains(
                "11;SARABUN - ออกแบบโดย คุณศุภกิจ เฉลิมลาภ ปรับปรุงโดย คัดสรร ดีมาก;;;;;"
            ));

            if out_file.path.ends_with("credits_ng.csv")
                || out_file.path.ends_with("credits_tw3re.csv")
            {
                let sapk_pos = out_text.find("credits_SAPKOWSKI").unwrap();
                let marker_pos = out_text.find(MARKER).unwrap();
                let first_cdpr_pos = out_text
                    .find("credits_DIRECTORS")
                    .or_else(|| out_text.find("credits_TW3RE_CODEVELOPED_BY"))
                    .unwrap();
                assert!(marker_pos > sapk_pos);
                assert!(marker_pos < first_cdpr_pos);
            }
        }
    }
}
