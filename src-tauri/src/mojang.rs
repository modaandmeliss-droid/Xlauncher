use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use serde::Deserialize;
use tokio::fs;

use crate::{
    error::{bail, Result},
    net,
    store::Store,
};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const MIN_RELEASE: &str = "2017-09-18";

pub fn generation(mc: &str) -> u32 {
    let mut parts = mc.split('.');
    match (parts.next().and_then(|p| p.parse::<u32>().ok()), parts.next().and_then(|p| p.parse::<u32>().ok())) {
        (Some(1), Some(minor)) => minor,
        _ => u32::MAX,
    }
}

#[derive(Deserialize, Clone)]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

pub async fn manifest(c: &reqwest::Client, cache: &Path) -> Result<Vec<ManifestEntry>> {
    let bytes = match net::get_bytes(c, MANIFEST_URL).await {
        Ok(b) => {
            if let Some(dir) = cache.parent() {
                let _ = fs::create_dir_all(dir).await;
            }
            let _ = fs::write(cache, &b).await;
            b
        }
        Err(e) => match fs::read(cache).await {
            Ok(b) => b,
            Err(_) => return Err(e),
        },
    };
    Ok(serde_json::from_slice::<Manifest>(&bytes)?.versions)
}

pub async fn release_ids(c: &reqwest::Client, store: &Store) -> Result<Vec<String>> {
    let cache = store.dir("cache").join("version_manifest.json");
    Ok(manifest(c, &cache)
        .await?
        .into_iter()
        .filter(|v| v.kind == "release" && v.release_time.as_str() >= MIN_RELEASE)
        .map(|v| v.id)
        .collect())
}

#[derive(Deserialize, Clone)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
}

#[derive(Deserialize, Clone)]
pub struct JavaVersion {
    pub component: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Deserialize, Clone, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Deserialize, Clone)]
pub struct LibDownloads {
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Deserialize, Clone)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibDownloads>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Deserialize, Clone)]
pub struct Downloads {
    pub client: Option<Artifact>,
}

#[derive(Deserialize, Clone)]
pub struct LogFile {
    pub id: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Deserialize, Clone)]
pub struct LogClient {
    pub argument: String,
    pub file: LogFile,
}

#[derive(Deserialize, Clone)]
pub struct Logging {
    pub client: Option<LogClient>,
}

#[derive(Deserialize, Clone)]
pub struct VersionJson {
    #[serde(default)]
    pub logging: Option<Logging>,
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default, rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<Downloads>,
    #[serde(default, rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
}

pub async fn vanilla_json(c: &reqwest::Client, store: &Store, id: &str) -> Result<VersionJson> {
    let dir = store.dir("versions").join(id);
    let path = dir.join(format!("{id}.json"));
    if let Ok(bytes) = fs::read(&path).await {
        if let Ok(v) = serde_json::from_slice(&bytes) {
            return Ok(v);
        }
    }
    let cache = store.dir("cache").join("version_manifest.json");
    let Some(entry) = manifest(c, &cache).await?.into_iter().find(|v| v.id == id) else {
        bail!("unknown Minecraft version {id}");
    };
    let bytes = net::get_bytes(c, &entry.url).await?;
    let parsed: VersionJson = serde_json::from_slice(&bytes)?;
    fs::create_dir_all(&dir).await?;
    fs::write(&path, &bytes).await?;
    Ok(parsed)
}

fn os_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        _ => "linux",
    }
}

fn os_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x86_64",
    }
}

pub fn allowed(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut result = false;
    for r in rules {
        let os_ok = r.os.as_ref().map_or(true, |o| {
            o.name.as_deref().map_or(true, |n| n == os_name())
                && o.arch.as_deref().map_or(true, |a| a == os_arch())
        });
        let feat_ok = r
            .features
            .as_ref()
            .map_or(true, |f| f.values().all(|wanted| !*wanted));
        if os_ok && feat_ok {
            result = r.action == "allow";
        }
    }
    result
}

