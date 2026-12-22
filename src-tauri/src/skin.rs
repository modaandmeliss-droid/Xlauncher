use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Deserialize;
use tokio::fs;

use crate::{
    error::{bail, Result},
    net,
    store::Store,
};

const PNG_MAGIC: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const OFFICIAL_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
const MISS_TTL: Duration = Duration::from_secs(24 * 3600);

#[derive(Deserialize)]
struct Lookup {
    id: String,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Profile {
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Textures {
    textures: Skins,
}

#[derive(Deserialize)]
struct Skins {
    #[serde(rename = "SKIN")]
    skin: Option<Skin>,
}

#[derive(Deserialize)]
struct Skin {
    url: String,
}

fn custom_path(store: &Store, uuid: &str) -> PathBuf {
    store.dir("skins").join(format!("custom-{uuid}.png"))
}

fn official_path(store: &Store, name: &str) -> PathBuf {
    store.dir("skins").join(format!("official-{}.png", name.to_ascii_lowercase()))
}

fn miss_path(store: &Store, name: &str) -> PathBuf {
    store.dir("skins").join(format!("official-{}.none", name.to_ascii_lowercase()))
}

async fn younger_than(path: &PathBuf, ttl: Duration) -> bool {
    let Ok(meta) = fs::metadata(path).await else { return false };
    meta.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < ttl)
}

async fn fetch_official(c: &reqwest::Client, name: &str) -> Option<Vec<u8>> {
    let lookup: Lookup = net::get_json(c, &format!("https://api.mojang.com/users/profiles/minecraft/{name}")).await.ok()?;
    let profile: Profile =
        net::get_json(c, &format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", lookup.id)).await.ok()?;
    let raw = profile.properties.iter().find(|p| p.name == "textures")?;
    let decoded = STANDARD.decode(&raw.value).ok()?;
    let textures: Textures = serde_json::from_slice(&decoded).ok()?;
    let url = textures.textures.skin?.url;
    let bytes = net::get_bytes(c, &url).await.ok()?;
    check_png(&bytes).ok()?;
    Some(bytes)
}

pub fn check_png(bytes: &[u8]) -> Result<()> {
    if bytes.len() < 24 || bytes[..8] != PNG_MAGIC {
        bail!("the file is not a PNG image");
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != 64 || !(height == 64 || height == 32) {
        bail!("a skin must be 64x64 or 64x32 pixels");
    }
    Ok(())
}

pub async fn load(c: &reqwest::Client, store: &Store, uuid: &str, name: &str) -> Result<Option<String>> {
    let found = bytes(c, store, uuid, name).await?;
    Ok(found.map(|b| format!("data:image/png;base64,{}", STANDARD.encode(b))))
}

pub async fn bytes(c: &reqwest::Client, store: &Store, uuid: &str, name: &str) -> Result<Option<Vec<u8>>> {
    let cached = official_path(store, name);
    let bytes = if let Ok(own) = fs::read(custom_path(store, uuid)).await {
        Some(own)
    } else if younger_than(&cached, OFFICIAL_TTL).await {
        fs::read(&cached).await.ok()
    } else if younger_than(&miss_path(store, name), MISS_TTL).await {
        fs::read(&cached).await.ok()
    } else {
        fs::create_dir_all(store.dir("skins")).await?;
        match fetch_official(c, name).await {
            Some(fresh) => {
                fs::write(&cached, &fresh).await?;
                let _ = fs::remove_file(miss_path(store, name)).await;
                Some(fresh)
            }
            None => {
                fs::write(miss_path(store, name), b"").await?;
                fs::read(&cached).await.ok()
            }
        }
    };
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut v = PNG_MAGIC.to_vec();
        v.extend_from_slice(&[0, 0, 0, 13]);
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v
    }

    #[test]
    fn accepts_only_skin_sized_pngs() {
        assert!(check_png(&png_header(64, 64)).is_ok());
        assert!(check_png(&png_header(64, 32)).is_ok());
        assert!(check_png(&png_header(128, 128)).is_err());
        assert!(check_png(b"GIF89a-not-a-png-at-all-xxxxxxxx").is_err());
        assert!(check_png(&[]).is_err());
    }
}
