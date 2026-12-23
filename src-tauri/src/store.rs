use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::error::{bail, Result};

pub const DEFAULT_ACCENT: &str = "#8b5cf6";

pub fn valid_accent(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub const ICONS: [&str; 20] = [
    "grass", "dirt", "stone", "cobble", "planks", "log", "crafting", "furnace", "chest", "diamond_ore", "gold_ore",
    "iron_ore", "coal_ore", "redstone_ore", "bookshelf", "obsidian", "bedrock", "netherrack", "end_stone",
    "diamond_block",
];

fn default_icon() -> String {
    ICONS[0].to_string()
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Fabric,
    Forge,
    Neoforge,
    Optifine,
    Vanilla,
}

impl Loader {
    pub fn mods(self) -> Option<&'static str> {
        match self {
            Loader::Fabric => Some("fabric"),
            Loader::Forge => Some("forge"),
            Loader::Neoforge => Some("neoforge"),
            Loader::Optifine | Loader::Vanilla => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub java: String,
    pub jvm_args: String,
    pub visibility: String,
    pub no_skins: bool,
    pub optifine: Option<PathBuf>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Account {
    pub name: String,
    pub uuid: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: Loader,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub loader_version: Option<String>,
    #[serde(default)]
    pub ram_mb: Option<u32>,
    #[serde(default)]
    pub pack_installed: bool,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub resolution: Option<(u32, u32)>,
    #[serde(default)]
    pub options: Options,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub ram_mb: u32,
    pub optimized_jvm: bool,
    pub extra_jvm_args: String,
    pub java_path: String,
    pub language: String,
    pub auto_optimize: bool,
    pub separate_folders: bool,
    pub accent: String,
    pub oled: bool,
    pub prepare_ahead: bool,
    pub close_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            optimized_jvm: true,
            extra_jvm_args: String::new(),
            java_path: String::new(),
            language: "en".into(),
            auto_optimize: true,
            separate_folders: true,
            accent: DEFAULT_ACCENT.into(),
            oled: false,
            prepare_ahead: false,
            close_to_tray: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub selected_account: Option<String>,
    pub instances: Vec<Instance>,
    pub selected_instance: Option<String>,
}

pub struct Store {
    root: PathBuf,
    data: Mutex<Data>,
}

pub fn offline_uuid(name: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{name}").as_bytes());
    let mut b: [u8; 16] = hasher.finalize().into();
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn valid_nick(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub fn valid_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.contains("..")
        && value.bytes().all(|c| c.is_ascii_alphanumeric() || b" ._+-".contains(&c))
}

pub fn valid_icon(icon: &str) -> bool {
    ICONS.contains(&icon)
}

pub fn unique_folder(existing: &[Instance], version: &str) -> String {
    let clean: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let base = format!("XLauncher {clean}");
    let taken = |name: &str| {
        existing
            .iter()
            .any(|i| i.folder.as_deref().unwrap_or(&i.id).eq_ignore_ascii_case(name))
    };
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|name| !taken(name))
        .unwrap_or(base)
}

pub fn new_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    format!("{ms:x}")
}

impl Store {
    pub fn open(root: PathBuf, total_ram_mb: u32) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let file = root.join("state.json");
        let mut fresh = false;
        let mut data = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice::<Data>(&bytes).unwrap_or_else(|_| {
                let _ = fs::rename(&file, root.join("state.json.bak"));
                fresh = true;
                Data::default()
            }),
            Err(_) => {
                fresh = true;
                Data::default()
            }
        };
        if fresh {
            let ram = (total_ram_mb as f64 * 0.4) as u32 / 256 * 256;
            data.settings.ram_mb = ram.clamp(2048, 6144);
        }
        if data.instances.is_empty() {
            let id = new_id();
            data.instances.push(Instance {
                id: id.clone(),
                name: "1.21.11 Fabric".into(),
                mc_version: "1.21.11".into(),
                loader: Loader::Fabric,
                icon: default_icon(),
                loader_version: None,
                ram_mb: None,
                pack_installed: false,
                folder: None,
                path: None,
                resolution: None,
                options: Options::default(),
            });
            data.selected_instance = Some(id);
        }
        let store = Self { root, data: Mutex::new(data) };
        store.update(|_| Ok(()))?;
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn instance_dir(&self, id: &str) -> PathBuf {
        if let Some(path) = self.lock().instances.iter().find(|i| i.id == id).and_then(|i| i.path.clone()) {
            return path;
        }
        let leaf = match self.lock().instances.iter().find(|i| i.id == id) {
            Some(i) => i.folder.clone().unwrap_or_else(|| i.id.clone()),
            None if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) => {
                id.to_string()
            }
            None => ".unknown".to_string(),
        };
        self.root.join("instances").join(leaf)
    }

    fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> Data {
        self.lock().clone()
    }

    pub fn instance(&self, id: &str) -> Result<Instance> {
        match self.lock().instances.iter().find(|i| i.id == id) {
            Some(i) => Ok(i.clone()),
            None => bail!("instance not found"),
        }
    }

    pub fn update<R>(&self, f: impl FnOnce(&mut Data) -> Result<R>) -> Result<R> {
        let mut data = self.lock();
        let out = f(&mut data)?;
        let tmp = self.root.join("state.json.tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(&*data)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, self.root.join("state.json"))?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_instance_ids_cannot_leave_the_instances_folder() {
        let root = std::env::temp_dir().join(format!("xlauncher-store-{}", std::process::id()));
        let store = Store::open(root.clone(), 8192).unwrap();
        for bad in ["..", "../..", "a/b", "C:\\x", ""] {
            assert!(store.instance_dir(bad).ends_with(".unknown"), "{bad}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn versions_cannot_carry_paths() {
        assert!(valid_version("1.21.11"));
        assert!(valid_version("1.21.11-61.0.2"));
        assert!(!valid_version("../../x"));
        assert!(!valid_version("1.21\\x"));
        assert!(!valid_version(""));
    }

    #[test]
    fn accent_must_be_a_hex_color() {
        assert!(valid_accent("#8b5cf6"));
        assert!(valid_accent("#FFFFFF"));
        assert!(!valid_accent("8b5cf6"));
        assert!(!valid_accent("#8b5cf"));
        assert!(!valid_accent("#gggggg"));
        assert!(!valid_accent("red"));
    }

    #[test]
    fn folders_are_named_after_version_and_never_collide() {
        let make = |id: &str, folder: Option<&str>| Instance {
            id: id.into(),
            name: String::new(),
            mc_version: String::new(),
            loader: Loader::Vanilla,
            icon: default_icon(),
            loader_version: None,
            ram_mb: None,
            pack_installed: false,
            folder: folder.map(str::to_string),
            path: None,
            resolution: None,
            options: Options::default(),
        };
        assert_eq!(unique_folder(&[], "1.21.11"), "XLauncher 1.21.11");
        let one = [make("a", Some("XLauncher 1.21.11"))];
        assert_eq!(unique_folder(&one, "1.21.11"), "XLauncher 1.21.11 (2)");
        let two = [make("a", Some("XLauncher 1.21.11")), make("b", Some("xlauncher 1.21.11 (2)"))];
        assert_eq!(unique_folder(&two, "1.21.11"), "XLauncher 1.21.11 (3)");
        assert_eq!(unique_folder(&[], "1.21/../x"), "XLauncher 1.21..x");
    }

    #[test]
    fn offline_uuid_matches_java() {
        assert_eq!(offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }

    #[test]
    fn nick_rules() {
        assert!(valid_nick("Padej_"));
        assert!(!valid_nick("ab"));
        assert!(!valid_nick("two words"));
        assert!(!valid_nick("seventeen_chars_xx"));
    }
}
