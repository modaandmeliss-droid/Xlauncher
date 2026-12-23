use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::Serialize;

const VIEW_BYTES: u64 = 128 * 1024;
const REPORT_BYTES: u64 = 200 * 1024;

#[derive(Serialize)]
pub struct Chunk {
    pub size: u64,
    pub text: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Cause {
    pub kind: &'static str,
    pub detail: String,
}

#[derive(Serialize)]
pub struct Crash {
    pub text: String,
    pub cause: Option<Cause>,
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn fresh(path: &Path, since: Option<SystemTime>) -> bool {
    modified(path).is_some_and(|at| at >= since.unwrap_or(SystemTime::UNIX_EPOCH))
}

fn source(dir: &Path, since: Option<SystemTime>) -> PathBuf {
    let latest = dir.join("logs").join("latest.log");
    if fresh(&latest, since) {
        latest
    } else {
        dir.join("launcher.log")
    }
}

fn tail(path: &Path, max: u64) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = fs::File::open(path)?;
        let start = file.metadata()?.len().saturating_sub(max);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(max).read_to_end(&mut bytes)?;
        if start > 0 {
            let skip = bytes.iter().position(|b| *b == b'\n').map_or(0, |i| i + 1);
            bytes.drain(..skip);
        }
        Ok(bytes)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}

pub fn read(dir: &Path, since: Option<SystemTime>, known: u64) -> Option<Chunk> {
    let path = source(dir, since);
    let size = fs::metadata(&path).map_or(0, |m| m.len());
    (size != known).then(|| Chunk { size, text: tail(&path, VIEW_BYTES) })
}

fn crash_file(dir: &Path, since: Option<SystemTime>) -> Option<PathBuf> {
    let reports = fs::read_dir(dir.join("crash-reports")).into_iter().flatten();
    let native = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| {
        e.file_name().to_string_lossy().starts_with("hs_err_pid")
    });
    reports
        .flatten()
        .chain(native)
        .map(|e| e.path())
        .filter(|p| fresh(p, since))
        .max_by_key(|p| modified(p))
}

fn between<'a>(line: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = &line[line.find(open)? + open.len()..];
    Some(&rest[..rest.find(close)?])
}

pub fn diagnose(text: &str) -> Option<Cause> {
    let rules: [(&str, &[&str]); 8] = [
        ("memory", &["java.lang.OutOfMemoryError", "Could not reserve enough space"]),
        ("java", &["UnsupportedClassVersionError", "Unrecognized VM option"]),
        ("duplicate", &["DuplicateModsFoundException", "Found duplicate mods", "duplicate mod"]),
        ("missing", &["which is missing", "Incompatible mods found", "Missing or unsupported mandatory dependencies"]),
        ("mixin", &["Mixin apply for mod", "Mixin transformation of", "MixinApplyError", "InvalidInjectionException"]),
        ("graphics", &["GLFW error 65542", "does not appear to support OpenGL", "Pixel format not accelerated"]),
        ("driver", &["EXCEPTION_ACCESS_VIOLATION"]),
        ("incompatible", &["java.lang.NoSuchMethodError", "java.lang.NoSuchFieldError", "java.lang.NoClassDefFoundError"]),
    ];
    let (kind, line) = rules.iter().find_map(|(kind, needles)| {
        text.lines().find(|l| needles.iter().any(|n| l.contains(n))).map(|l| (*kind, l))
    })?;
    let detail = match kind {
        "mixin" => text
            .lines()
            .find_map(|l| between(l, "Mixin apply for mod ", " failed"))
            .or_else(|| text.lines().find_map(|l| between(l, " from mod ", " ")))
            .unwrap_or_default()
            .to_string(),
        "missing" => text
            .lines()
            .find(|l| l.contains("which is missing") || l.contains("requires"))
            .unwrap_or(line)
            .trim()
            .to_string(),
        "memory" | "graphics" => String::new(),
        _ => line.trim().to_string(),
    };
    Some(Cause { kind, detail: detail.chars().take(300).collect() })
}

fn scrub(text: String) -> String {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    if home.len() < 4 {
        return text;
    }
    text.replace(&home, "~").replace(&home.replace('\\', "/"), "~")
}

pub fn crash(dir: &Path, since: Option<SystemTime>) -> Crash {
    let log = tail(&source(dir, since), REPORT_BYTES);
    let report = crash_file(dir, since).map(|p| tail(&p, REPORT_BYTES));
    let cause = report.as_deref().and_then(diagnose).or_else(|| diagnose(&log));
    let text = report.unwrap_or_else(|| tail(&source(dir, since), VIEW_BYTES));
    Crash { text: scrub(text), cause }
}

pub fn bundle(header: &str, dir: &Path, since: Option<SystemTime>) -> String {
    let mut mods: Vec<String> = fs::read_dir(dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    mods.sort();
    let report = crash_file(dir, since).map(|p| tail(&p, REPORT_BYTES)).unwrap_or_default();
    let log = tail(&source(dir, since), REPORT_BYTES);
    scrub(format!(
        "{header}\n\n== Mods ({}) ==\n{}\n\n== Crash report ==\n{report}\n\n== Log ==\n{log}",
        mods.len(),
        mods.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::diagnose;

    #[test]
    fn finds_the_mod_behind_a_mixin_crash() {
        let cause = diagnose("x\nMixin apply for mod sodium failed sodium.mixins.json").unwrap();
        assert_eq!((cause.kind, cause.detail.as_str()), ("mixin", "sodium"));
    }

    #[test]
    fn recognizes_memory_and_ignores_clean_logs() {
        assert_eq!(diagnose("java.lang.OutOfMemoryError: Java heap space").unwrap().kind, "memory");
        assert!(diagnose("[Render thread/INFO]: Stopping!").is_none());
    }
}
