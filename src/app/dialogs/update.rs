//! On-demand update check against GitHub Releases (never runs automatically).

use super::Outcome;
use crate::{backend, i18n::t};
use eframe::egui;

pub(crate) const RELEASES_URL: &str = "https://github.com/flavw/LumeView/releases";
const LATEST_API_URL: &str = "https://api.github.com/repos/flavw/LumeView/releases/latest";

/// Information about a newer release found on GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseInfo {
    pub(crate) version: String,
    pub(crate) release_url: String,
    pub(crate) installer_url: Option<String>,
}

/// State of the on-demand Check for updates dialog.
pub(crate) enum UpdateCheck {
    Checking,
    UpToDate(String),
    Available(ReleaseInfo),
    Failed(String),
}

/// Queries GitHub's latest release API on a background worker thread.
/// Returns `Ok(Some(info))` when a newer version is available, `Ok(None)` when already up to date.
pub(crate) fn check_latest() -> Result<Option<ReleaseInfo>, String> {
    let output = backend::command("curl")
        .args([
            "-fsSL",
            "--max-time",
            "10",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: LumeView",
            LATEST_API_URL,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() { format!("HTTP/curl exit {}", output.status) } else { stderr });
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_release_json(&body, env!("CARGO_PKG_VERSION"))
}

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn parse_release_json(body: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let value: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing tag_name in release response.".to_owned())?;
    let latest_version = tag.trim().trim_start_matches(['v', 'V']).to_owned();
    if !is_newer(&latest_version, current_version) {
        return Ok(None);
    }
    let release_url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("https://"))
        .unwrap_or(RELEASES_URL)
        .to_owned();
    let installer_url = value.get("assets").and_then(|v| v.as_array()).and_then(|assets| {
        let mut fallback_exe = None;
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("https://"));
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".exe") {
                if let Some(url) = url {
                    if lower.contains("setup") || lower.contains("installer") {
                        return Some(url.to_owned());
                    }
                    if fallback_exe.is_none() {
                        fallback_exe = Some(url.to_owned());
                    }
                }
            }
        }
        fallback_exe
    });
    Ok(Some(ReleaseInfo { version: latest_version, release_url, installer_url }))
}

/// Renders the Check for updates dialog.
pub(super) fn show(ui: &mut egui::Ui, state: &UpdateCheck) -> Outcome {
    ui.set_width(420.0);
    let current = env!("CARGO_PKG_VERSION");
    match state {
        UpdateCheck::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("Checking for updates"));
            });
        }
        UpdateCheck::UpToDate(version) => {
            ui.label(egui::RichText::new(t("You are using the latest version.")).strong());
            ui.label(format!("LumeView {version}"));
            ui.add_space(6.0);
            if ui.button(t("Open GitHub releases")).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
            }
        }
        UpdateCheck::Available(info) => {
            ui.label(egui::RichText::new(t("A new version is available.")).strong());
            crate::icons::label_with_arrows(ui, &format!("LumeView {current} → {}", info.version), false);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let download_target = info.installer_url.as_deref().unwrap_or(&info.release_url);
                if ui.button(t("Download installer")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(download_target));
                }
                if ui.button(t("View release notes")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&info.release_url));
                }
            });
        }
        UpdateCheck::Failed(error) => {
            ui.label(egui::RichText::new(t("Could not check for updates.")).strong());
            ui.small(error);
            ui.add_space(6.0);
            if ui.button(t("Open GitHub releases")).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
            }
        }
    }
    Outcome::Keep
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_version_comparison_detects_newer_releases() {
        assert!(is_newer("0.38.16", "0.38.15"));
        assert!(is_newer("v0.39.0", "0.38.15"));
        assert!(is_newer("1.0.0", "0.38.15"));
        assert!(!is_newer("v0.38.15", "0.38.15"));
        assert!(!is_newer("0.38.14", "0.38.15"));
    }

    #[test]
    fn release_json_extracts_installer_url_when_newer() {
        let json = r#"{
            "tag_name": "v0.39.0",
            "html_url": "https://github.com/flavw/LumeView/releases/tag/v0.39.0",
            "assets": [
                {"name": "LumeView-0.39.0-Windows-x64.zip", "browser_download_url": "https://github.com/flavw/LumeView/releases/download/v0.39.0/LumeView.zip"},
                {"name": "LumeView-Setup.exe", "browser_download_url": "https://github.com/flavw/LumeView/releases/download/v0.39.0/LumeView-Setup.exe"}
            ]
        }"#;
        let info = parse_release_json(json, "0.38.15").unwrap().unwrap();
        assert_eq!(info.version, "0.39.0");
        assert_eq!(
            info.installer_url.as_deref(),
            Some("https://github.com/flavw/LumeView/releases/download/v0.39.0/LumeView-Setup.exe")
        );
        assert!(parse_release_json(json, "0.39.0").unwrap().is_none());
    }
}
