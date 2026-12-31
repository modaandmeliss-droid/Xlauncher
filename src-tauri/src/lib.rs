mod corners;
mod discord;
mod error;
mod fabric;
mod filecache;
mod install;
mod java;
mod launch;
mod logs;
mod loaders;
mod modrinth;
mod monitor;
mod mojang;
mod natives;
mod net;
mod skin;
mod skinhost;
mod store;
mod timings;
mod update;
mod wardrobe;
#[cfg(windows)]
mod window;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter as _, Manager, State, WindowEvent,
};
use std::path::{Path, PathBuf};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

use error::{bail, Result};
use modrinth::{Ctx, Kind};
use net::{Emitter, Progress};
use store::{Account, Instance, Loader, Options, Settings, Store};
use timings::Timings;

struct AppState {
    store: Store,
    http: reqwest::Client,
    active: Mutex<HashMap<String, Option<oneshot::Sender<()>>>>,
    meta_lock: tokio::sync::Mutex<()>,
    prepare_lock: tokio::sync::Mutex<Option<(String, install::Prepared)>>,
    searches: Mutex<HashMap<String, (Instant, modrinth::SearchResult)>>,
    total_ram_mb: u32,
    games: Mutex<HashMap<String, u32>>,
    monitor: Mutex<monitor::Monitor>,
    started: Mutex<HashMap<String, std::time::SystemTime>>,
}

const SEARCH_TTL: Duration = Duration::from_secs(600);
const SEARCH_CACHE_LIMIT: usize = 200;

impl AppState {
    fn cached_search(&self, key: &str) -> Option<modrinth::SearchResult> {
        let cache = self.searches.lock().unwrap_or_else(|e| e.into_inner());
        cache.get(key).filter(|(at, _)| at.elapsed() < SEARCH_TTL).map(|(_, hit)| hit.clone())
    }

    fn remember_search(&self, key: String, value: modrinth::SearchResult) {
        let mut cache = self.searches.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= SEARCH_CACHE_LIMIT {
            cache.retain(|_, (at, _)| at.elapsed() < SEARCH_TTL);
            if cache.len() >= SEARCH_CACHE_LIMIT {
                cache.clear();
            }
        }
        cache.insert(key, (Instant::now(), value));
    }

    fn active(&self) -> MutexGuard<'_, HashMap<String, Option<oneshot::Sender<()>>>> {
        self.active.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
struct InstanceDto {
    #[serde(flatten)]
    inst: Instance,
    ready: bool,
    java_major: u32,
}

#[derive(Serialize)]
struct StateDto {
    settings: Settings,
    accounts: Vec<Account>,
    selected_account: Option<String>,
    instances: Vec<InstanceDto>,
    selected_instance: Option<String>,
    total_ram_mb: u32,
    root: String,
}

#[derive(Serialize, Clone)]
struct LaunchState<'a> {
    instance: &'a str,
    state: &'a str,
}

#[derive(Serialize, Clone)]
struct GameExit {
    instance: String,
    code: Option<i32>,
}

fn java_hint(mc: &str) -> u32 {
    let patch = mc.split('.').nth(2).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    match mojang::generation(mc) {
        0..=16 => 8,
        17 => 16,
        18..=19 => 17,
        20 if patch < 5 => 17,
        20..=25 => 21,
        _ => 25,
    }
}

fn snapshot(s: &AppState) -> StateDto {
    let d = s.store.snapshot();
    let instances = d
        .instances
        .into_iter()
        .map(|inst| InstanceDto {
            ready: install::client_jar(&s.store, &inst.mc_version).is_file()
                && (matches!(inst.loader, Loader::Vanilla | Loader::Optifine) || inst.loader_version.is_some()),
            java_major: java_hint(&inst.mc_version),
            inst,
        })
        .collect();
    StateDto {
        settings: d.settings,
        accounts: d.accounts,
        selected_account: d.selected_account,
        instances,
        selected_instance: d.selected_instance,
        total_ram_mb: s.total_ram_mb,
        root: s.store.root().to_string_lossy().into_owned(),
    }
}

fn emitter(app: &AppHandle) -> Emitter {
    let app = app.clone();
    Arc::new(move |p: Progress| {
        let _ = app.emit("progress", p);
    })
}

