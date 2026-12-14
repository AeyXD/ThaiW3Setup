//! Check GitHub Releases for a newer version and pick the platform-appropriate archive.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use crate::net;
use crate::osutil::MACOS;
use crate::VERSION;

pub const REPO: &str = "FordenHillson/ThaiW3Setup";
pub const MAC_TAG: &str = "macos";
pub const LATEST_URL: &str = "https://api.github.com/repos/FordenHillson/ThaiW3Setup/releases/latest";
pub const LATEST_PAGE_URL: &str = "https://github.com/FordenHillson/ThaiW3Setup/releases/latest";
pub const RELEASES_API: &str = "https://api.github.com/repos/FordenHillson/ThaiW3Setup/releases?per_page=30";
pub const RELEASES_URL: &str = "https://github.com/FordenHillson/ThaiW3Setup/releases";

static DIGITS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d+").expect("valid digits regex"));

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
    pub page_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub download_url: String,
}

/// Parse up to 4 numeric components from a version string (e.g. `"v1.10.0"` -> `[1, 10, 0]`).
pub fn parse_version(tag: &str) -> Vec<u32> {
    let nums: Vec<u32> = DIGITS_RE
        .find_iter(tag)
        .filter_map(|m| m.as_str().parse::<u32>().ok())
        .take(4)
        .collect();
    if nums.is_empty() {
        vec![0]
    } else {
        nums
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PreIdent {
    Num(u32),
    Text(String),
}

fn version_sort_key(tag: &str) -> (Vec<u32>, bool, Vec<PreIdent>) {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split_once('+').map(|(a, _)| a).unwrap_or(trimmed);
    let (core_str, pre_str) = match without_build.split_once('-') {
        Some((before, after)) if before.bytes().any(|b| b.is_ascii_digit()) => {
            (before, Some(after))
        }
        _ => (without_build, None),
    };

    let core_nums = parse_version(core_str);
    let Some(pre) = pre_str.filter(|s| !s.is_empty()) else {
        return (core_nums, true, Vec::new());
    };

    let idents = pre
        .split('.')
        .filter(|p| !p.is_empty())
        .map(|part| {
            if part.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(n) = part.parse::<u32>() {
                    return PreIdent::Num(n);
                }
            }
            PreIdent::Text(part.to_ascii_lowercase())
        })
        .collect();

    (core_nums, false, idents)
}

/// Pick the `.zip` asset matching the current OS (`macos` tag iff `macos` is true).
pub fn pick_download_for_os(assets: &[Asset], is_macos: bool) -> String {
    for asset in assets {
        let lower = asset.name.to_ascii_lowercase();
        if lower.ends_with(".zip") && lower.contains(MAC_TAG) == is_macos {
            return asset.download_url.clone();
        }
    }
    String::new()
}

pub fn pick_download(assets: &[Asset]) -> String {
    pick_download_for_os(assets, MACOS)
}

/// Pick the best release asset for the current OS and install type.
///
/// - macOS: `.zip` containing `macos`.
/// - Windows installer (`!is_portable`): prefers `*-setup.exe`, then any `.exe`, then Windows `.zip`.
/// - Windows portable (`is_portable`): Windows `.zip` without `macos`.
pub fn pick_download_for_install(assets: &[Asset], is_macos: bool, is_portable: bool) -> String {
    if is_macos {
        return pick_download_for_os(assets, true);
    }
    if !is_portable {
        if let Some(setup) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
        {
            return setup.download_url.clone();
        }
        if let Some(exe) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        {
            return exe.download_url.clone();
        }
    }
    pick_download_for_os(assets, false)
}

pub(crate) fn parse_release_value_for_install(
    val: &JsonValue,
    is_macos: bool,
    is_portable: bool,
) -> Option<ReleaseInfo> {
    let obj = val.as_object()?;
    let tag = obj.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let notes = obj
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let page_url = obj
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(RELEASES_URL)
        .to_string();

    let assets: Vec<Asset> = obj
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let name = a.get("name")?.as_str()?.to_string();
                    let download_url = a.get("browser_download_url")?.as_str()?.to_string();
                    Some(Asset { name, download_url })
                })
                .collect()
        })
        .unwrap_or_default();

    let dl = pick_download_for_install(&assets, is_macos, is_portable);
    if is_macos && dl.is_empty() {
        return None;
    }

    Some(ReleaseInfo {
        version,
        notes,
        download_url: if dl.is_empty() {
            RELEASES_URL.to_string()
        } else {
            dl
        },
        page_url,
    })
}

#[allow(dead_code)]
pub(crate) fn parse_release_value(val: &JsonValue, is_macos: bool) -> Option<ReleaseInfo> {
    parse_release_value_for_install(val, is_macos, true)
}

