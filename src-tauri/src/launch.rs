use std::{collections::HashMap, fs::File, path::Path, process::Stdio};

use tokio::process::Command;

use crate::{
    error::Result,
    install::Prepared,
    store::{Account, Instance, Settings, Store},
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const TUNED_GC: [&str; 11] = [
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=50",
    "-XX:+DisableExplicitGC",
    "-XX:G1NewSizePercent=25",
    "-XX:G1MaxNewSizePercent=45",
    "-XX:G1HeapRegionSize=16M",
    "-XX:G1ReservePercent=20",
    "-XX:InitiatingHeapOccupancyPercent=20",
    "-XX:+PerfDisableSharedMem",
];

fn substitute(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(arg.len());
    let mut rest = arg;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        match rest[start..].find('}') {
            Some(end) => {
                let key = &rest[start + 2..start + end];
                out.push_str(vars.get(key).map_or("", String::as_str));
                rest = &rest[start + end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn game_dir(store: &Store, inst: &Instance) -> std::path::PathBuf {
    store.instance_dir(&inst.id)
}

pub fn build(
    store: &Store,
    inst: &Instance,
    account: &Account,
    settings: &Settings,
    prep: &Prepared,
    agent: Option<&str>,
) -> Result<Command> {
    let dir = game_dir(store, inst);
    let natives = store.dir("versions").join(&prep.resolved.id).join("natives");
    std::fs::create_dir_all(dir.join("mods"))?;
    std::fs::create_dir_all(&natives)?;

    let libraries = store.dir("libraries");
    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = prep
        .resolved
        .libs
        .iter()
        .map(|l| libraries.join(&l.rel))
        .chain(std::iter::once(prep.client_jar.clone()))
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(sep);

    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", account.name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", "0".into()),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("user_type", "legacy".into()),
        ("user_properties", "{}".into()),
        ("auth_session", format!("token:0:{}", account.uuid)),
        ("version_name", prep.resolved.id.clone()),
        ("version_type", "release".into()),
        ("game_directory", dir.to_string_lossy().into_owned()),
        ("assets_root", store.dir("assets").to_string_lossy().into_owned()),
        ("assets_index_name", prep.resolved.assets_id.clone()),
        ("natives_directory", natives.to_string_lossy().into_owned()),
        ("library_directory", libraries.to_string_lossy().into_owned()),
        ("classpath_separator", sep.into()),
        ("launcher_name", "XLauncher".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", classpath),
    ]);

    let ram = inst.ram_mb.unwrap_or(settings.ram_mb).max(1024);
    let mut args: Vec<String> = vec![format!("-Xmx{ram}M")];
    args.extend(agent.map(str::to_string));
    let own_gc = settings
        .extra_jvm_args
        .split_whitespace()
        .any(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"));
    if settings.optimized_jvm && !own_gc {
        args.push(format!("-Xms{}M", ram / 2));
        args.extend(TUNED_GC.iter().map(|s| s.to_string()));
    }
    args.extend(settings.extra_jvm_args.split_whitespace().map(str::to_string));
    args.extend(inst.options.jvm_args.split_whitespace().map(str::to_string));
    args.extend(prep.resolved.jvm.iter().map(|a| substitute(a, &vars)));
    if crate::mojang::generation(&inst.mc_version) == 17 || inst.mc_version == "1.18" {
        args.push("-Dlog4j2.formatMsgNoLookups=true".into());
    }
    args.extend(prep.log_arg.clone());
    args.push(prep.resolved.main_class.clone());
    args.extend(prep.resolved.game.iter().map(|a| substitute(a, &vars)));

    if let Some((width, height)) = inst.resolution {
        args.extend(["--width".into(), width.to_string(), "--height".into(), height.to_string()]);
    }

    let log = File::create(dir.join("launcher.log"))?;
    let mut cmd = Command::new(&prep.java);
    cmd.args(args)
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

pub fn open_folder(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(windows)]
    if crate::window::open(path) {
        return Ok(());
    }
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener).arg(path).spawn()?;
    Ok(())
}

pub fn open_target(target: &Path) -> Result<()> {
    #[cfg(windows)]
    if !crate::window::open(target) {
        crate::error::bail!("could not open {}", target.display());
    }
    #[cfg(not(windows))]
    std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(target).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_known_and_drops_unknown() {
        let vars = HashMap::from([("a", "1".to_string())]);
        assert_eq!(substitute("x${a}y${missing}z", &vars), "x1yz");
        assert_eq!(substitute("--v=${a}", &vars), "--v=1");
        assert_eq!(substitute("broken ${a", &vars), "broken ${a");
    }
}