fn announce(app: &AppHandle, instance: &str, state: &str) {
    let _ = app.emit("launch-state", LaunchState { instance, state });
}

fn ctx<'a>(s: &'a AppState, inst: &'a Instance, emit: &'a Emitter) -> Ctx<'a> {
    Ctx {
        c: &s.http,
        dir: s.store.instance_dir(&inst.id),
        mc: &inst.mc_version,
        loader: inst.loader.mods().unwrap_or("fabric"),
        lock: &s.meta_lock,
        emit,
    }
}

#[tauri::command]
async fn bootstrap(s: State<'_, AppState>) -> Result<StateDto> {
    Ok(snapshot(&s))
}

#[tauri::command]
async fn list_versions(s: State<'_, AppState>) -> Result<Vec<String>> {
    mojang::release_ids(&s.http, &s.store).await
}

#[tauri::command]
async fn create_instance(
    s: State<'_, AppState>,
    name: String,
    mc_version: String,
    loader: Loader,
    icon: String,
    path: Option<PathBuf>,
    resolution: Option<(u32, u32)>,
    loader_version: Option<String>,
    ram_mb: Option<u32>,
    options: Options,
) -> Result<StateDto> {
    check_custom(path.as_deref(), resolution)?;
    check_versions(&mc_version, loader_version.as_deref())?;
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 32 || mc_version.trim().is_empty() {
        bail!("invalid instance name or version");
    }
    if !store::valid_icon(&icon) {
        bail!("unknown instance icon");
    }
    if loader != Loader::Vanilla && loader != Loader::Optifine && loader != Loader::Forge && mojang::generation(&mc_version) < 14 {
        bail!("Fabric supports Minecraft 1.14 and newer");
    }
    let id = s.store.update(|d| {
        let id = store::new_id();
        let folder = (path.is_none() && d.settings.separate_folders).then(|| store::unique_folder(&d.instances, &mc_version));
        d.instances.push(Instance {
            id: id.clone(),
            name,
            mc_version,
            loader,
            icon,
            loader_version,
            ram_mb,
            options,
            pack_installed: false,
            folder,
            path,
            resolution,
        });
        d.selected_instance = Some(id.clone());
        Ok(id)
    })?;
    tokio::fs::create_dir_all(s.store.instance_dir(&id).join("mods")).await?;
    Ok(snapshot(&s))
}

#[tauri::command]
async fn update_instance(
    s: State<'_, AppState>,
    id: String,
    name: String,
    icon: String,
    ram_mb: Option<u32>,
    path: Option<PathBuf>,
    resolution: Option<(u32, u32)>,
    mc_version: String,
    loader: Loader,
    loader_version: Option<String>,
    options: Options,
) -> Result<StateDto> {
    check_custom(path.as_deref(), resolution)?;
    check_versions(&mc_version, loader_version.as_deref())?;
    *s.prepare_lock.lock().await = None;
    if s.active().contains_key(&id) {
        bail!("stop the game first");
    }
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 32 {
        bail!("invalid instance name");
    }
    if !store::valid_icon(&icon) {
        bail!("unknown instance icon");
    }
    let max = s.total_ram_mb.max(2048);
    s.store.update(|d| {
        let Some(i) = d.instances.iter_mut().find(|i| i.id == id) else { bail!("instance not found") };
        i.name = name;
        i.icon = icon;
        i.path = path;
        i.resolution = resolution;
        if i.mc_version != mc_version || i.loader != loader {
            i.pack_installed = false;
        }
        i.mc_version = mc_version;
        i.loader = loader;
        i.loader_version = loader_version;
        i.options = options;
        i.ram_mb = ram_mb.map(|r| r.clamp(1024, max));
        Ok(())
    })?;
    Ok(snapshot(&s))
}

fn check_versions(mc: &str, loader: Option<&str>) -> Result<()> {
    if !store::valid_version(mc) || loader.is_some_and(|v| !v.is_empty() && !store::valid_version(v)) {
        bail!("invalid version");
    }
    Ok(())
}

fn check_custom(path: Option<&Path>, resolution: Option<(u32, u32)>) -> Result<()> {
    if path.is_some_and(|p| !p.is_absolute()) {
        bail!("the game folder must be a full path");
    }
    if resolution.is_some_and(|(w, h)| !(320..=15360).contains(&w) || !(240..=8640).contains(&h)) {
        bail!("unsupported resolution");
    }
    Ok(())
}