pub(crate) fn select_latest_from_json_for_install(
    latest_json: Option<&JsonValue>,
    releases_json: Option<&JsonValue>,
    is_macos: bool,
    is_portable: bool,
) -> Option<ReleaseInfo> {
    if !is_macos {
        if let Some(val) = latest_json {
            return parse_release_value_for_install(val, false, is_portable);
        }
        return None;
    }

    let arr = releases_json?.as_array()?;
    let mut best: Option<((Vec<u32>, bool, Vec<PreIdent>), ReleaseInfo)> = None;
    for rel in arr {
        if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(info) = parse_release_value_for_install(rel, true, is_portable) else {
            continue;
        };
        let key = version_sort_key(&info.version);
        if best.as_ref().is_none_or(|(b_key, _)| key > *b_key) {
            best = Some((key, info));
        }
    }
    best.map(|(_, info)| info)
}

#[allow(dead_code)]
pub(crate) fn select_latest_from_json(
    latest_json: Option<&JsonValue>,
    releases_json: Option<&JsonValue>,
    is_macos: bool,
) -> Option<ReleaseInfo> {
    select_latest_from_json_for_install(latest_json, releases_json, is_macos, true)
}

pub(crate) fn parse_tag_from_redirect_url(url: &str) -> Option<String> {
    let (_, after) = url.split_once("/releases/tag/")?;
    let clean = after
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn fetch_json(url: &str) -> Result<JsonValue, String> {
    let bytes = net::get_bytes(url, "ThaiW3Setup", 15).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

fn fetch_latest_via_redirect() -> Result<Option<ReleaseInfo>, String> {
    let resp = net::client()
        .get(LATEST_PAGE_URL)
        .header(reqwest::header::USER_AGENT, "ThaiW3Setup")
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let final_url = resp.url().as_str().to_string();
    let Some(tag) = parse_tag_from_redirect_url(&final_url) else {
        return Ok(None);
    };
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    Ok(Some(ReleaseInfo {
        version,
        notes: String::new(),
        download_url: final_url.clone(),
        page_url: final_url,
    }))
}

pub fn fetch_latest_for_install(is_portable: bool) -> Result<Option<ReleaseInfo>, String> {
    if !MACOS {
        match fetch_json(LATEST_URL) {
            Ok(val) => {
                return Ok(select_latest_from_json_for_install(
                    Some(&val),
                    None,
                    false,
                    is_portable,
                ));
            }
            Err(api_err) => {
                if let Ok(Some(info)) = fetch_latest_via_redirect() {
                    return Ok(Some(info));
                }
                return Err(api_err);
            }
        }
    }
    let val = fetch_json(RELEASES_API)?;
    Ok(select_latest_from_json_for_install(
        None,
        Some(&val),
        true,
        is_portable,
    ))
}

pub fn fetch_latest() -> Option<ReleaseInfo> {
    fetch_latest_for_install(true).ok().flatten()
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    version_sort_key(remote) > version_sort_key(local)
}

pub fn check_for_update_for_install(is_portable: bool) -> Result<Option<ReleaseInfo>, String> {
    let Some(info) = fetch_latest_for_install(is_portable)? else {
        return Ok(None);
    };
    if is_newer(&info.version, VERSION) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

pub fn check_for_update() -> Option<ReleaseInfo> {
    check_for_update_for_install(true).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, url: &str) -> Asset {
        Asset {
            name: name.to_string(),
            download_url: url.to_string(),
        }
    }

    #[test]
    fn pick_download_matches_target_platform() {
        let win = asset("ThaiW3Setup-0.5.0.zip", "https://x/win.zip");
        let mac = asset("ThaiW3Setup-macos-arm64-0.5.0.zip", "https://x/mac.zip");
        let txt = asset("ThaiW3Setup-0.5.0.zip.sha256", "https://x/sum");

        for (is_mac, ours, other) in [(true, &mac, &win), (false, &win, &mac)] {
            assert_eq!(
                pick_download_for_os(&[txt.clone(), win.clone(), mac.clone()], is_mac),
                ours.download_url
            );
            assert_eq!(
                pick_download_for_os(&[mac.clone(), win.clone()], is_mac),
                ours.download_url
            );
            assert_eq!(pick_download_for_os(&[other.clone()], is_mac), "");
            assert_eq!(pick_download_for_os(&[txt.clone()], is_mac), "");
            assert_eq!(pick_download_for_os(&[], is_mac), "");
        }
    }

    #[test]
    fn release_selection_windows_vs_macos() {
        let releases = serde_json::json!([
            {
                "tag_name": "v9.9.11",
                "body": "draft",
                "html_url": "https://x/tag/v9.9.11",
                "draft": true,
                "prerelease": false,
                "assets": [{"name": "ThaiW3Setup-macos-arm64-9.9.11.zip", "browser_download_url": "https://x/mac11.zip"}]
            },
            {
                "tag_name": "v9.9.10",
                "body": "pre",
                "html_url": "https://x/tag/v9.9.10",
                "draft": false,
                "prerelease": true,
                "assets": [{"name": "ThaiW3Setup-macos-arm64-9.9.10.zip", "browser_download_url": "https://x/mac10.zip"}]
            },
            {
                "tag_name": "v9.9.9",
                "body": "stable",
                "html_url": "https://x/tag/v9.9.9",
                "draft": false,
                "prerelease": false,
                "assets": [{"name": "ThaiW3Setup-9.9.9.zip", "browser_download_url": "https://x/win9.zip"}]
            }
        ]);

        // macOS picks highest non-draft with mac asset (9.9.10)
        let mac_best = select_latest_from_json(None, Some(&releases), true).unwrap();
        assert_eq!(mac_best.version, "9.9.10");
        assert_eq!(mac_best.download_url, "https://x/mac10.zip");

        // Windows picks /releases/latest directly
        let latest_win = &releases[2];
        let win_best = select_latest_from_json(Some(latest_win), None, false).unwrap();
        assert_eq!(win_best.version, "9.9.9");
        assert_eq!(win_best.download_url, "https://x/win9.zip");
    }

    #[test]
    fn version_comparison_and_sorting() {
        assert_eq!(parse_version("v1.2.3"), vec![1, 2, 3]);
        assert!(parse_version("1.10.0") > parse_version("1.9.9"));
        assert_eq!(parse_version("nonsense"), vec![0]);
        assert!(is_newer("1.0.0", "0.6.4"));
        assert!(!is_newer("0.6.4", "1.0.0"));

        // SemVer pre-release ordering
        assert!(is_newer("1.0.0-alpha.1", "0.6.4"));
        assert!(is_newer("1.0.0-alpha.2", "1.0.0-alpha.1"));
        assert!(!is_newer("1.0.0-alpha.1", "1.0.0-alpha.2"));
        assert!(is_newer("1.0.0-alpha.10", "1.0.0-alpha.2"));
        assert!(is_newer("1.0.0-beta.1", "1.0.0-alpha.2"));
        assert!(is_newer("1.0.0", "1.0.0-alpha.2"));
        assert!(!is_newer("1.0.0-alpha.2", "1.0.0"));
        assert!(!is_newer("macos-preview-0.4.8", "0.6.4"));
        assert!(is_newer("0.6.4", "macos-preview-0.4.8"));
    }

    #[test]
    fn pick_download_for_install_prefers_setup_exe_for_windows_installer() {
        let setup = asset("ThaiW3Setup-0.7.2-setup.exe", "https://x/setup.exe");
        let win_zip = asset("ThaiW3Setup-0.7.2.zip", "https://x/win.zip");
        let mac_zip = asset("ThaiW3Setup-macos-arm64-0.7.2.zip", "https://x/mac.zip");
        let sha = asset("ThaiW3Setup-0.7.2-setup.exe.sha256", "https://x/sha");

        let all = vec![sha, win_zip.clone(), setup.clone(), mac_zip.clone()];
        assert_eq!(
            pick_download_for_install(&all, false, false),
            "https://x/setup.exe"
        );
        assert_eq!(
            pick_download_for_install(&all, false, true),
            "https://x/win.zip"
        );
        assert_eq!(
            pick_download_for_install(&all, true, false),
            "https://x/mac.zip"
        );

        // Falls back to Windows .zip if no .exe asset is present
        assert_eq!(
            pick_download_for_install(&[win_zip, mac_zip], false, false),
            "https://x/win.zip"
        );
    }

    #[test]
    fn select_latest_from_json_for_install_respects_install_type() {
        let latest_win = serde_json::json!({
            "tag_name": "v0.7.2",
            "body": "notes",
            "html_url": "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/v0.7.2",
            "assets": [
                {"name": "ThaiW3Setup-0.7.2-setup.exe", "browser_download_url": "https://x/setup.exe"},
                {"name": "ThaiW3Setup-0.7.2.zip", "browser_download_url": "https://x/win.zip"}
            ]
        });

        let installer =
            select_latest_from_json_for_install(Some(&latest_win), None, false, false).unwrap();
        assert_eq!(installer.version, "0.7.2");
        assert_eq!(installer.download_url, "https://x/setup.exe");

        let portable =
            select_latest_from_json_for_install(Some(&latest_win), None, false, true).unwrap();
        assert_eq!(portable.version, "0.7.2");
        assert_eq!(portable.download_url, "https://x/win.zip");
    }

    #[test]
    fn parse_tag_from_redirect_url_extracts_tag() {
        assert_eq!(
            parse_tag_from_redirect_url(
                "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/v0.7.2"
            ),
            Some("v0.7.2".to_string())
        );
        assert_eq!(
            parse_tag_from_redirect_url(
                "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/v0.7.2/?foo=bar#top"
            ),
            Some("v0.7.2".to_string())
        );
        assert_eq!(
            parse_tag_from_redirect_url(
                "https://github.com/FordenHillson/ThaiW3Setup/releases/latest"
            ),
            None
        );
        assert_eq!(
            parse_tag_from_redirect_url(
                "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/"
            ),
            None
        );
    }
}
