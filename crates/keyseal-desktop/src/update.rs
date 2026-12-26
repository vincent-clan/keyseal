//! Update check against GitHub Releases.
//!
//! Stable channel only considers published, non-prerelease releases. Beta
//! channel additionally considers pre-releases (alpha / beta / rc tags).
//! The repository is private by default, so requests optionally carry a token
//! from `KEYSEAL_GITHUB_TOKEN`; for a public repository no token is required.

use std::cmp::Ordering;
use std::fmt;
use std::time::Duration;

use serde::Deserialize;

use crate::theme::UpdateChannel;

pub const RELEASES_URL: &str =
    "https://api.github.com/repos/vincent-clan/keyseal/releases?per_page=30";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
}

impl Version {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let raw = raw.strip_prefix('v').unwrap_or(raw);
        let (core, pre) = match raw.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (raw, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let pre = pre
            .map(|p| {
                p.split('.')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => compare_prerelease(&self.pre, &other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// SemVer 2.0 precedence: numeric identifiers compare numerically, numeric
/// identifiers have lower precedence than alphanumeric ones, and a shorter
/// identifier list has lower precedence when all preceding identifiers match.
fn compare_prerelease(a: &[String], b: &[String]) -> Ordering {
    for (x, y) in a.iter().zip(b.iter()) {
        let x_num = x.parse::<u64>();
        let y_num = y.parse::<u64>();
        let ord = match (x_num, y_num) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: Version,
    pub name: Option<String>,
    pub url: String,
    pub notes: String,
    pub prerelease: bool,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateError {
    Network(String),
    Http(u16),
    Parse(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(msg) => write!(f, "{msg}"),
            Self::Http(code) => write!(f, "HTTP {code}"),
            Self::Parse(msg) => write!(f, "{msg}"),
        }
    }
}

/// Pick the newest release that is newer than `current` for the requested
/// channel. Drafts are always ignored; stable channel ignores pre-releases.
pub fn select_release(
    raw: &str,
    channel: UpdateChannel,
    current: &Version,
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let releases: Vec<GitHubRelease> =
        serde_json::from_str(raw).map_err(|err| UpdateError::Parse(err.to_string()))?;
    Ok(pick_release(releases, channel, current))
}

fn pick_release(
    releases: Vec<GitHubRelease>,
    channel: UpdateChannel,
    current: &Version,
) -> Option<ReleaseInfo> {
    let mut best: Option<(ReleaseInfo, Version)> = None;
    for release in releases {
        if release.draft {
            continue;
        }
        let Some(version) = Version::parse(&release.tag_name) else {
            continue;
        };
        if release.prerelease || version.is_prerelease() {
            if channel != UpdateChannel::Beta {
                continue;
            }
        }
        if version <= *current {
            continue;
        }
        let info = ReleaseInfo {
            version: version.clone(),
            name: release.name,
            url: release
                .html_url
                .unwrap_or_else(|| "https://github.com/vincent-clan/keyseal/releases".into()),
            notes: release.body.unwrap_or_default(),
            prerelease: release.prerelease || version.is_prerelease(),
            published_at: release.published_at,
        };
        if best.as_ref().is_none_or(|(_, v)| version > *v) {
            best = Some((info, version));
        }
    }
    best.map(|(info, _)| info)
}

/// Query GitHub Releases and return the newest applicable release, if any.
pub fn check_for_update(
    channel: UpdateChannel,
    current: &Version,
    token: Option<&str>,
) -> Result<Option<ReleaseInfo>, UpdateError> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build();
    let agent: ureq::Agent = config.into();
    let user_agent = format!("Keyseal/{}", crate::update::current_version());
    let mut request = agent
        .get(RELEASES_URL)
        .header("User-Agent", &user_agent)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(token) = token.filter(|t| !t.trim().is_empty()) {
        request = request.header("Authorization", format!("Bearer {}", token.trim()));
    }
    let mut response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(code)) => return Err(UpdateError::Http(code)),
        Err(err) => return Err(UpdateError::Network(err.to_string())),
    };
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(UpdateError::Http(status));
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|err| UpdateError::Network(err.to_string()))?;
    select_release(&body, channel, current)
}

pub fn current_version() -> &'static str {
    env!("KEYSEAL_VERSION")
}

pub fn current() -> Version {
    Version::parse(current_version()).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
        pre: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn parses_versions() {
        assert_eq!(v("0.1.0").to_string(), "0.1.0");
        assert_eq!(v("v1.2.3").to_string(), "1.2.3");
        assert_eq!(v("v1.2.3-beta.2").to_string(), "1.2.3-beta.2");
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("abc").is_none());
    }

    #[test]
    fn orders_semver_precedence() {
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.1") > v("1.0.0-beta.9"));
        assert!(v("1.0.0-beta.10") > v("1.0.0-beta.2"));
        assert!(v("1.0.0-beta.2") > v("1.0.0-beta"));
        assert!(v("1.0.0-1") < v("1.0.0-alpha"));
    }

    fn sample_releases() -> &'static str {
        r#"[
            {"tag_name":"v0.3.0-beta.1","name":"Beta 1","html_url":"https://example/beta","prerelease":true,"draft":false,"body":"notes beta"},
            {"tag_name":"v0.2.0","name":"Stable 0.2","html_url":"https://example/stable","prerelease":false,"draft":false,"body":"notes stable"},
            {"tag_name":"v0.4.0","name":"Draft","html_url":"https://example/draft","prerelease":false,"draft":true,"body":""},
            {"tag_name":"v0.1.0","name":"Old","html_url":"https://example/old","prerelease":false,"draft":false,"body":""}
        ]"#
    }

    #[test]
    fn stable_channel_skips_prereleases_and_drafts() {
        let picked = select_release(sample_releases(), UpdateChannel::Stable, &v("0.1.0"))
            .unwrap()
            .unwrap();
        assert_eq!(picked.version.to_string(), "0.2.0");
        assert!(!picked.prerelease);
        assert_eq!(picked.url, "https://example/stable");
    }

    #[test]
    fn beta_channel_includes_prereleases() {
        let picked = select_release(sample_releases(), UpdateChannel::Beta, &v("0.2.0"))
            .unwrap()
            .unwrap();
        assert_eq!(picked.version.to_string(), "0.3.0-beta.1");
        assert!(picked.prerelease);
        assert_eq!(picked.url, "https://example/beta");
    }

    #[test]
    fn returns_none_when_up_to_date() {
        assert!(
            select_release(sample_releases(), UpdateChannel::Stable, &v("0.2.0"))
                .unwrap()
                .is_none()
        );
        assert!(
            select_release(sample_releases(), UpdateChannel::Beta, &v("0.3.0-beta.1"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn stable_release_is_offered_to_beta_channel() {
        let picked = select_release(sample_releases(), UpdateChannel::Beta, &v("0.1.0"))
            .unwrap()
            .unwrap();
        // 0.3.0-beta.1 > 0.2.0 (minor 3 > 2), so beta wins.
        assert_eq!(picked.version.to_string(), "0.3.0-beta.1");
    }
}