fn game_started(app: &AppHandle, id: &str) {
    if app.state::<AppState>().active().contains_key(id) {
        announce(app, id, "running");
        if let Ok(i) = app.state::<AppState>().store.instance(id) {
            app.state::<discord::Presence>().set(Some(format!("Minecraft {}", i.mc_version)));
        }
        let inst = app.state::<AppState>().store.instance(id);
        let visibility = inst.map(|i| i.options.visibility).unwrap_or_default();
        if let Some(window) = app.get_webview_window("main") {
            let _ = match visibility.as_str() {
                "keep" => Ok(()),
                _ if app.tray_by_id("main").is_some() => window.hide(),
                _ => window.minimize(),
            };
        }
    }
}

#[cfg(windows)]
fn fit_window(pid: Option<u32>, resolution: Option<(u32, u32)>) {
    if let Some((pid, size)) = pid.zip(resolution) {
        window::watch(pid, size);
    }
}

#[cfg(not(windows))]
fn fit_window(_: Option<u32>, _: Option<(u32, u32)>) {}

#[tauri::command]
async fn enrich_installed(app: AppHandle, s: State<'_, AppState>, kind: String, instance_id: String) -> Result<Vec<modrinth::Installed>> {
    let inst = s.store.instance(&instance_id)?;
    let emit = emitter(&app);
    modrinth::enrich(&ctx(&s, &inst, &emit), Kind::parse(&kind)?, &s.store.dir("icons")).await
}