fn flatten(args: &[Arg]) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Arg::Plain(s) => out.push(s.clone()),
            Arg::Ruled { rules, value } if allowed(rules) => match value {
                OneOrMany::One(s) => out.push(s.clone()),
                OneOrMany::Many(v) => out.extend(v.iter().cloned()),
            },
            Arg::Ruled { .. } => {}
        }
    }
    out
}

pub struct Lib {
    pub rel: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: u64,
}

pub struct Native {
    pub lib: Lib,
    pub exclude: Vec<String>,
    pub legacy: bool,
}

pub struct Resolved {
    pub id: String,
    pub natives: Vec<Native>,
    pub main_class: String,
    pub libs: Vec<Lib>,
    pub jvm: Vec<String>,
    pub game: Vec<String>,
    pub assets_id: String,
    pub assets_url: String,
    pub client: Artifact,
    pub java_component: String,
    pub log_config: Option<LogClient>,
}

fn maven_path(name: &str) -> Option<String> {
    let mut p = name.split(':');
    let (group, artifact, version) = (p.next()?, p.next()?, p.next()?);
    let classifier = p.next().map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!("{}/{artifact}/{version}/{artifact}-{version}{classifier}.jar", group.replace('.', "/")))
}

fn lib_key(name: &str) -> String {
    let mut p = name.split(':');
    let group = p.next().unwrap_or_default();
    let artifact = p.next().unwrap_or_default();
    let classifier = p.nth(1).unwrap_or_default();
    format!("{group}:{artifact}:{classifier}")
}

fn to_lib(l: &Library) -> Option<Lib> {
    if !allowed(l.rules.as_deref().unwrap_or(&[])) {
        return None;
    }
    if let Some(d) = &l.downloads {
        return d.artifact.as_ref().and_then(|a| artifact_lib(a, &l.name));
    }
    let rel = maven_path(&l.name)?;
    let mut base = l.url.clone().unwrap_or_else(|| "https://maven.fabricmc.net/".into());
    if !base.ends_with('/') {
        base.push('/');
    }
    Some(Lib { url: format!("{base}{rel}"), rel, sha1: l.sha1.clone(), size: l.size.unwrap_or(0) })
}

fn artifact_lib(a: &Artifact, name: &str) -> Option<Lib> {
    Some(Lib {
        rel: a.path.clone().or_else(|| maven_path(name))?,
        url: a.url.clone(),
        sha1: a.sha1.clone(),
        size: a.size.unwrap_or(0),
    })
}

fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "32") { "32" } else { "64" }
}

fn to_native(l: &Library) -> Option<Native> {
    if !allowed(l.rules.as_deref().unwrap_or(&[])) {
        return None;
    }
    if let Some(map) = &l.natives {
        let classifier = map.get(os_name())?.replace("${arch}", arch_bits());
        let a = l.downloads.as_ref()?.classifiers.as_ref()?.get(&classifier)?;
        return Some(Native {
            lib: artifact_lib(a, &l.name)?,
            exclude: l.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default(),
            legacy: true,
        });
    }
    let classifier = l.name.split(':').nth(3)?;
    if classifier.starts_with("natives-") {
        return Some(Native { lib: to_lib(l)?, exclude: vec!["META-INF/".into()], legacy: false });
    }
    None
}

fn legacy_jvm() -> Vec<String> {
    ["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}",
     "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"]
        .map(String::from)
        .to_vec()
}

