use serde::Deserialize;
use tokio::fs;

use crate::{
    error::{bail, Result},
    mojang::VersionJson,
    net,
    store::Store,
};

const META: &str = "https://meta.fabricmc.net/v2/versions/loader";

#[derive(Deserialize)]
struct LoaderInfo {
    version: String,
    stable: bool,
}

#[derive(Deserialize)]
struct Entry {
    loader: LoaderInfo,
}

pub async fn latest_loader(c: &reqwest::Client, mc: &str) -> Result<String> {
    let list: Vec<Entry> = net::get_json(c, &format!("{META}/{mc}")).await?;
    match list.into_iter().find(|e| e.loader.stable) {
        Some(e) => Ok(e.loader.version),
        None => bail!("Fabric does not support Minecraft {mc} yet"),
    }
}

pub async fn profile(c: &reqwest::Client, store: &Store, mc: &str, loader: &str) -> Result<VersionJson> {
    let id = format!("fabric-loader-{loader}-{mc}");
    let dir = store.dir("versions").join(&id);
    let path = dir.join(format!("{id}.json"));
    if let Ok(bytes) = fs::read(&path).await {
        if let Ok(v) = serde_json::from_slice(&bytes) {
            return Ok(v);
        }
    }
    let bytes = net::get_bytes(c, &format!("{META}/{mc}/{loader}/profile/json")).await?;
    let parsed: VersionJson = serde_json::from_slice(&bytes)?;
    fs::create_dir_all(&dir).await?;
    fs::write(&path, &bytes).await?;
    Ok(parsed)
}