#[tauri::command]
async fn uninstall(app: AppHandle, s: State<'_, AppState>, purge: bool) -> Result<()> {
    if !s.active().is_empty() {
        bail!("stop the game first");
    }
    let exe = std::env::current_exe()?.with_file_name("uninstall.exe");
    if !exe.is_file() {
        bail!("uninstaller not found: this copy was not installed with the setup program");
    }
    if purge {
        let root = s.store.root();
        let mut keep: Vec<PathBuf> = s.store.snapshot().instances.into_iter().filter_map(|i| i.path).collect();
        keep.push(root.join("instances"));
        let holds_instances = |dir: &Path| keep.iter().any(|k| k.starts_with(dir) || dir.starts_with(k));
        for entry in std::fs::read_dir(root)?.flatten() {
            let path = entry.path();
            if holds_instances(&path) {
                continue;
            }
            let _ = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        }
        #[cfg(windows)]
        if let Ok(cache) = app.path().app_local_data_dir() {
            if !holds_instances(&cache) {
                use std::os::windows::process::CommandExt;
                std::process::Command::new("cmd")
                    .raw_arg(format!("/c ping -n 6 127.0.0.1 >nul & rmdir /s /q \"{}\"", cache.display()))
                    .creation_flags(0x0800_0000)
                    .spawn()?;
            }
        }
    }
    std::process::Command::new(exe).arg("/S").spawn()?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn loader_versions(s: State<'_, AppState>, loader: Loader, mc: String) -> Result<Vec<String>> {
    loaders::versions(&s.http, loader, &mc).await
}

#[tauri::command]
async fn pick_file(app: AppHandle) -> Result<Option<PathBuf>> {
    let picked = tokio::task::spawn_blocking(move || app.dialog().file().add_filter("Java", &["jar", "exe"]).blocking_pick_file())
        .await
        .map_err(net::join_err)?;
    picked.map(|p| p.into_path().map_err(|e| error::Error::Msg(e.to_string()))).transpose()
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Result<Option<PathBuf>> {
    let picked = tokio::task::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
        .await
        .map_err(net::join_err)?;
    picked.map(|p| p.into_path().map_err(|e| error::Error::Msg(e.to_string()))).transpose()
}

#[tauri::command]
async fn delete_instance(s: State<'_, AppState>, id: String) -> Result<StateDto> {
    if s.active().contains_key(&id) {
        bail!("stop the game first");
    }
    let owned = s.store.instance(&id)?.path.is_none();
    let dir = s.store.instance_dir(&id);
    s.store.update(|d| {
        if d.instances.len() <= 1 {
            bail!("the last instance cannot be deleted");
        }
        d.instances.retain(|i| i.id != id);
        if d.selected_instance.as_deref() == Some(id.as_str()) {
            d.selected_instance = d.instances.first().map(|i| i.id.clone());
        }
        Ok(())
    })?;
    if owned {
        let _ = tokio::fs::remove_dir_all(dir).await;
    }
    Ok(snapshot(&s))
}

#[tauri::command]
async fn select_instance(s: State<'_, AppState>, id: String) -> Result<StateDto> {
    s.store.update(|d| {
        if d.instances.iter().any(|i| i.id == id) {
            d.selected_instance = Some(id);
        }
        Ok(())
    })?;
    Ok(snapshot(&s))
}

#[tauri::command]
async fn set_profile(s: State<'_, AppState>, name: String) -> Result<StateDto> {
    let name = name.trim().to_string();
    if !store::valid_nick(&name) {
        bail!("nickname must be 3-16 characters: letters, digits or underscore");
    }
    let uuid = store::offline_uuid(&name);
    let previous = s.store.update(|d| {
        if d.accounts.iter().any(|a| a.uuid == uuid && Some(&a.uuid) != d.selected_account.as_ref()) {
            bail!("this nickname is already used");
        }
        let slot = d.selected_account.clone().and_then(|u| d.accounts.iter().position(|a| a.uuid == u));
        let old = match slot {
            Some(i) => {
                let old = d.accounts[i].uuid.clone();
                d.accounts[i] = Account { name: name.clone(), uuid: uuid.clone() };
                Some(old)
            }
            None => {
                d.accounts.push(Account { name: name.clone(), uuid: uuid.clone() });
                None
            }
        };
        d.selected_account = Some(uuid.clone());
        Ok(old)
    })?;
    if let Some(old) = previous {
        wardrobe::rename(&s.store, &old, &uuid).await;
    }
    Ok(snapshot(&s))
}

fn selected(s: &AppState) -> Result<Account> {
    let data = s.store.snapshot();
    match data
        .selected_account
        .as_ref()
        .and_then(|u| data.accounts.iter().find(|a| &a.uuid == u))
        .cloned()
    {
        Some(a) => Ok(a),
        None => bail!("add a nickname first"),
    }
}

#[tauri::command]
async fn get_skin(s: State<'_, AppState>) -> Result<Option<String>> {
    let account = selected(&s)?;
    skin::load(&s.http, &s.store, &account.uuid, &account.name).await
}

#[tauri::command]
async fn get_cape(s: State<'_, AppState>) -> Result<Option<String>> {
    let account = selected(&s)?;
    Ok(wardrobe::active_cape(&s.store, &account.uuid).await)
}

#[tauri::command]
async fn list_textures(s: State<'_, AppState>, kind: String) -> Result<Vec<wardrobe::Item>> {
    let account = selected(&s)?;
    wardrobe::list(&s.store, wardrobe::Texture::parse(&kind)?, &account.uuid).await
}

#[tauri::command]
async fn add_texture(app: AppHandle, s: State<'_, AppState>, kind: String) -> Result<()> {
    let kind = wardrobe::Texture::parse(&kind)?;
    let account = selected(&s)?;
    let picker = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        picker.dialog().file().add_filter("PNG", &["png"]).blocking_pick_file()
    })
    .await
    .map_err(net::join_err)?;
    let Some(picked) = picked else { return Ok(()) };
    let from = picked.into_path().map_err(|e| error::Error::Msg(e.to_string()))?;
    if tokio::fs::metadata(&from).await?.len() > wardrobe::LIMIT {
        bail!("the file is too large");
    }
    let bytes = tokio::fs::read(&from).await?;
    wardrobe::add(&s.store, kind, &account.uuid, &bytes).await
}

#[tauri::command]
async fn use_texture(s: State<'_, AppState>, kind: String, id: Option<String>) -> Result<()> {
    let account = selected(&s)?;
    wardrobe::select(&s.store, wardrobe::Texture::parse(&kind)?, &account.uuid, id.as_deref()).await
}

#[tauri::command]
async fn remove_texture(s: State<'_, AppState>, kind: String, id: String) -> Result<()> {
    let account = selected(&s)?;
    wardrobe::remove(&s.store, wardrobe::Texture::parse(&kind)?, &account.uuid, &id).await
}

