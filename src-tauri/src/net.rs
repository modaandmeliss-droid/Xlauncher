use std::{
    future::Future,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use futures_util::{stream, StreamExt, TryStreamExt};
use serde::{de::DeserializeOwned, Serialize};
use sha1::{Digest, Sha1};
use tokio::{fs, io::AsyncWriteExt};

use crate::error::{bail, Error, Result};

const UA: &str = concat!("xlauncher/xlauncher/", env!("CARGO_PKG_VERSION"));
const PARALLEL: usize = 32;
const BUFFERED_LIMIT: u64 = 1024 * 1024;
const ATTEMPTS: u32 = 3;

pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(PARALLEL)
        .pool_idle_timeout(Duration::from_secs(30))
        .http2_keep_alive_interval(Duration::from_secs(15))
        .http2_keep_alive_timeout(Duration::from_secs(10))
        .http2_keep_alive_while_idle(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || attempt.url().scheme() != "https" {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .tcp_nodelay(true)
        .read_timeout(Duration::from_secs(30))
        .build()?)
}

#[derive(Clone, Serialize)]
pub struct Progress {
    pub stage: &'static str,
    pub done: u64,
    pub total: u64,
}

pub type Emitter = Arc<dyn Fn(Progress) + Send + Sync>;

pub struct Tracker {
    stage: &'static str,
    total: u64,
    done: AtomicU64,
    last: AtomicU64,
    emit: Emitter,
}

impl Tracker {
    pub fn new(stage: &'static str, total: u64, emit: &Emitter) -> Self {
        emit(Progress { stage, done: 0, total });
        Self { stage, total, done: AtomicU64::new(0), last: AtomicU64::new(0), emit: emit.clone() }
    }

    fn add(&self, n: u64) {
        let done = (self.done.fetch_add(n, Ordering::Relaxed) + n).min(self.total);
        let permille = if self.total == 0 { 0 } else { done * 1000 / self.total };
        if self.last.swap(permille, Ordering::Relaxed) != permille {
            (self.emit)(Progress { stage: self.stage, done, total: self.total });
        }
    }

    fn undo(&self, n: u64) {
        self.done.fetch_sub(n, Ordering::Relaxed);
    }
}

#[derive(Clone)]
pub struct Job {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: u64,
    pub executable: bool,
}

impl Job {
    pub fn is_present(&self) -> bool {
        std::fs::metadata(&self.path)
            .map(|m| m.is_file() && (self.size == 0 || m.len() == self.size))
            .unwrap_or(false)
    }
}

pub fn safe_rel(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.contains([':', '\\'])
        && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)))
}

pub async fn retry<T, F, Fut>(mut f: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let mut attempt = 0;
    loop {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) if attempt + 1 >= ATTEMPTS => return Err(e),
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
            }
        }
    }
}

pub async fn get_bytes(c: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    retry(|| async {
        let resp = c.get(url).send().await?.error_for_status()?;
        Ok(resp.bytes().await?.to_vec())
    })
    .await
}

pub async fn get_json<T: DeserializeOwned>(c: &reqwest::Client, url: &str) -> Result<T> {
    Ok(serde_json::from_slice(&get_bytes(c, url).await?)?)
}

fn verify(expected: Option<&String>, actual: String, url: &str) -> Result<()> {
    match expected {
        Some(want) if !actual.eq_ignore_ascii_case(want) => bail!("checksum mismatch for {url}"),
        _ => Ok(()),
    }
}

async fn download_once(c: &reqwest::Client, job: &Job, part: &PathBuf, t: &Tracker, counted: &mut u64) -> Result<()> {
    if !job.url.starts_with("https://") {
        bail!("refusing a download over an insecure connection: {}", job.url);
    }
    let resp = c.get(&job.url).send().await?.error_for_status()?;
    if job.size != 0 && job.size <= BUFFERED_LIMIT {
        let bytes = resp.bytes().await?;
        *counted += bytes.len() as u64;
        t.add(bytes.len() as u64);
        if job.sha1.is_some() {
            verify(job.sha1.as_ref(), format!("{:x}", Sha1::digest(&bytes)), &job.url)?;
        }
        fs::write(part, &bytes).await?;
        return Ok(());
    }
    let mut file = fs::File::create(part).await?;
    let mut hasher = job.sha1.as_ref().map(|_| Sha1::new());
    let mut body = resp.bytes_stream();
    while let Some(chunk) = body.try_next().await? {
        if let Some(h) = hasher.as_mut() {
            h.update(&chunk);
        }
        file.write_all(&chunk).await?;
        *counted += chunk.len() as u64;
        t.add(chunk.len() as u64);
    }
    file.flush().await?;
    if let Some(h) = hasher {
        verify(job.sha1.as_ref(), format!("{:x}", h.finalize()), &job.url)?;
    }
    Ok(())
}

pub async fn download_one(c: &reqwest::Client, job: &Job, t: &Tracker) -> Result<()> {
    if let Some(dir) = job.path.parent() {
        fs::create_dir_all(dir).await?;
    }
    static PARTS: AtomicU64 = AtomicU64::new(0);
    let mut part_name = job.path.file_name().unwrap_or_default().to_os_string();
    part_name.push(format!(".{}.part", PARTS.fetch_add(1, Ordering::Relaxed)));
    let part = job.path.with_file_name(part_name);

    let mut attempt = 0;
    loop {
        let mut counted = 0;
        match download_once(c, job, &part, t, &mut counted).await {
            Ok(()) => break,
            Err(e) => {
                t.undo(counted);
                attempt += 1;
                if attempt >= ATTEMPTS {
                    let _ = fs::remove_file(&part).await;
                    return Err(e);
                }
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
            }
        }
    }
    fs::rename(&part, &job.path).await?;
    #[cfg(unix)]
    if job.executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&job.path, std::fs::Permissions::from_mode(0o755)).await?;
    }
    Ok(())
}

pub async fn fetch_all(c: &reqwest::Client, jobs: Vec<Job>, t: &Tracker) -> Result<()> {
    stream::iter(jobs)
        .map(move |job| async move { download_one(c, &job, t).await })
        .buffer_unordered(PARALLEL)
        .try_collect::<Vec<()>>()
        .await
        .map(|_| ())
}

pub fn join_err(e: tokio::task::JoinError) -> Error {
    Error::Msg(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::safe_rel;

    #[test]
    fn relative_paths_cannot_escape_their_folder() {
        assert!(safe_rel("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"));
        assert!(safe_rel("bin/java.exe"));
        assert!(!safe_rel(""));
        assert!(!safe_rel("../evil.jar"));
        assert!(!safe_rel("a/../../evil.jar"));
        assert!(!safe_rel("/etc/passwd"));
        assert!(!safe_rel("C:evil.jar"));
        assert!(!safe_rel("a\\b.jar"));
    }
}
