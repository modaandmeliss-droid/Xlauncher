use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use futures_util::future::try_join_all;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio::{fs, sync::Mutex};

use crate::{
    error::{bail, Result},
    net::{self, Emitter, Job, Tracker},
};

const API: &str = "https://api.modrinth.com/v2";
pub const OPTIMIZATION_PACK: [&str; 7] =
    ["fabric-api", "sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "modernfix"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Mod,
    Shader,
    ResourcePack,
}

impl Kind {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "mod" => Kind::Mod,
            "shader" => Kind::Shader,
            "resourcepack" => Kind::ResourcePack,
            other => bail!("unknown project type {other}"),
        })
    }

    pub fn project_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Shader => "shader",
            Kind::ResourcePack => "resourcepack",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Shader => "shaderpacks",
            Kind::ResourcePack => "resourcepacks",
        }
    }
}

async fn api<T: DeserializeOwned>(c: &reqwest::Client, path: &str, query: &[(&str, String)]) -> Result<T> {
    net::retry(|| async {
        let resp = c
            .get(format!("{API}{path}"))
            .query(query)
            .timeout(Duration::from_secs(12))
            .send()
            .await?
            .error_for_status()?;
        Ok(serde_json::from_slice(&resp.bytes().await?)?)
    })
    .await
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    pub categories: Vec<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    pub total_hits: u64,
}

pub async fn search(
    c: &reqwest::Client,
    kind: Kind,
    query: &str,
    sort: &str,
    offset: u32,
    mc: &str,
    loader: &str,
) -> Result<SearchResult> {
    let mut facets = format!("[[\"project_type:{}\"],[\"versions:{mc}\"]", kind.project_type());
    if kind == Kind::Mod {
        facets.push_str(&format!(",[\"categories:{loader}\"]"));
    }
    facets.push(']');
    let sort = match sort {
        "downloads" | "follows" | "newest" | "updated" => sort,
        _ => "relevance",
    };
    api(
        c,
        "/search",
        &[
            ("query", query.trim().to_string()),
            ("facets", facets),
            ("index", sort.to_string()),
            ("limit", "20".into()),
            ("offset", offset.to_string()),
        ],
    )
    .await
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Entry {
    pub file: String,
    pub title: String,
}

type Meta = HashMap<String, HashMap<String, Entry>>;

async fn read_meta(inst_dir: &Path) -> Meta {
    match fs::read(inst_dir.join("x-installed.json")).await {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
        Err(_) => Meta::default(),
    }
}

async fn write_meta(inst_dir: &Path, meta: &Meta) -> Result<()> {
    let tmp = inst_dir.join("x-installed.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(meta)?).await?;
    fs::rename(&tmp, inst_dir.join("x-installed.json")).await?;
    Ok(())
}

#[derive(Deserialize)]
struct Hashes {
    sha1: Option<String>,
}

#[derive(Deserialize)]
struct VFile {
    url: String,
    filename: String,
    primary: bool,
    size: u64,
    hashes: Hashes,
}

#[derive(Deserialize)]
struct Dep {
    project_id: Option<String>,
    dependency_type: String,
}

#[derive(Deserialize)]
struct Version {
    project_id: String,
    version_type: String,
    files: Vec<VFile>,
    dependencies: Vec<Dep>,
}

pub struct Ctx<'a> {
    pub c: &'a reqwest::Client,
    pub dir: PathBuf,
    pub mc: &'a str,
    pub loader: &'static str,
    pub lock: &'a Mutex<()>,
    pub emit: &'a Emitter,
}

async fn compatible<T: DeserializeOwned>(ctx: &Ctx<'_>, kind: Kind, project: &str) -> Result<Vec<T>> {
    let mut q = vec![("game_versions", format!("[\"{}\"]", ctx.mc))];
    if kind == Kind::Mod {
        q.push(("loaders", format!("[\"{}\"]", ctx.loader)));
    }
    api(ctx.c, &format!("/project/{project}/version"), &q).await
}

async fn pick_version(ctx: &Ctx<'_>, kind: Kind, project: &str) -> Result<Version> {
    let mut versions: Vec<Version> = compatible(ctx, kind, project).await?;
    if versions.is_empty() {
        bail!("{project} has no build for Minecraft {}", ctx.mc);
    }
    let at = versions.iter().position(|v| v.version_type == "release").unwrap_or(0);
    Ok(versions.swap_remove(at))
}

pub async fn install(ctx: &Ctx<'_>, kind: Kind, project: &str, title: Option<&str>) -> Result<Vec<String>> {
    let target = ctx.dir.join(kind.dir());
    fs::create_dir_all(&target).await?;

    let mut queue = VecDeque::from([(project.to_string(), title.map(str::to_string), true)]);
    let mut seen = HashSet::new();
    let mut installed = Vec::new();

    while let Some((id, name, top)) = queue.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let version = pick_version(ctx, kind, &id).await?;
        let Some(file) = version.files.iter().find(|f| f.primary).or(version.files.first()) else {
            if top {
                bail!("{id} has no downloadable file");
            }
            continue;
        };

        let job = Job {
            url: file.url.clone(),
            path: target.join(safe_name(&file.filename)?),
            sha1: file.hashes.sha1.clone(),
            size: file.size,
            executable: false,
        };
        if !job.is_present() {
            let tracker = Tracker::new("mods", file.size, ctx.emit);
            net::download_one(ctx.c, &job, &tracker).await?;
        }

        {
            let _guard = ctx.lock.lock().await;
            let mut meta = read_meta(&ctx.dir).await;
            let slot = meta.entry(kind.dir().to_string()).or_default();
            if let Some(old) = slot.get(&version.project_id) {
                if old.file != file.filename {
                    let _ = fs::remove_file(target.join(&old.file)).await;
                    let _ = fs::remove_file(target.join(format!("{}.disabled", old.file))).await;
                }
            }
            let title = name.unwrap_or_else(|| id.clone());
            slot.insert(version.project_id.clone(), Entry { file: file.filename.clone(), title });
            write_meta(&ctx.dir, &meta).await?;
        }
        installed.push(version.project_id.clone());

        if kind == Kind::Mod {
            let known: HashSet<String> = read_meta(&ctx.dir)
                .await
                .remove(kind.dir())
                .map(|m| m.into_keys().collect())
                .unwrap_or_default();
            for dep in version.dependencies.iter().filter(|d| d.dependency_type == "required") {
                if let Some(pid) = &dep.project_id {
                    if !known.contains(pid) {
                        queue.push_back((pid.clone(), None, false));
                    }
                }
            }
        }
    }
    Ok(installed)
}