#[tauri::command]
async fn save_settings(app: AppHandle, s: State<'_, AppState>, mut settings: Settings) -> Result<StateDto> {
    settings.ram_mb = settings.ram_mb.clamp(1024, s.total_ram_mb.max(2048));
    settings.java_path = settings.java_path.trim().to_string();
    settings.extra_jvm_args = settings.extra_jvm_args.trim().to_string();
    if !matches!(settings.language.as_str(), "uk" | "ru" | "en") {
        settings.language = "en".into();
    }
    if !store::valid_accent(&settings.accent) {
        settings.accent = store::DEFAULT_ACCENT.into();
    }
    if let Some(tray) = app.tray_by_id("main") {
        if let Ok(menu) = tray_menu(&app, &settings.language) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    s.store.update(|d| {
        d.settings = settings;
        Ok(())
    })?;
    Ok(snapshot(&s))
}

fn ahead_key(inst: &Instance, settings: &Settings) -> String {
    format!("{}|{}", inst.id, settings.java_path)
}

#[tauri::command]
async fn preload(app: AppHandle, s: State<'_, AppState>, instance_id: String) -> Result<()> {
    let mut turn = s.prepare_lock.lock().await;
    let settings = s.store.snapshot().settings;
    if !settings.prepare_ahead || !s.active().is_empty() {
        return Ok(());
    }
    let inst = s.store.instance(&instance_id)?;
    let key = ahead_key(&inst, &settings);
    if turn.as_ref().is_some_and(|(ready, _)| *ready == key) {
        return Ok(());
    }
    let (handle, id) = (app.clone(), instance_id.clone());
    let forward = emitter(&app);
    let emit: Emitter = Arc::new(move |p: Progress| {
        let state = handle.state::<AppState>();
        let waiting = state.active().contains_key(&id);
        if waiting {
            forward(p);
        }
    });
    let mut timings = Timings::start();
    let prep = install::prepare(&s.http, &s.store, &inst, &emit, &mut timings).await?;
    *turn = Some((key, prep));
    Ok(())
}

async fn start(app: &AppHandle, s: &AppState, id: &str) -> Result<()> {
    let mut timings = Timings::start();
    let inst = s.store.instance(id)?;
    let data = s.store.snapshot();
    let account = selected(s)?;
    timings.mark("state");

    let emit = emitter(app);
    let key = ahead_key(&inst, &data.settings);
    let prep = {
        let mut turn = s.prepare_lock.lock().await;
        let prep = match turn.take() {
            Some((ready, prep)) if ready == key => {
                timings.mark("prepared ahead");
                prep
            }
            _ => install::prepare(&s.http, &s.store, &inst, &emit, &mut timings).await?,
        };
        prep
    };

    if inst.loader == Loader::Fabric && data.settings.auto_optimize && !inst.pack_installed {
        emit(Progress { stage: "mods", done: 0, total: 0 });
        if modrinth::install_pack(&ctx(s, &inst, &emit))
            .await
            .is_ok_and(|skipped| skipped.iter().all(|x| x.contains("has no build")))
        {
            let _ = s.store.update(|d| {
                if let Some(i) = d.instances.iter_mut().find(|i| i.id == inst.id) {
                    i.pack_installed = true;
                }
                Ok(())
            });
        }
        timings.mark("optimization pack");
    }

    emit(Progress { stage: "launch", done: 0, total: 0 });
    let skins = if inst.options.no_skins { Ok(None) } else { skinhost::start(&s.http, &s.store, &account).await };
    let host = match skins {
        Ok(host) => host,
        Err(e) => {
            let _ = app.emit("skin-failed", e.to_string());
            None
        }
    };
    let agent = host.as_ref().map(|h| h.agent.as_str());
    s.started.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), std::time::SystemTime::now());
    let mut child = launch::build(&s.store, &inst, &account, &data.settings, &prep, agent)?.spawn()?;
    timings.mark("spawn java");
    if let Some(pid) = child.id() {
        s.games.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), pid);
    }
    let report = timings.report(&format!("{} ({})", inst.name, inst.mc_version));
    eprintln!("{report}");
    let _ = tokio::fs::write(s.store.instance_dir(id).join("timings.log"), report).await;
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    s.active().insert(id.to_string(), Some(stop_tx));
    game_started(app, id);
    fit_window(child.id(), inst.resolution);

    let (app, id) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn(async move {
        let _host = host;
        let code = tokio::select! {
            status = child.wait() => status.ok().and_then(|s| s.code()),
            stop = stop_rx => {
                if stop.is_ok() {
                    let _ = child.kill().await;
                }
                child.wait().await.ok().and_then(|s| s.code())
            }
        };
        app.state::<AppState>().games.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        app.state::<AppState>().active().remove(&id);
        let _ = app.emit("game-exit", GameExit { instance: id.clone(), code });
        announce(&app, &id, "idle");
        if app.state::<AppState>().active().is_empty() {
            app.state::<discord::Presence>().set(None);
        }
        let crashed = inst.options.visibility != "keep" && code.is_some_and(|c| c != 0);
        if inst.options.visibility == "hide" || crashed {
            show_window(&app);
        }
    });
    Ok(())
}