pub fn resolve(child: VersionJson, parent: Option<VersionJson>) -> Result<Resolved> {
    let (base, over) = match parent {
        Some(p) => (p, Some(child)),
        None => (child, None),
    };

    let mut seen = HashSet::new();
    let (mut libs, mut natives) = (Vec::new(), Vec::new());
    for l in over.iter().flat_map(|o| o.libraries.iter()).chain(base.libraries.iter()) {
        if seen.insert(lib_key(&l.name)) {
            libs.extend(to_lib(l));
            natives.extend(to_native(l));
        }
    }

    let (mut jvm, mut game) = (Vec::new(), Vec::new());
    let replaced = over.as_ref().is_some_and(|o| o.arguments.is_none() && o.minecraft_arguments.is_some());
    for v in std::iter::once(&base).filter(|_| !replaced).chain(over.iter()) {
        if let Some(a) = &v.arguments {
            jvm.extend(flatten(&a.jvm));
            game.extend(flatten(&a.game));
        } else if let Some(line) = &v.minecraft_arguments {
            jvm.extend(legacy_jvm());
            game.extend(line.split_whitespace().map(String::from));
        }
    }
    if game.is_empty() {
        bail!("{} has no game arguments", base.id);
    }

    let Some(assets) = base.asset_index else { bail!("version has no asset index") };
    let Some(client) = base.downloads.and_then(|d| d.client) else { bail!("version has no client jar") };
    let java = base.java_version;

    Ok(Resolved {
        natives,
        id: over.as_ref().map_or(base.id.clone(), |o| o.id.clone()),
        main_class: over.map_or(base.main_class, |o| o.main_class),
        libs,
        jvm,
        game,
        assets_id: assets.id,
        assets_url: assets.url,
        client,
        log_config: base.logging.and_then(|l| l.client),
        java_component: java.map_or_else(|| "jre-legacy".into(), |j| j.component),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VANILLA: &str = r#"{
      "id": "1.21.11", "mainClass": "net.minecraft.client.main.Main",
      "arguments": {
        "game": ["--username", "${auth_player_name}",
          {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"}],
        "jvm": [{"rules": [{"action": "allow", "os": {"name": "windows"}}], "value": "-Dwin=1"},
                {"rules": [{"action": "allow", "os": {"name": "linux"}}], "value": ["-Dlin=1", "-Dlin=2"]},
                "-cp", "${classpath}"]
      },
      "assetIndex": {"id": "27", "url": "https://example.invalid/27.json"},
      "downloads": {"client": {"url": "https://example.invalid/client.jar", "sha1": "aa", "size": 10}},
      "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
      "libraries": [
        {"name": "org.ow2.asm:asm:9.6", "downloads": {"artifact": {"path": "org/ow2/asm/asm/9.6/asm-9.6.jar", "url": "https://example.invalid/asm96.jar", "sha1": "bb", "size": 5}}},
        {"name": "org.lwjgl:lwjgl:3.3.3:natives-windows", "rules": [{"action": "allow", "os": {"name": "windows"}}],
         "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar", "url": "https://example.invalid/w.jar"}}},
        {"name": "org.lwjgl:lwjgl:3.3.3:natives-linux", "rules": [{"action": "allow", "os": {"name": "linux"}}],
         "downloads": {"artifact": {"path": "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar", "url": "https://example.invalid/l.jar"}}}
      ]
    }"#;

    const FABRIC: &str = r#"{
      "id": "fabric-loader-0.18.0-1.21.11", "inheritsFrom": "1.21.11",
      "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
      "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
      "libraries": [
        {"name": "org.ow2.asm:asm:9.9", "url": "https://maven.fabricmc.net/"},
        {"name": "net.fabricmc:fabric-loader:0.18.0", "url": "https://maven.fabricmc.net"}
      ]
    }"#;

    #[test]
    fn merges_fabric_over_vanilla() {
        let r = resolve(
            serde_json::from_str(FABRIC).unwrap(),
            Some(serde_json::from_str(VANILLA).unwrap()),
        )
        .unwrap();
        assert_eq!(r.id, "fabric-loader-0.18.0-1.21.11");
        assert_eq!(r.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(r.java_component, "java-runtime-delta");

        let asm: Vec<_> = r.libs.iter().filter(|l| l.rel.contains("/asm/")).collect();
        assert_eq!(asm.len(), 1);
        assert_eq!(asm[0].url, "https://maven.fabricmc.net/org/ow2/asm/asm/9.9/asm-9.9.jar");

        assert!(r.libs.iter().any(|l| l.url == "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.18.0/fabric-loader-0.18.0.jar"));

        assert_eq!(r.libs.iter().filter(|l| l.rel.contains("natives")).count(), 1);

        assert!(!r.game.iter().any(|a| a == "--demo"));
        assert_eq!(r.jvm.last().unwrap(), "-DFabricMcEmu= net.minecraft.client.main.Main ");
        assert!(r.jvm.iter().any(|a| a == "${classpath}"));
    }

    const LEGACY: &str = r#"{
      "id": "1.12.2", "mainClass": "net.minecraft.client.main.Main",
      "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userType ${user_type} --versionType ${version_type}",
      "assetIndex": {"id": "1.12", "url": "https://example.invalid/1.12.json"},
      "downloads": {"client": {"url": "https://example.invalid/c.jar", "sha1": "aa", "size": 10}},
      "javaVersion": {"component": "jre-legacy", "majorVersion": 8},
      "libraries": [
        {"name": "com.google.guava:guava:21.0", "downloads": {"artifact": {"path": "com/google/guava/guava/21.0/guava-21.0.jar", "url": "https://example.invalid/g.jar", "sha1": "cc", "size": 3}}},
        {"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
         "natives": {"linux": "natives-linux", "osx": "natives-osx", "windows": "natives-windows"},
         "extract": {"exclude": ["META-INF/"]},
         "downloads": {"classifiers": {
            "natives-linux": {"path": "org/lwjgl/lwjgl-platform-2.9.4-natives-linux.jar", "url": "https://example.invalid/nl.jar", "sha1": "dd", "size": 4},
            "natives-osx": {"path": "org/lwjgl/lwjgl-platform-2.9.4-natives-osx.jar", "url": "https://example.invalid/no.jar", "sha1": "ee", "size": 4},
            "natives-windows": {"path": "org/lwjgl/lwjgl-platform-2.9.4-natives-windows.jar", "url": "https://example.invalid/nw.jar", "sha1": "ff", "size": 4}}}}
      ]
    }"#;

    #[test]
    fn legacy_format_gets_default_jvm_args_and_native_jar() {
        let r = resolve(serde_json::from_str(LEGACY).unwrap(), None).unwrap();
        assert_eq!(r.java_component, "jre-legacy");
        assert_eq!(r.game[0], "--username");
        assert!(r.jvm.contains(&"-Djava.library.path=${natives_directory}".to_string()));
        assert_eq!(r.jvm.last().unwrap(), "${classpath}");

        assert_eq!(r.libs.len(), 1);
        assert_eq!(r.natives.len(), 1);
        assert!(r.natives[0].legacy);
        assert_eq!(r.natives[0].exclude, vec!["META-INF/".to_string()]);
        let expected = match os_name() {
            "windows" => "natives-windows",
            "osx" => "natives-osx",
            _ => "natives-linux",
        };
        assert!(r.natives[0].lib.rel.ends_with(&format!("{expected}.jar")));
    }

    #[test]
    fn generation_numbers() {
        assert_eq!(generation("1.12.2"), 12);
        assert_eq!(generation("1.21.11"), 21);
        assert!(generation("26.1") > 25);
    }

    #[test]
    fn vanilla_without_parent() {
        let r = resolve(serde_json::from_str(VANILLA).unwrap(), None).unwrap();
        assert_eq!(r.id, "1.21.11");
        assert_eq!(r.assets_id, "27");
    }

    #[test]
    fn rules_default_to_deny_when_nothing_matches() {
        let rule = |name: &str| Rule {
            action: "allow".into(),
            os: Some(OsRule { name: Some(name.into()), arch: None }),
            features: None,
        };
        assert!(allowed(&[]));
        assert!(allowed(&[rule(os_name())]));
        assert!(!allowed(&[rule("plan9")]));
    }
}
