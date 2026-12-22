use std::{path::PathBuf, time::SystemTime};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use sha1::{Digest, Sha1};
use tokio::fs;

use crate::{
    error::{bail, Result},
    skin,
    store::Store,
};

pub const LIMIT: u64 = 8 * 1024 * 1024;
const CAPE_SIZES: [(u32, u32); 5] = [(64, 32), (128, 64), (256, 128), (512, 256), (1024, 512)];

#[derive(Clone, Copy)]
pub enum Texture {
    Skin,
    Cape,
}

impl Texture {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "skin" => Texture::Skin,
            "cape" => Texture::Cape,
            _ => bail!("unknown texture type"),
        })
    }

    fn folder(self) -> &'static str {
        match self {
            Texture::Skin => "skin",
            Texture::Cape => "cape",
        }
    }

    fn check(self, bytes: &[u8]) -> Result<()> {
        match self {
            Texture::Skin => skin::check_png(bytes),
            Texture::Cape => check_cape(bytes),
        }
    }
}

fn check_cape(bytes: &[u8]) -> Result<()> {
    if bytes.len() < 24 || bytes[..8] != *b"\x89PNG\r\n\x1a\n" {
        bail!("the file is not a PNG image");
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if !CAPE_SIZES.contains(&(width, height)) {
        bail!("a cape must be 64x32, 128x64, 256x128, 512x256 or 1024x512 pixels");
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Item {
    id: String,
    image: String,
    active: bool,
}

fn active_path(store: &Store, kind: Texture, uuid: &str) -> PathBuf {
    let prefix = match kind {
        Texture::Skin => "custom",
        Texture::Cape => "cape",
    };
    store.dir("skins").join(format!("{prefix}-{uuid}.png"))
}

fn library(store: &Store, kind: Texture) -> PathBuf {
    store.dir("skins").join("library").join(kind.folder())
}

fn item_path(store: &Store, kind: Texture, id: &str) -> Result<PathBuf> {
    if id.len() != 40 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("bad texture id");
    }
    Ok(library(store, kind).join(format!("{id}.png")))
}

fn id_of(bytes: &[u8]) -> String {
    format!("{:x}", Sha1::digest(bytes))
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

async fn keep(store: &Store, kind: Texture, bytes: &[u8]) -> Result<String> {
    let id = id_of(bytes);
    fs::create_dir_all(library(store, kind)).await?;
    fs::write(item_path(store, kind, &id)?, bytes).await?;
    Ok(id)
}

pub async fn add(store: &Store, kind: Texture, uuid: &str, bytes: &[u8]) -> Result<()> {
    kind.check(bytes)?;
    if let Ok(old) = fs::read(active_path(store, kind, uuid)).await {
        keep(store, kind, &old).await?;
    }
    keep(store, kind, bytes).await?;
    fs::write(active_path(store, kind, uuid), bytes).await?;
    Ok(())
}

pub async fn list(store: &Store, kind: Texture, uuid: &str) -> Result<Vec<Item>> {
    let current = match fs::read(active_path(store, kind, uuid)).await {
        Ok(bytes) => Some(keep(store, kind, &bytes).await?),
        Err(_) => None,
    };
    let mut found: Vec<(SystemTime, Item)> = Vec::new();
    let Ok(mut rd) = fs::read_dir(library(store, kind)).await else { return Ok(Vec::new()) };
    while let Some(entry) = rd.next_entry().await? {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
        let meta = entry.metadata().await?;
        if item_path(store, kind, &id).is_err() || meta.len() > LIMIT {
            continue;
        }
        let bytes = fs::read(&path).await?;
        let active = current.as_deref() == Some(id.as_str());
        let added = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        found.push((added, Item { id, image: data_url(&bytes), active }));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    Ok(found.into_iter().map(|(_, item)| item).collect())
}

pub async fn select(store: &Store, kind: Texture, uuid: &str, id: Option<&str>) -> Result<()> {
    let target = active_path(store, kind, uuid);
    if let Ok(old) = fs::read(&target).await {
        keep(store, kind, &old).await?;
    }
    match id {
        Some(id) => {
            fs::copy(item_path(store, kind, id)?, target).await?;
        }
        None => {
            let _ = fs::remove_file(target).await;
        }
    }
    Ok(())
}

pub async fn remove(store: &Store, kind: Texture, uuid: &str, id: &str) -> Result<()> {
    let path = item_path(store, kind, id)?;
    let target = active_path(store, kind, uuid);
    if fs::read(&target).await.is_ok_and(|bytes| id_of(&bytes) == id) {
        fs::remove_file(target).await?;
    }
    fs::remove_file(path).await?;
    Ok(())
}

pub async fn active_bytes(store: &Store, kind: Texture, uuid: &str) -> Option<Vec<u8>> {
    fs::read(active_path(store, kind, uuid)).await.ok()
}

pub async fn active_cape(store: &Store, uuid: &str) -> Option<String> {
    fs::read(active_path(store, Texture::Cape, uuid)).await.ok().map(|b| data_url(&b))
}

pub async fn rename(store: &Store, from: &str, to: &str) {
    if from != to {
        for kind in [Texture::Skin, Texture::Cape] {
            let _ = fs::rename(active_path(store, kind, from), active_path(store, kind, to)).await;
        }
    }
}