#[tauri::command]
async fn launch(app: AppHandle, s: State<'_, AppState>, instance_id: String) -> Result<()> {
    {
        let mut active = s.active();
        if active.contains_key(&instance_id) {
            bail!("this instance is already running");
        }
        active.insert(instance_id.clone(), None);
    }
    announce(&app, &instance_id, "preparing");
    let result = start(&app, &s, &instance_id).await;
    if result.is_err() {
        s.active().remove(&instance_id);
        announce(&app, &instance_id, "idle");
    }
    result
}

#[tauri::command]
async fn stop_game(s: State<'_, AppState>, instance_id: String) -> Result<()> {
    if let Some(tx) = s.active().get_mut(&instance_id).and_then(Option::take) {
        let _ = tx.send(());
    }
    Ok(())
}

#[tauri::command]
async fn repair(s: State<'_, AppState>) -> Result<()> {
    let mut turn = s.prepare_lock.lock().await;
    if !s.active().is_empty() {
        bail!("stop the game first");
    }
    *turn = None;
    if let Ok(mut rd) = tokio::fs::read_dir(s.store.dir("runtime")).await {
        while let Some(entry) = rd.next_entry().await? {
            remove_if_exists(tokio::fs::remove_file(entry.path().join(".complete")).await)?;
        }
    }
    if let Ok(mut rd) = tokio::fs::read_dir(s.store.dir("versions")).await {
        while let Some(entry) = rd.next_entry().await? {
            if entry.file_type().await?.is_dir() {
                remove_if_exists(tokio::fs::remove_dir_all(entry.path().join("natives")).await)?;
            }
        }
    }
    remove_if_exists(tokio::fs::remove_dir_all(s.store.dir("authlib")).await)?;
    remove_if_exists(tokio::fs::remove_file(s.store.dir("cache").join("files.json")).await)
}

