//! Whether there is a newer version of the app that asks. Both apps are released on their own from one
//! repository, so what GitHub calls its latest release may be one of the other app.

use serde::{Deserialize, Serialize};

use crate::{Error, Http, Result};

/// The last releases of both apps. One app is never this many ahead of the other.
const RELEASES: &str = "https://api.github.com/repos/opensome/some/releases?per_page=30";
const PAGES: &str = "https://github.com/opensome/some/releases/tag";

/// Which of the apps asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Mobile,
    Desktop,
}

impl App {
    /// What the names of its releases start with.
    fn prefix(self) -> &'static str {
        match self {
            Self::Mobile => "mobile-v",
            Self::Desktop => "desktop-v",
        }
    }

    /// What the names of the files end with that it is installed from.
    fn installer(self) -> &'static str {
        match self {
            Self::Mobile => ".apk",
            Self::Desktop => ".exe",
        }
    }
}

/// A version of an app that can be downloaded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// Such as "1.2.3"
    pub version: String,
    /// The address of its page
    pub page: String,
}

/// The newest release of `app`, if it is newer than `version`, such as "1.2.3".
pub fn newer(http: &Http, app: App, version: &str) -> Result<Option<Release>> {
    let headers = [
        ("Accept", "application/vnd.github+json"),
        ("User-Agent", "Some"),
    ];
    newer_in(&http.bytes(RELEASES, &headers)?, app, version)
}

#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn newer_in(answer: &[u8], app: App, version: &str) -> Result<Option<Release>> {
    let current =
        numbers(version).ok_or_else(|| Error::unreadable(format!("version {version}")))?;
    let releases: Vec<Listed> = serde_json::from_slice(answer)?;
    let newest = releases
        .iter()
        .filter(|release| !release.draft && !release.prerelease)
        // It is there some minutes before its files are.
        .filter(|release| {
            let mut files = release.assets.iter();
            files.any(|file| file.name.ends_with(app.installer()))
        })
        .filter_map(|release| numbers(release.tag_name.strip_prefix(app.prefix())?))
        .max();
    let newest = newest.filter(|newest| *newest > current);
    Ok(newest.map(|(major, minor, patch)| {
        let version = format!("{major}.{minor}.{patch}");
        Release {
            page: format!("{PAGES}/{}{version}", app.prefix()),
            version,
        }
    }))
}

/// The numbers of a version, which compare as versions do.
fn numbers(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, files: &[&str], more: &str) -> String {
        let files: Vec<_> = files
            .iter()
            .map(|name| format!(r#"{{"name":"{name}"}}"#))
            .collect();
        format!(
            r#"{{"tag_name":"{tag}","draft":false,"prerelease":{},"assets":[{}]}}"#,
            more == "prerelease",
            files.join(",")
        )
    }

    #[test]
    fn each_app_finds_its_own_newest_release() {
        let answer = format!(
            "[{}]",
            [
                // Its files aren't there yet.
                release("desktop-v0.12.0", &["SHA256SUMS"], ""),
                release("desktop-v0.11.0", &["Some.exe"], "prerelease"),
                release("mobile-v0.30.0", &["SHA256SUMS", "Some.apk"], ""),
                release("desktop-v0.9.1", &["Some.exe"], ""),
                release("desktop-v0.10.0", &["Some.exe"], ""),
                release("v9.0.0", &["Some.apk"], ""),
                release("desktop-vnext", &["Some.exe"], ""),
            ]
            .join(",")
        );
        let newer = |app, version| {
            let release = newer_in(answer.as_bytes(), app, version).unwrap();
            release.map(|release| release.version)
        };
        assert_eq!(newer(App::Desktop, "0.9.1").as_deref(), Some("0.10.0"));
        assert_eq!(newer(App::Desktop, "0.10.0"), None);
        assert_eq!(newer(App::Desktop, "1.0.0"), None);
        assert_eq!(newer(App::Mobile, "0.29.0").as_deref(), Some("0.30.0"));
        let release = newer_in(answer.as_bytes(), App::Mobile, "0.29.0").unwrap();
        assert_eq!(
            release.unwrap().page,
            "https://github.com/opensome/some/releases/tag/mobile-v0.30.0"
        );
    }

    #[test]
    fn what_cant_be_read_is_an_error() {
        assert!(newer_in(b"{}", App::Desktop, "0.1.0").is_err());
        assert!(newer_in(b"[]", App::Desktop, "next").is_err());
        assert_eq!(newer_in(b"[]", App::Desktop, "0.1.0"), Ok(None));
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn github_knows_releases_of_both() {
        for app in [App::Mobile, App::Desktop] {
            let release = newer(&Http::default(), app, "0.1.0").unwrap();
            println!("{:?}", release.expect("a release"));
        }
    }
}
