use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use serde::Deserialize;
use tokio::fs;

use crate::{
    error::{bail, Result},
    fabric,
    loaders,
    filecache::FileCache,
    java,
    mojang::{self, Resolved},
    natives,
    net::{self, Emitter, Job, Progress, Tracker},
    store::{Instance, Loader, Store},
    timings::Timings,
};

const ASSETS_URL: &str = "https://resources.download.minecraft.net";

pub struct Prepared {
    pub resolved: Resolved,
    pub java: PathBuf,
    pub client_jar: PathBuf,
    pub log_arg: Option<String>,
}

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
}

pub fn client_jar(store: &Store, mc: &str) -> PathBuf {
    store.dir("versions").join(mc).join(format!("{mc}.jar"))
}

pub async fn prepare(
    c: &reqwest::Client,
    store: &Store,
    inst: &Instance,
    emit: &Emitter,
    timings: &mut Timings,
) -> Result<Prepared> {
    emit(Progress { stage: "resolve", done: 0, total: 0 });

    if inst.loader == Loader::Fabric && mojang::generation(&inst.mc_version) < 14 {
        bail!("Fabric supports Minecraft 1.14 and newer");
    }
    let vanilla = mojang::vanilla_json(c, store, &inst.mc_version).await?;
    let component = vanilla.java_version.as_ref().map_or("jre-legacy", |j| j.component.as_str()).to_string();
    let mut resolved = match inst.loader {
        Loader::Vanilla | Loader::Optifine => mojang::resolve(vanilla, None)?,
        Loader::Forge | Loader::Neoforge => {
            let version = match &inst.loader_version {
                Some(v) => v.clone(),
                None => match loaders::versions(c, inst.loader, &inst.mc_version).await?.into_iter().next() {
                    Some(v) => v,
                    None => bail!("this loader does not support Minecraft {}", inst.mc_version),
                },
            };
            pin(store, &inst.id, &version)?;
            let profile = loaders::profile(c, store, inst.loader, &version, &component, emit).await?;
            mojang::resolve(profile, Some(vanilla))?
        }
        Loader::Fabric => {
            let loader = match &inst.loader_version {
                Some(v) => v.clone(),
                None => {
                    let v = fabric::latest_loader(c, &inst.mc_version).await?;
                    pin(store, &inst.id, &v)?;
                    v
                }
            };
            let profile = fabric::profile(c, store, &inst.mc_version, &loader).await?;
            mojang::resolve(profile, Some(vanilla))?
        }
    };

    timings.mark("version json");

    let libraries = store.dir("libraries");
    let forge = matches!(inst.loader, Loader::Forge | Loader::Neoforge);
    let jar = client_jar(store, if forge { &resolved.id } else { &inst.mc_version });
    for lib in resolved.libs.iter().chain(resolved.natives.iter().map(|n| &n.lib)) {
        if !net::safe_rel(&lib.rel) {
            bail!("unsafe library path in the version manifest: {}", lib.rel);
        }
    }
    let mut jobs: Vec<Job> = resolved
        .libs
        .iter()
        .map(|l| Job {
            url: l.url.clone(),
            path: libraries.join(&l.rel),
            sha1: l.sha1.clone(),
            size: l.size,
            executable: false,
        })
        .collect();
    jobs.extend(resolved.natives.iter().map(|n| Job {
        url: n.lib.url.clone(),
        path: libraries.join(&n.lib.rel),
        sha1: n.lib.sha1.clone(),
        size: n.lib.size,
        executable: false,
    }));
    jobs.push(Job {
        url: resolved.client.url.clone(),
        path: jar.clone(),
        sha1: resolved.client.sha1.clone(),
        size: resolved.client.size.unwrap_or(0),
        executable: false,
    });

    let assets = store.dir("assets");
    let index_path = assets.join("indexes").join(format!("{}.json", resolved.assets_id));
    let cached = fs::read(&index_path)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice::<AssetIndex>(&b).ok());
    let index = match cached {
        Some(i) => i,
        None => {
            let b = net::get_bytes(c, &resolved.assets_url).await?;
            let i: AssetIndex = serde_json::from_slice(&b)?;
            fs::create_dir_all(assets.join("indexes")).await?;
            fs::write(&index_path, &b).await?;
            i
        }
    };
    timings.mark("asset index");
    let mut hashes = HashSet::new();
    for obj in index.objects.into_values() {
        if obj.hash.len() != 40 || !obj.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("malformed asset hash in the asset index");
        }
        if hashes.insert(obj.hash.clone()) {
            let prefix = &obj.hash[..2];
            jobs.push(Job {
                url: format!("{ASSETS_URL}/{prefix}/{}", obj.hash),
                path: assets.join("objects").join(prefix).join(&obj.hash),
                sha1: Some(obj.hash),
                size: obj.size,
                executable: false,
            });
        }
    }

    let mut log_arg = None;
    if (12..=16).contains(&mojang::generation(&inst.mc_version)) {
        if let Some(log) = &resolved.log_config {
            if !net::safe_rel(&log.file.id) {
                bail!("unsafe log config name in the version manifest");
            }
            let path = assets.join("log_configs").join(&log.file.id);
            log_arg = Some(log.argument.replace("${path}", &path.to_string_lossy()));
            jobs.push(Job {
                url: log.file.url.clone(),
                path,
                sha1: Some(log.file.sha1.clone()),
                size: log.file.size,
                executable: false,
            });
        }
    }

    let custom = match inst.options.java.trim() {
        "" => store.snapshot().settings.java_path,
        own => own.to_string(),
    };
    let (java_bin, plan) = if custom.trim().is_empty() {
        let rt = java::locate(c, &store.dir("runtime"), &resolved.java_component).await?;
        (rt.bin, rt.plan)
    } else {
        let p = PathBuf::from(custom.trim());
        if !p.is_file() {
            bail!("Java not found at {}", p.display());
        }
        (p, None)
    };
    if let Some(p) = &plan {
        jobs.extend(p.jobs.iter().cloned());
    }

    timings.mark("java runtime");

    let cache_path = store.dir("cache").join("files.json");
    let audit_path = cache_path.clone();
    let (missing, mut cache) = tokio::task::spawn_blocking(move || {
        let mut seen = HashSet::new();
        let unique: Vec<Job> = jobs.into_iter().filter(|j| seen.insert(j.path.clone())).collect();
        let mut cache = FileCache::load(&audit_path);
        let missing = cache.audit(unique);
        (missing, cache)
    })
    .await
    .map_err(net::join_err)?;
    timings.mark("file audit");

    if !missing.is_empty() {
        let fetched: Vec<PathBuf> = missing.iter().map(|j| j.path.clone()).collect();
        let tracker = Tracker::new("download", missing.iter().map(|j| j.size).sum(), emit);
        net::fetch_all(c, missing, &tracker).await?;
        cache.record(&fetched);
    }
    if let Some(p) = plan {
        p.finish().await?;
    }
    tokio::task::spawn_blocking(move || cache.save(&cache_path))
        .await
        .map_err(net::join_err)??;
    timings.mark("download");

    if let Some(of) = &inst.options.optifine {
        match inst.loader {
            Loader::Optifine => loaders::optifine(c, store, of, &inst.mc_version, &java_bin, &jar, &mut resolved).await?,
            Loader::Forge => {
                let mods = store.instance_dir(&inst.id).join("mods");
                fs::create_dir_all(&mods).await?;
                fs::copy(of, mods.join("OptiFine.jar")).await?;
            }
            _ => {}
        }
    } else if inst.loader == Loader::Optifine {
        bail!("choose the OptiFine .jar in the instance settings");
    }

    unpack_natives(store, &resolved, &inst.mc_version).await?;
    timings.mark("natives");
    Ok(Prepared { resolved, java: java_bin, client_jar: jar, log_arg })
}

fn pin(store: &Store, id: &str, version: &str) -> Result<()> {
    store.update(|d| {
        if let Some(i) = d.instances.iter_mut().find(|i| i.id == id) {
            i.loader_version = Some(version.to_string());
        }
        Ok(())
    })
}

async fn unpack_natives(store: &Store, resolved: &Resolved, mc: &str) -> Result<()> {
    let old = mojang::generation(mc) < 19;
    let todo: Vec<(PathBuf, Vec<String>)> = resolved
        .natives
        .iter()
        .filter(|n| n.legacy || old)
        .map(|n| (store.dir("libraries").join(&n.lib.rel), n.exclude.clone()))
        .collect();
    if todo.is_empty() {
        return Ok(());
    }
    let dest = store.dir("versions").join(&resolved.id).join("natives");
    tokio::task::spawn_blocking(move || natives::extract_all(&todo, &dest))
        .await
        .map_err(net::join_err)?
}