fn remove_if_exists(result: std::io::Result<()>) -> Result<()> {
    match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[tauri::command]
async fn resources(s: State<'_, AppState>) -> Result<monitor::Sample> {
    let games: Vec<u32> = s.games.lock().unwrap_or_else(|e| e.into_inner()).values().copied().collect();
    let sample = s.monitor.lock().unwrap_or_else(|e| e.into_inner()).sample(&games, s.total_ram_mb);
    Ok(sample)
}

#[tauri::command]
async fn search_projects(
    s: State<'_, AppState>,
    kind: String,
    query: String,
    sort: String,
    offset: u32,
    instance_id: String,
) -> Result<modrinth::SearchResult> {
    let inst = s.store.instance(&instance_id)?;
    let key = format!("{kind}|{}|{sort}|{offset}|{}|{:?}", query.trim().to_lowercase(), inst.mc_version, inst.loader.mods());
    if let Some(found) = s.cached_search(&key) {
        return Ok(found);
    }
    let found = modrinth::search(&s.http, Kind::parse(&kind)?, &query, &sort, offset, &inst.mc_version, inst.loader.mods().unwrap_or("fabric")).await?;
    s.remember_search(key, found.clone());
    Ok(found)
}

#[tauri::command]
async fn install_project(
    app: AppHandle,
    s: State<'_, AppState>,
    kind: String,
    project_id: String,
    title: String,
    instance_id: String,
) -> Result<Vec<String>> {
    let inst = s.store.instance(&instance_id)?;
    let emit = emitter(&app);
    modrinth::install(&ctx(&s, &inst, &emit), Kind::parse(&kind)?, &project_id, Some(&title)).await
}

#[tauri::command]
async fn install_optimization(app: AppHandle, s: State<'_, AppState>, instance_id: String) -> Result<Vec<String>> {
    let inst = s.store.instance(&instance_id)?;
    if inst.loader != Loader::Fabric {
        bail!("the optimization pack needs a Fabric instance");
    }
    let emit = emitter(&app);
    let skipped = modrinth::install_pack(&ctx(&s, &inst, &emit)).await?;
    s.store.update(|d| {
        if let Some(i) = d.instances.iter_mut().find(|i| i.id == inst.id) {
            i.pack_installed = true;
        }
        Ok(())
    })?;
    Ok(skipped)
}

#[tauri::command]
async fn optimization_status(app: AppHandle, s: State<'_, AppState>, instance_id: String) -> Result<modrinth::PackStatus> {
    let inst = s.store.instance(&instance_id)?;
    if inst.loader != Loader::Fabric {
        bail!("the optimization pack needs a Fabric instance");
    }
    let emit = emitter(&app);
    modrinth::pack_status(&ctx(&s, &inst, &emit)).await
}

#[tauri::command]
async fn project_page(
    app: AppHandle,
    s: State<'_, AppState>,
    kind: String,
    project_id: String,
    instance_id: String,
) -> Result<modrinth::ProjectPage> {
    let inst = s.store.instance(&instance_id)?;
    let emit = emitter(&app);
    modrinth::project_page(&ctx(&s, &inst, &emit), Kind::parse(&kind)?, &project_id).await
}

#[tauri::command]
async fn open_link(url: String) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!("only web links can be opened");
    }
    launch::open_target(Path::new(&url))
}

fn session(s: &AppState, id: &str) -> Result<(PathBuf, Option<std::time::SystemTime>)> {
    s.store.instance(id)?;
    let since = s.started.lock().unwrap_or_else(|e| e.into_inner()).get(id).copied();
    Ok((s.store.instance_dir(id), since))
}

fn report(s: &AppState, id: &str) -> Result<String> {
    let inst = s.store.instance(id)?;
    let (dir, since) = session(s, id)?;
    let header = format!(
        "XLauncher {}\nMinecraft {} {:?} {}\nMemory: {} MB\nOS: {}",
        env!("CARGO_PKG_VERSION"),
        inst.mc_version,
        inst.loader,
        inst.loader_version.as_deref().unwrap_or(""),
        inst.ram_mb.unwrap_or(s.store.snapshot().settings.ram_mb),
        std::env::consts::OS,
    );
    Ok(logs::bundle(&header, &dir, since))
}

#[tauri::command]
async fn read_log(s: State<'_, AppState>, instance_id: String, known: u64) -> Result<Option<logs::Chunk>> {
    let (dir, since) = session(&s, &instance_id)?;
    Ok(logs::read(&dir, since, known))
}

#[tauri::command]
async fn crash_info(s: State<'_, AppState>, instance_id: String) -> Result<logs::Crash> {
    let (dir, since) = session(&s, &instance_id)?;
    Ok(logs::crash(&dir, since))
}

#[tauri::command]
async fn open_report(s: State<'_, AppState>, instance_id: String) -> Result<()> {
    let path = s.store.instance_dir(&instance_id).join("crash-bundle.txt");
    tokio::fs::write(&path, report(&s, &instance_id)?).await?;
    launch::open_target(&path)
}

#[derive(serde::Deserialize)]
struct Paste {
    url: Option<String>,
    error: Option<String>,
}

#[tauri::command]
async fn share_report(s: State<'_, AppState>, instance_id: String) -> Result<String> {
    let response = s
        .http
        .post("https://api.mclo.gs/1/log")
        .form(&[("content", report(&s, &instance_id)?)])
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?;
    let paste: Paste = serde_json::from_slice(&response.bytes().await?)?;
    match paste.url {
        Some(url) => Ok(url),
        None => bail!("mclo.gs: {}", paste.error.unwrap_or_else(|| "upload failed".into())),
    }
}

