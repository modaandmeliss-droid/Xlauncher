use std::{
    io::Read,
    path::{Path, PathBuf},
};

use tokio::{fs, process::Command};

use crate::{
    error::{bail, Error, Result},
    java,
    mojang::{Lib, Resolved, VersionJson},
    net::{self, Emitter, Job, Tracker},
    store::{Loader, Store},
};

const FORGE: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

fn order(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect()
}

fn neo_prefix(mc: &str) -> String {
    let mut parts: Vec<&str> = mc.split('.').collect();
    if parts.first() == Some(&"1") {
        parts.remove(0);
        parts.resize(2, "0");
    } else {
        parts.resize(3, "0");
    }
    format!("{}.", parts.join("."))
}

pub async fn versions(c: &reqwest::Client, loader: Loader, mc: &str) -> Result<Vec<String>> {
    let (base, prefix) = match loader {
        Loader::Forge => (FORGE, format!("{mc}-")),
        Loader::Neoforge => (NEOFORGE, neo_prefix(mc)),
        Loader::Fabric => {
            let list: Vec<serde_json::Value> =
                net::get_json(c, &format!("https://meta.fabricmc.net/v2/versions/loader/{mc}")).await?;
            return Ok(list.iter().filter_map(|e| e["loader"]["version"].as_str().map(String::from)).collect());
        }
        Loader::Vanilla | Loader::Optifine => return Ok(Vec::new()),
    };
    let xml = String::from_utf8_lossy(&net::get_bytes(c, &format!("{base}/maven-metadata.xml")).await?).into_owned();
    let mut found: Vec<String> = xml
        .split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .filter(|v| v.starts_with(&prefix))
        .map(String::from)
        .collect();
    found.sort_by_key(|v| std::cmp::Reverse((!v.contains("beta"), order(v))));
    Ok(found)
}

async fn java_for(c: &reqwest::Client, store: &Store, component: &str, emit: &Emitter) -> Result<PathBuf> {
    let runtime = java::locate(c, &store.dir("runtime"), component).await?;
    if let Some(plan) = runtime.plan {
        let jobs = plan.jobs.clone();
        let tracker = Tracker::new("download", jobs.iter().map(|j| j.size).sum(), emit);
        net::fetch_all(c, jobs, &tracker).await?;
        plan.finish().await?;
    }
    Ok(runtime.bin)
}

async fn run(java: &Path, args: &[&std::ffi::OsStr], cwd: &Path) -> Result<()> {
    let mut cmd = Command::new(java);
    cmd.args(args).current_dir(cwd).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd.output().await?;
    if !out.status.success() {
        let text = [out.stdout, out.stderr].concat();
        let tail = String::from_utf8_lossy(&text[text.len().saturating_sub(600)..]).into_owned();
        bail!("loader installer failed: {tail}");
    }
    Ok(())
}

fn entry(jar: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    let broken = |e: zip::result::ZipError| Error::Msg(format!("{}: {e}", jar.display()));
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?).map_err(broken)?;
    let Ok(mut file) = zip.by_name(name) else { return Ok(None) };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