#[derive(Serialize)]
pub struct PackStatus {
    pub available: usize,
    pub missing: Vec<&'static str>,
    pub unavailable: Vec<&'static str>,
}

pub async fn pack_status(ctx: &Ctx<'_>) -> Result<PackStatus> {
    let query = [("ids", serde_json::to_string(&OPTIMIZATION_PACK)?)];
    let projects: Vec<Project> = api(ctx.c, "/projects", &query).await?;
    let installed: HashSet<String> =
        list_installed(&ctx.dir, Kind::Mod).await?.into_iter().filter_map(|m| m.project_id).collect();
    let absent = OPTIMIZATION_PACK
        .into_iter()
        .filter(|slug| !projects.iter().any(|p| p.slug == *slug && installed.contains(&p.id)));
    let checked = try_join_all(absent.map(|slug| async move {
        let builds: Vec<serde::de::IgnoredAny> = compatible(ctx, Kind::Mod, slug).await?;
        Result::Ok((slug, !builds.is_empty()))
    }))
    .await?;
    let (missing, unavailable): (Vec<_>, Vec<_>) = checked.into_iter().partition(|(_, built)| *built);
    Ok(PackStatus {
        available: OPTIMIZATION_PACK.len() - unavailable.len(),
        missing: missing.into_iter().map(|(slug, _)| slug).collect(),
        unavailable: unavailable.into_iter().map(|(slug, _)| slug).collect(),
    })
}

pub async fn install_pack(ctx: &Ctx<'_>) -> Result<Vec<String>> {
    let status = pack_status(ctx).await?;
    let mut skipped: Vec<String> =
        status.unavailable.iter().map(|slug| format!("{slug}: has no build for Minecraft {}", ctx.mc)).collect();
    let mut failed = 0;
    for slug in &status.missing {
        if let Err(e) = install(ctx, Kind::Mod, slug, Some(slug)).await {
            failed += 1;
            skipped.push(format!("{slug}: {e}"));
        }
    }
    if failed > 0 && failed == status.missing.len() {
        bail!("could not install the optimization pack: {}", skipped.join("; "));
    }
    Ok(skipped)
}

