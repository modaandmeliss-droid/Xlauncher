use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::net::Job;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: u64,
}

impl Stamp {
    fn of(meta: &fs::Metadata) -> Option<Self> {
        let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_micros();
        Some(Self { len: meta.len(), modified: u64::try_from(modified).ok()? })
    }
}

enum Verdict {
    Trusted,
    Learned(String, Stamp),
    Broken(Job),
}

#[derive(Default, Serialize, Deserialize)]
pub struct FileCache {
    entries: HashMap<String, Stamp>,
    #[serde(skip)]
    dirty: bool,
}

fn key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn sha1_of(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

impl FileCache {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(&tmp, path)?;
        self.dirty = false;
        Ok(())
    }

    fn judge(&self, job: Job) -> Verdict {
        let Ok(meta) = fs::metadata(&job.path) else { return Verdict::Broken(job) };
        if !meta.is_file() || (job.size != 0 && meta.len() != job.size) {
            return Verdict::Broken(job);
        }
        let stamp = Stamp::of(&meta);
        let name = key(&job.path);
        if stamp.is_some() && self.entries.get(&name) == stamp.as_ref() {
            return Verdict::Trusted;
        }
        if let Some(expected) = &job.sha1 {
            match sha1_of(&job.path) {
                Ok(got) if got.eq_ignore_ascii_case(expected) => {}
                _ => return Verdict::Broken(job),
            }
        }
        match stamp {
            Some(s) => Verdict::Learned(name, s),
            None => Verdict::Trusted,
        }
    }

    pub fn audit(&mut self, jobs: Vec<Job>) -> Vec<Job> {
        let shared = &*self;
        let verdicts: Vec<Verdict> = jobs.into_par_iter().map(|job| shared.judge(job)).collect();
        let mut missing = Vec::new();
        for verdict in verdicts {
            match verdict {
                Verdict::Trusted => {}
                Verdict::Learned(name, stamp) => {
                    self.entries.insert(name, stamp);
                    self.dirty = true;
                }
                Verdict::Broken(job) => {
                    if self.entries.remove(&key(&job.path)).is_some() {
                        self.dirty = true;
                    }
                    missing.push(job);
                }
            }
        }
        missing
    }

    pub fn record(&mut self, paths: &[PathBuf]) {
        let stamps: Vec<(String, Stamp)> = paths
            .par_iter()
            .filter_map(|p| fs::metadata(p).ok().and_then(|m| Stamp::of(&m)).map(|s| (key(p), s)))
            .collect();
        if !stamps.is_empty() {
            self.dirty = true;
        }
        self.entries.extend(stamps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(path: &Path, body: &[u8]) -> Job {
        Job {
            url: String::new(),
            path: path.to_path_buf(),
            sha1: Some(format!("{:x}", Sha1::digest(body))),
            size: body.len() as u64,
            executable: false,
        }
    }

    #[test]
    fn hashes_once_then_trusts_metadata_and_catches_tampering() {
        let dir = std::env::temp_dir().join(format!("xlauncher-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.bin");
        fs::write(&file, b"hello").unwrap();
        let store = dir.join("files.json");

        let mut cache = FileCache::load(&store);
        assert!(cache.audit(vec![job(&file, b"hello")]).is_empty());
        assert_eq!(cache.entries.len(), 1);
        cache.save(&store).unwrap();

        let mut cache = FileCache::load(&store);
        assert!(cache.audit(vec![job(&file, b"hello")]).is_empty());
        assert!(!cache.dirty);

        fs::write(&file, b"HELLO").unwrap();
        let mut cache = FileCache::load(&store);
        assert_eq!(cache.audit(vec![job(&file, b"hello")]).len(), 1);
        assert!(cache.entries.is_empty());

        let ghost = dir.join("ghost.bin");
        assert_eq!(cache.audit(vec![job(&ghost, b"x")]).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