pub async fn profile(
    c: &reqwest::Client,
    store: &Store,
    loader: Loader,
    version: &str,
    component: &str,
    emit: &Emitter,
) -> Result<VersionJson> {
    if !net::safe_rel(version) {
        bail!("bad loader version");
    }
    let (base, name) = match loader {
        Loader::Forge => (FORGE, "forge"),
        _ => (NEOFORGE, "neoforge"),
    };
    let marker = store.dir("versions").join(format!(".{name}-{version}"));
    let json = |id: &str| store.dir("versions").join(id).join(format!("{id}.json"));
    if let Ok(id) = fs::read_to_string(&marker).await {
        if let Ok(bytes) = fs::read(json(&id)).await {
            return Ok(serde_json::from_slice(&bytes)?);
        }
    }
    let installer = store.dir("cache").join(format!("{name}-{version}-installer.jar"));
    let url = format!("{base}/{version}/{name}-{version}-installer.jar");
    let checksum = net::get_bytes(c, &format!("{url}.sha1")).await?;
    let Some(sha1) = String::from_utf8_lossy(&checksum).split_whitespace().next().map(str::to_string) else {
        bail!("no checksum for the {name} installer");
    };
    let job = Job { url, path: installer.clone(), sha1: Some(sha1), size: 0, executable: false };
    net::download_one(c, &job, &Tracker::new("download", 0, emit)).await?;
    let Some(raw) = entry(&installer, "version.json")? else {
        bail!("this {name} version is too old to be installed automatically");
    };
    let parsed: VersionJson = serde_json::from_slice(&raw)?;
    let profiles = store.root().join("launcher_profiles.json");
    if !profiles.exists() {
        fs::write(&profiles, r#"{"profiles":{}}"#).await?;
    }
    let java = java_for(c, store, component, emit).await?;
    let args = ["-jar".as_ref(), installer.as_os_str(), "--installClient".as_ref(), store.root().as_os_str()];
    run(&java, &args, &store.dir("cache")).await?;
    fs::write(&marker, &parsed.id).await?;
    let _ = fs::remove_file(installer).await;
    Ok(parsed)
}

fn local(rel: String, path: &Path) -> Result<Lib> {
    Ok(Lib { rel, url: String::new(), sha1: None, size: std::fs::metadata(path)?.len() })
}

pub async fn optifine(
    c: &reqwest::Client,
    store: &Store,
    jar: &Path,
    mc: &str,
    java: &Path,
    client: &Path,
    resolved: &mut Resolved,
) -> Result<()> {
    let stem = jar.file_stem().unwrap_or_default().to_string_lossy().replace(' ', "_");
    if !stem.contains(&format!("_{mc}_")) {
        bail!("choose an OptiFine file made for Minecraft {mc}");
    }
    let libraries = store.dir("libraries");
    let rel = format!("optifine/OptiFine/{stem}/{stem}.jar");
    let patched = libraries.join(&rel);
    if !patched.is_file() {
        fs::create_dir_all(patched.parent().unwrap_or(&libraries)).await?;
        let classpath = std::env::join_paths([jar, client]).map_err(|e| Error::Msg(e.to_string()))?;
        let args = ["-cp".as_ref(), classpath.as_os_str(), "optifine.Patcher".as_ref(), client.as_os_str(), jar.as_os_str(), patched.as_os_str()];
        run(java, &args, &libraries).await?;
    }
    let mut libs = vec![local(rel, &patched)?];
    if let Some(raw) = entry(jar, "launchwrapper-of.txt")? {
        let v = String::from_utf8_lossy(&raw).trim().to_string();
        let file = format!("launchwrapper-of-{v}.jar");
        let rel = format!("optifine/launchwrapper-of/{v}/{file}");
        let Some(bytes) = entry(jar, &file)? else { bail!("damaged OptiFine file") };
        if !net::safe_rel(&rel) {
            bail!("damaged OptiFine file");
        }
        let path = libraries.join(&rel);
        fs::create_dir_all(path.parent().unwrap_or(&libraries)).await?;
        fs::write(&path, bytes).await?;
        libs.push(local(rel, &path)?);
    } else {
        let rel = "net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar".to_string();
        let path = libraries.join(&rel);
        let url = format!("https://libraries.minecraft.net/{rel}");
        let job = Job { url, path: path.clone(), sha1: None, size: 0, executable: false };
        if !path.is_file() {
            let emit: Emitter = std::sync::Arc::new(|_| {});
            net::download_one(c, &job, &Tracker::new("download", 0, &emit)).await?;
        }
        libs.push(local(rel, &path)?);
    }
    resolved.libs.splice(0..0, libs);
    resolved.main_class = "net.minecraft.launchwrapper.Launch".into();
    resolved.game.extend(["--tweakClass".into(), "optifine.OptiFineTweaker".into()]);
    resolved.id = format!("{mc}-{stem}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{neo_prefix, order};

    #[test]
    fn neoforge_versions_follow_minecraft_numbers() {
        assert_eq!(neo_prefix("1.21.11"), "21.11.");
        assert_eq!(neo_prefix("1.21"), "21.0.");
        assert_eq!(neo_prefix("26.1"), "26.1.0.");
        assert!(order("21.11.42") > order("21.11.9"));
    }
}
