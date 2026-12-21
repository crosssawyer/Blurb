//! Quiet background GitHub Release update checker for Blurb.
//!
//! Zero extra crate dependencies and zero idle CPU: queries GitHub's public
//! `/releases/latest` endpoint via system `curl` with a strict timeout, parses
//! the response with `rune_json`, and silently falls back to `gh api` when the
//! repository is private on a developer machine.

use std::process::Command;

pub const GITHUB_REPO: &str = "crosssawyer/Blurb";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseUpdate {
    pub version: String,
    pub tag: String,
    pub url: String,
}

/// Parses a `vX.Y.Z` or `X.Y.Z` semantic version string into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` iff `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Parses a GitHub `/releases/latest` JSON payload into a `ReleaseUpdate` if newer than `current`.
pub fn parse_release_json(body: &str, current: &str) -> Option<ReleaseUpdate> {
    let val = rune_json::parse_owned(body).ok()?;
    let tag = val.get("tag_name")?.as_str()?.trim().to_owned();
    if tag.is_empty() || !is_newer_version(current, &tag) {
        return None;
    }
    let clean_ver = tag.trim_start_matches(['v', 'V']).to_owned();
    let url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|u| u.starts_with("https://"))
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"));
    Some(ReleaseUpdate {
        version: clean_ver,
        tag,
        url,
    })
}

fn fetch_latest_json() -> Option<String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let ua = format!("Blurb/{CURRENT_VERSION}");
    if let Ok(out) = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--max-time",
            "6",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            &api_url,
        ])
        .output()
        && out.status.success()
    {
        let body = String::from_utf8_lossy(&out.stdout).into_owned();
        if !body.trim().is_empty() {
            return Some(body);
        }
    }

    // Silent fallback for private repos on developer machines signed into `gh`.
    for gh_bin in ["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "gh"] {
        if let Ok(out) = Command::new(gh_bin)
            .args(["api", &format!("repos/{GITHUB_REPO}/releases/latest")])
            .output()
            && out.status.success()
        {
            let body = String::from_utf8_lossy(&out.stdout).into_owned();
            if !body.trim().is_empty() {
                return Some(body);
            }
        }
    }

    None
}

/// Blocking network check intended to run on a background thread.
/// Returns `Ok(Some(update))` if a newer version exists, `Ok(None)` if up to date,
/// or `Err(())` if offline / unreachable.
pub fn check_latest_release() -> Result<Option<ReleaseUpdate>, ()> {
    let Some(body) = fetch_latest_json() else {
        return Err(());
    };
    Ok(parse_release_json(&body, CURRENT_VERSION))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_prefixes_and_bumps() {
        assert!(is_newer_version("0.2.0", "v0.3.0"));
        assert!(is_newer_version("0.2.0", "0.2.1"));
        assert!(is_newer_version("0.2.0", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.2.0", "invalid"));
    }

    #[test]
    fn parses_github_release_json_payload() {
        let json = r#"{
            "tag_name": "v0.3.0",
            "html_url": "https://github.com/crosssawyer/Blurb/releases/tag/v0.3.0"
        }"#;
        let upd = parse_release_json(json, "0.2.0").expect("should detect v0.3.0");
        assert_eq!(upd.version, "0.3.0");
        assert_eq!(upd.tag, "v0.3.0");
        assert_eq!(
            upd.url,
            "https://github.com/crosssawyer/Blurb/releases/tag/v0.3.0"
        );
        assert!(parse_release_json(json, "0.3.0").is_none());
    }
}
