use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use tokio::fs;

use crate::{
    error::{bail, Result},
    net::{self, Job},
};

const ALL_URL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Deserialize)]
struct Pointer {
    url: String,
}

#[derive(Deserialize)]
struct Entry {
    manifest: Pointer,
}

#[derive(Deserialize)]
struct Raw {
    url: String,
    sha1: String,
    size: u64,
}

#[derive(Deserialize)]
struct Downloads {
    raw: Raw,
}

#[derive(Deserialize)]
struct File {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    downloads: Option<Downloads>,
    #[serde(default)]
    executable: bool,
    #[serde(default)]
    target: Option<String>,
}

#[derive(Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, File>,
}

fn platform() -> Result<&'static str> {
    Ok(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("linux", "x86_64") => "linux",
        ("linux", "x86") => "linux-i386",
        ("macos", "x86_64") => "mac-os",
        ("macos", "aarch64") => "mac-os-arm64",
        _ => bail!("no bundled Java for this platform, set a Java path in settings"),
    })
}

fn bin_path(home: &Path) -> PathBuf {
    if cfg!(windows) {
        home.join("bin").join("java.exe")
    } else if cfg!(target_os = "macos") {
        home.join("jre.bundle").join("Contents").join("Home").join("bin").join("java")
    } else {
        home.join("bin").join("java")
    }
}

pub struct Plan {
    pub jobs: Vec<Job>,
    dirs: Vec<PathBuf>,
    links: Vec<(PathBuf, String)>,
    marker: PathBuf,
}

pub struct Runtime {
    pub bin: PathBuf,
    pub plan: Option<Plan>,
}

pub async fn locate(c: &reqwest::Client, runtime_root: &Path, component: &str) -> Result<Runtime> {
    let home = runtime_root.join(component);
    let bin = bin_path(&home);
    let marker = home.join(".complete");
    if marker.exists() && bin.exists() {
        return Ok(Runtime { bin, plan: None });
    }

    let all: HashMap<String, HashMap<String, Vec<Entry>>> = net::get_json(c, ALL_URL).await?;
    let Some(entry) = all
        .get(platform()?)
        .and_then(|p| p.get(component))
        .and_then(|e| e.first())
    else {
        bail!("Mojang has no {component} runtime for this platform, set a Java path in settings");
    };
    let manifest: RuntimeManifest = net::get_json(c, &entry.manifest.url).await?;

    let (mut jobs, mut dirs, mut links) = (Vec::new(), Vec::new(), Vec::new());
    for (rel, f) in manifest.files {
        if !net::safe_rel(&rel) {
            bail!("unsafe path in the Java runtime manifest: {rel}");
        }
        let target = home.join(&rel);
        match (f.kind.as_str(), f.downloads, f.target) {
            ("directory", _, _) => dirs.push(target),
            ("link", _, Some(to)) => links.push((target, to)),
            ("file", Some(d), _) => jobs.push(Job {
                url: d.raw.url,
                path: target,
                sha1: Some(d.raw.sha1),
                size: d.raw.size,
                executable: f.executable,
            }),
            _ => {}
        }
    }
    Ok(Runtime { bin, plan: Some(Plan { jobs, dirs, links, marker }) })
}

impl Plan {
    pub async fn finish(self) -> Result<()> {
        for d in &self.dirs {
            fs::create_dir_all(d).await?;
        }
        #[cfg(unix)]
        for (path, target) in &self.links {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).await?;
            }
            let _ = fs::remove_file(path).await;
            fs::symlink(target, path).await?;
        }
        #[cfg(not(unix))]
        let _ = &self.links;
        fs::write(&self.marker, b"ok").await?;
        Ok(())
    }
}