#[tauri::command]
async fn list_installed(s: State<'_, AppState>, kind: String, instance_id: String) -> Result<Vec<modrinth::Installed>> {
    modrinth::list_installed(&s.store.instance_dir(&instance_id), Kind::parse(&kind)?).await
}

#[tauri::command]
async fn toggle_installed(s: State<'_, AppState>, kind: String, instance_id: String, file: String) -> Result<()> {
    modrinth::toggle(&s.store.instance_dir(&instance_id), Kind::parse(&kind)?, &file).await
}

#[tauri::command]
async fn remove_installed(s: State<'_, AppState>, kind: String, instance_id: String, file: String) -> Result<()> {
    modrinth::remove(&s.store.instance_dir(&instance_id), Kind::parse(&kind)?, &file, &s.meta_lock).await
}

#[tauri::command]
async fn add_local_file(app: AppHandle, s: State<'_, AppState>, kind: String, instance_id: String) -> Result<bool> {
    let kind = Kind::parse(&kind)?;
    let ext: &'static [&'static str] = if kind == Kind::Mod { &["jar"] } else { &["zip"] };
    let picker = app.clone();
    let picked = tokio::task::spawn_blocking(move || picker.dialog().file().add_filter("File", ext).blocking_pick_file())
        .await
        .map_err(net::join_err)?;
    let Some(picked) = picked else { return Ok(false) };
    let from = picked.into_path().map_err(|e| error::Error::Msg(e.to_string()))?;
    let Some(name) = from.file_name() else { bail!("bad file") };
    let dir = s.store.instance_dir(&instance_id).join(kind.dir());
    tokio::fs::create_dir_all(&dir).await?;
    tokio::fs::copy(&from, dir.join(name)).await?;
    Ok(true)
}

#[tauri::command]
async fn open_folder(s: State<'_, AppState>, instance_id: String, sub: String) -> Result<()> {
    let base = if instance_id.is_empty() { s.store.root().to_path_buf() } else { s.store.instance_dir(&instance_id) };
    let path = match sub.as_str() {
        "" => base,
        "mods" | "shaderpacks" | "resourcepacks" => base.join(sub),
        _ => bail!("unknown folder"),
    };
    launch::open_folder(&path)
}

fn total_ram_mb() -> u32 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    (sys.total_memory() / 1024 / 1024) as u32
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn tray_menu(app: &AppHandle, language: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let (open, quit) = match language {
        "ru" => ("Открыть", "Выйти"),
        "uk" => ("Відкрити", "Вийти"),
        _ => ("Open", "Quit"),
    };
    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

fn create_tray(app: &AppHandle, language: &str) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("XLauncher")
        .menu(&tray_menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let total = total_ram_mb();
            let root = app.path().app_data_dir()?;
            let store = Store::open(root, total)?;
            let language = store.snapshot().settings.language;
            app.manage(AppState {
                store,
                http: net::client()?,
                active: Mutex::new(HashMap::new()),
                meta_lock: tokio::sync::Mutex::new(()),
                prepare_lock: tokio::sync::Mutex::new(None),
                searches: Mutex::new(HashMap::new()),
                total_ram_mb: total,
                games: Mutex::new(HashMap::new()),
                monitor: Mutex::default(),
                started: Mutex::default(),
            });
            app.manage(discord::start());
            create_tray(app.handle(), &language)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let to_tray = window.state::<AppState>().store.snapshot().settings.close_to_tray;
                if to_tray && window.app_handle().tray_by_id("main").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            list_versions,
            create_instance,
            update_instance,
            delete_instance,
            select_instance,
            set_profile,
            get_skin,
            get_cape,
            list_textures,
            add_texture,
            use_texture,
            remove_texture,
            save_settings,
            launch,
            stop_game,
            repair,
            preload,
            resources,
            search_projects,
            install_project,
            install_optimization,
            optimization_status,
            project_page,
            open_link,
            read_log,
            crash_info,
            open_report,
            share_report,
            list_installed,
            toggle_installed,
            remove_installed,
            add_local_file,
            open_folder,
            pick_folder,
            pick_file,
            loader_versions,
            enrich_installed,
            uninstall,
            corners::set_corners,
            update::check_update,
            update::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start XLauncher");
}
