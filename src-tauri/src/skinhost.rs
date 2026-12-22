use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use rsa::{
    pkcs1v15::SigningKey,
    pkcs8::{EncodePublicKey, LineEnding},
    signature::{SignatureEncoding, Signer},
    RsaPrivateKey,
};
use serde::Deserialize;
use serde_json::json;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::OnceCell,
    task::JoinHandle,
};

use crate::{
    error::{bail, Error, Result},
    net, skin,
    store::{Account, Store},
    wardrobe::{self, Texture},
};

const LATEST: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";

static KEY: OnceCell<RsaPrivateKey> = OnceCell::const_new();

#[derive(Deserialize)]
struct Checksums {
    sha256: String,
}

#[derive(Deserialize)]
struct Latest {
    download_url: String,
    checksums: Checksums,
}

pub struct Host {
    pub agent: String,
    task: JoinHandle<()>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Served {
    uuid: String,
    meta: Vec<u8>,
    profile: Vec<u8>,
    textures: Vec<(String, Vec<u8>)>,
}

async fn injector(c: &reqwest::Client, store: &Store) -> Result<PathBuf> {
    let dir = store.dir("authlib");
    let path = dir.join("authlib-injector.jar");
    if path.is_file() {
        return Ok(path);
    }
    let latest: Latest = net::get_json(c, LATEST).await?;
    if !latest.download_url.starts_with("https://") {
        bail!("refusing an insecure authlib-injector download");
    }
    let bytes = net::get_bytes(c, &latest.download_url).await?;
    if !format!("{:x}", Sha256::digest(&bytes)).eq_ignore_ascii_case(&latest.checksums.sha256) {
        bail!("checksum mismatch for authlib-injector");
    }
    fs::create_dir_all(&dir).await?;
    let part = dir.join("authlib-injector.jar.part");
    fs::write(&part, &bytes).await?;
    fs::rename(&part, &path).await?;
    Ok(path)
}

fn is_slim(bytes: &[u8]) -> bool {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let Ok(mut reader) = decoder.read_info() else { return false };
    let mut buf = vec![0; reader.output_buffer_size()];
    let Ok(info) = reader.next_frame(&mut buf) else { return false };
    if info.width != 64 || info.height != 64 {
        return false;
    }
    let channels = info.color_type.samples();
    (20..32).all(|y| (54..56).all(|x| buf[y * info.line_size + x * channels + channels - 1] == 0))
}

async fn key() -> Result<&'static RsaPrivateKey> {
    KEY.get_or_try_init(|| async {
        tokio::task::spawn_blocking(|| RsaPrivateKey::new(&mut rand::thread_rng(), 2048))
            .await
            .map_err(net::join_err)?
            .map_err(|e| Error::Msg(e.to_string()))
    })
    .await
}

pub async fn start(c: &reqwest::Client, store: &Store, account: &Account) -> Result<Option<Host>> {
    let custom = wardrobe::active_bytes(store, Texture::Skin, &account.uuid).await;
    let cape = wardrobe::active_bytes(store, Texture::Cape, &account.uuid).await;
    if custom.is_none() && cape.is_none() {
        return Ok(None);
    }
    let skin = match custom {
        Some(bytes) => Some(bytes),
        None => skin::bytes(c, store, &account.uuid, &account.name).await.ok().flatten(),
    };

    let jar = injector(c, store).await?;
    let private = key().await?;
    let public = private
        .to_public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|e| Error::Msg(e.to_string()))?;

    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let url = format!("http://127.0.0.1:{}", listener.local_addr()?.port());

    let mut textures = Vec::new();
    let mut links = serde_json::Map::new();
    for (kind, bytes) in [("SKIN", skin), ("CAPE", cape)] {
        if let Some(bytes) = bytes {
            let id = format!("{:x}", Sha256::digest(&bytes));
            let mut link = json!({ "url": format!("{url}/textures/{id}") });
            if kind == "SKIN" && is_slim(&bytes) {
                link["metadata"] = json!({ "model": "slim" });
            }
            links.insert(kind.into(), link);
            textures.push((id, bytes));
        }
    }

    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default();
    let value = STANDARD.encode(serde_json::to_vec(&json!({
        "timestamp": timestamp,
        "profileId": account.uuid,
        "profileName": account.name,
        "textures": links,
    }))?);
    let signature = STANDARD.encode(SigningKey::<Sha1>::new(private.clone()).sign(value.as_bytes()).to_bytes());

    let served = Arc::new(Served {
        uuid: account.uuid.clone(),
        meta: serde_json::to_vec(&json!({
            "meta": { "serverName": "XLauncher", "implementationName": "xlauncher", "implementationVersion": env!("CARGO_PKG_VERSION") },
            "skinDomains": ["127.0.0.1"],
            "signaturePublickey": public,
        }))?,
        profile: serde_json::to_vec(&json!({
            "id": account.uuid,
            "name": account.name,
            "properties": [{ "name": "textures", "value": value, "signature": signature }],
        }))?,
        textures,
    });

    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let served = served.clone();
            tokio::spawn(async move {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(10), answer(stream, &served)).await;
            });
        }
    });

    Ok(Some(Host { agent: format!("-javaagent:{}={url}", jar.to_string_lossy()), task }))
}

async fn answer(mut stream: TcpStream, served: &Served) -> std::io::Result<()> {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 8192 {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        request.extend_from_slice(&buf[..n]);
    }
    let text = String::from_utf8_lossy(&request);
    let mut line = text.split_whitespace();
    let method = line.next().unwrap_or_default();
    let path = line.next().unwrap_or_default().split('?').next().unwrap_or_default();

    let (status, kind, body): (&str, &str, &[u8]) = if method != "GET" {
        ("404 Not Found", "application/json", b"")
    } else if path == "/" {
        ("200 OK", "application/json", &served.meta)
    } else if let Some(uuid) = path.strip_prefix("/sessionserver/session/minecraft/profile/") {
        if uuid.replace('-', "") == served.uuid {
            ("200 OK", "application/json", &served.profile)
        } else {
            ("204 No Content", "application/json", b"")
        }
    } else if let Some((_, bytes)) = path
        .strip_prefix("/textures/")
        .and_then(|id| served.textures.iter().find(|(known, _)| known == id))
    {
        ("200 OK", "image/png", bytes)
    } else {
        ("404 Not Found", "application/json", b"")
    };

    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.shutdown().await
}