#[derive(Deserialize, Serialize)]
pub struct Shot {
    url: String,
    title: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Details {
    id: String,
    slug: String,
    title: String,
    description: String,
    body: String,
    icon_url: Option<String>,
    downloads: u64,
    followers: u64,
    categories: Vec<String>,
    gallery: Vec<Shot>,
    source_url: Option<String>,
    issues_url: Option<String>,
    wiki_url: Option<String>,
    discord_url: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Release {
    id: String,
    version_number: String,
    version_type: String,
    date_published: String,
    downloads: u64,
}

#[derive(Serialize)]
pub struct ProjectPage {
    project: Details,
    versions: Vec<Release>,
}

pub async fn project_page(ctx: &Ctx<'_>, kind: Kind, id: &str) -> Result<ProjectPage> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        bail!("bad project id");
    }
    let path = format!("/project/{id}");
    let (project, versions) = tokio::try_join!(api(ctx.c, &path, &[]), compatible(ctx, kind, id))?;
    Ok(ProjectPage { project, versions })
}

#[derive(Serialize)]
pub struct Installed {
    pub file: String,
    pub enabled: bool,
    pub project_id: Option<String>,
    pub title: String,
    pub icon: Option<String>,
    pub update: bool,
}

pub async fn list_installed(inst_dir: &Path, kind: Kind) -> Result<Vec<Installed>> {
    let meta = read_meta(inst_dir).await;
    let by_file: HashMap<&str, (&String, &Entry)> = meta
        .get(kind.dir())
        .map(|m| m.iter().map(|(id, e)| (e.file.as_str(), (id, e))).collect())
        .unwrap_or_default();

    let mut out = Vec::new();
    let Ok(mut rd) = fs::read_dir(inst_dir.join(kind.dir())).await else { return Ok(out) };
    while let Some(entry) = rd.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (base, enabled) = match name.strip_suffix(".disabled") {
            Some(b) => (b.to_string(), false),
            None => (name.clone(), true),
        };
        if !entry.file_type().await?.is_file() || name.ends_with(".part") {
            continue;
        }
        let known = by_file.get(base.as_str());
        out.push(Installed {
            title: known.map_or_else(|| base.trim_end_matches(".jar").to_string(), |(_, e)| e.title.clone()),
            project_id: known.map(|(id, _)| (*id).clone()),
            file: name,
            enabled,
            icon: None,
            update: false,
        });
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(out)
}

#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
struct Cache {
    files: HashMap<String, (u64, u64, String)>,
    hashes: HashMap<String, String>,
    titles: HashMap<String, String>,
}

#[derive(Deserialize)]
struct Project {
    id: String,
    slug: String,
    title: String,
    icon_url: Option<String>,
}

async fn post<T: DeserializeOwned>(c: &reqwest::Client, path: &str, body: serde_json::Value) -> Result<T> {
    let resp = c
        .post(format!("{API}{path}"))
        .header("content-type", "application/json")
        .body(serde_json::to_vec(&body)?)
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?;
    Ok(serde_json::from_slice(&resp.bytes().await?)?)
}

async fn fingerprint(path: &Path, key: &str, cache: &mut Cache) -> Option<String> {
    let meta = fs::metadata(path).await.ok()?;
    let stamp = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    if let Some((len, at, hash)) = cache.files.get(key) {
        if (*len, *at) == (meta.len(), stamp) {
            return Some(hash.clone());
        }
    }
    let hash = format!("{:x}", Sha1::digest(fs::read(path).await.ok()?));
    cache.files.insert(key.to_string(), (meta.len(), stamp, hash.clone()));
    Some(hash)
}

pub async fn enrich(ctx: &Ctx<'_>, kind: Kind, icons: &Path) -> Result<Vec<Installed>> {
    let mut list = list_installed(&ctx.dir, kind).await?;
    let store = ctx.dir.join("x-cache.json");
    let mut cache: Cache = fs::read(&store).await.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut hashes = Vec::with_capacity(list.len());
    for item in &list {
        let path = ctx.dir.join(kind.dir()).join(&item.file);
        hashes.push(fingerprint(&path, &format!("{}/{}", kind.dir(), item.file), &mut cache).await);
    }
    let all: Vec<&String> = hashes.iter().flatten().collect();
    if all.is_empty() {
        return Ok(list);
    }

    let unknown: Vec<_> = all.iter().filter(|h| !cache.hashes.contains_key(**h)).collect();
    if !unknown.is_empty() {
        let body = serde_json::json!({ "hashes": unknown, "algorithm": "sha1" });
        if let Ok(found) = post::<HashMap<String, Version>>(ctx.c, "/version_files", body).await {
            cache.hashes.extend(found.into_iter().map(|(h, v)| (h, v.project_id)));
        }
    }

    fs::create_dir_all(icons).await?;
    let missing: Vec<&String> = all
        .iter()
        .filter_map(|h| cache.hashes.get(*h))
        .filter(|id| !cache.titles.contains_key(*id))
        .collect();
    if !missing.is_empty() {
        let query = [("ids", serde_json::to_string(&missing)?)];
        if let Ok(projects) = api::<Vec<Project>>(ctx.c, "/projects", &query).await {
            for p in projects {
                if let Some(url) = &p.icon_url {
                    if let Ok(bytes) = net::get_bytes(ctx.c, url).await {
                        fs::write(icons.join(&p.id), bytes).await?;
                    }
                }
                cache.titles.insert(p.id, p.title);
            }
        }
    }

    let loaders: &[&str] = match kind {
        Kind::Mod => std::slice::from_ref(&ctx.loader),
        Kind::Shader => &["iris", "optifine"],
        Kind::ResourcePack => &["minecraft"],
    };
    let body = serde_json::json!({ "hashes": all, "algorithm": "sha1", "loaders": loaders, "game_versions": [ctx.mc] });
    let latest = post::<HashMap<String, Version>>(ctx.c, "/version_files/update", body).await.unwrap_or_default();

    let guard = ctx.lock.lock().await;
    let mut meta = read_meta(&ctx.dir).await;
    for (item, hash) in list.iter_mut().zip(&hashes) {
        let Some(hash) = hash else { continue };
        let Some(id) = cache.hashes.get(hash) else { continue };
        item.project_id = Some(id.clone());
        if let Some(title) = cache.titles.get(id) {
            item.title = title.clone();
        }
        if let Ok(bytes) = fs::read(icons.join(id)).await {
            item.icon = Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)));
        }
        item.update = latest
            .get(hash)
            .is_some_and(|v| !v.files.iter().any(|f| f.hashes.sha1.as_ref() == Some(hash)));
        let file = item.file.trim_end_matches(".disabled").to_string();
        meta.entry(kind.dir().to_string()).or_default().insert(id.clone(), Entry { file, title: item.title.clone() });
    }
    write_meta(&ctx.dir, &meta).await?;
    drop(guard);
    fs::write(store, serde_json::to_vec(&cache)?).await?;
    Ok(list)
}

fn safe_name(file: &str) -> Result<&str> {
    if file.is_empty() || file.contains(['/', '\\', ':']) || file == ".." || file == "." {
        bail!("bad file name");
    }
    Ok(file)
}

pub async fn toggle(inst_dir: &Path, kind: Kind, file: &str) -> Result<()> {
    let dir = inst_dir.join(kind.dir());
    let from = dir.join(safe_name(file)?);
    let to = match file.strip_suffix(".disabled") {
        Some(base) => dir.join(base),
        None => dir.join(format!("{file}.disabled")),
    };
    if fs::try_exists(&to).await? {
        bail!("a file with this name already exists");
    }
    fs::rename(from, to).await?;
    Ok(())
}

pub async fn remove(inst_dir: &Path, kind: Kind, file: &str, lock: &Mutex<()>) -> Result<()> {
    fs::remove_file(inst_dir.join(kind.dir()).join(safe_name(file)?)).await?;
    let base = file.strip_suffix(".disabled").unwrap_or(file);
    let _guard = lock.lock().await;
    let mut meta = read_meta(inst_dir).await;
    if let Some(slot) = meta.get_mut(kind.dir()) {
        slot.retain(|_, e| e.file != base);
    }
    write_meta(inst_dir, &meta).await
}
