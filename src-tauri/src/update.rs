use std::{path::Path, sync::Arc};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

use crate::{
    error::{bail, Error, Result},
    net::{self, Job, Tracker},
    AppState,
};

const LATEST: &str = "https://api.github.com/repos/modaandmeliss-droid/Xlauncher/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn parse(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let parsed = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(parsed)
}

async fn newer(app: &AppHandle, http: &reqwest::Client) -> Result<Option<Release>> {
    let release: Release = net::get_json(http, LATEST).await?;
    let current = parse(&app.package_info().version.to_string());
    Ok((parse(&release.tag_name) > current).then_some(release))
}

fn matches(path: &Path, digest: &str) -> Result<bool> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    Ok(format!("sha256:{:x}", hasher.finalize()).eq_ignore_ascii_case(digest))
}

#[tauri::command]
pub async fn check_update(app: AppHandle, s: State<'_, AppState>) -> Result<Option<String>> {
    Ok(newer(&app, &s.http).await?.map(|r| r.tag_name))
}

#[tauri::command]
pub async fn install_update(app: AppHandle, s: State<'_, AppState>) -> Result<()> {
    if !s.active().is_empty() {
        bail!("stop the game first");
    }
    let Some(release) = newer(&app, &s.http).await? else {
        bail!("XLauncher is already up to date");
    };
    let Some(asset) = release.assets.into_iter().find(|a| a.name.ends_with("-setup.exe")) else {
        bail!("the release has no Windows installer yet");
    };
    let Some(digest) = asset.digest else {
        bail!("the installer has no checksum");
    };
    if !net::safe_rel(&asset.name) {
        bail!("unexpected installer name: {}", asset.name);
    }

    let dir = app.path().app_cache_dir().map_err(|e| Error::Msg(e.to_string()))?;
    let job = Job {
        url: asset.browser_download_url,
        path: dir.join("update").join(&asset.name),
        sha1: None,
        size: asset.size,
        executable: false,
    };
    let tracker = Tracker::new("update", asset.size, &(Arc::new(|_| {}) as net::Emitter));
    net::download_one(&s.http, &job, &tracker).await?;
    if !matches(&job.path, &digest)? {
        let _ = std::fs::remove_file(&job.path);
        bail!("the downloaded installer is damaged, try again");
    }

    std::process::Command::new(&job.path).args(["/P", "/R", "/UPDATE"]).spawn()?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn versions_compare_by_number() {
        assert!(parse("v0.1.10") > parse("0.1.9"));
        assert!(parse("v0.2.0") > parse("0.1.9"));
        assert_eq!(parse("v0.1.4"), parse("0.1.4"));
        assert_eq!(parse("nightly"), None);
        assert_eq!(parse("1.0"), None);
    }
}
