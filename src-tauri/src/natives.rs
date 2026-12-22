use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use rayon::prelude::*;

use crate::error::{Error, Result};

fn zip_err(e: zip::result::ZipError) -> Error {
    Error::Msg(format!("bad natives jar: {e}"))
}

pub fn extract_all(jars: &[(PathBuf, Vec<String>)], dest: &Path) -> Result<()> {
    let marker = dest.join(".extracted");
    let stamp = jars.iter().map(|(jar, _)| jar.to_string_lossy()).collect::<Vec<_>>().join("\n");
    if fs::read_to_string(&marker).is_ok_and(|saved| saved == stamp) {
        return Ok(());
    }
    jars.par_iter().try_for_each(|(jar, exclude)| extract(jar, dest, exclude))?;
    fs::write(&marker, stamp)?;
    Ok(())
}

pub fn extract(jar: &Path, dest: &Path, exclude: &[String]) -> Result<()> {
    let mut archive = zip::ZipArchive::new(fs::File::open(jar)?).map_err(zip_err)?;
    fs::create_dir_all(dest)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(zip_err)?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let name = rel.to_string_lossy().replace('\\', "/");
        if entry.is_dir() || exclude.iter().any(|x| name.starts_with(x.as_str())) {
            continue;
        }
        let target = dest.join(&rel);
        if fs::metadata(&target).map(|m| m.len() == entry.size()).unwrap_or(false) {
            continue;
        }
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut out = fs::File::create(&target)?;
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;
        io::Write::write_all(&mut out, &buf)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extracts_libraries_and_skips_excluded_and_unsafe_paths() {
        let dir = std::env::temp_dir().join(format!("xlauncher-natives-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("n.jar");

        let mut w = zip::ZipWriter::new(fs::File::create(&jar).unwrap());
        let opts = SimpleFileOptions::default();
        for (name, body) in [("lwjgl.dll", "dll"), ("META-INF/MANIFEST.MF", "m"), ("../evil.dll", "x"), ("sub/a.so", "so")] {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();

        let out = dir.join("natives");
        extract(&jar, &out, &["META-INF/".to_string()]).unwrap();
        extract(&jar, &out, &["META-INF/".to_string()]).unwrap();

        assert_eq!(fs::read_to_string(out.join("lwjgl.dll")).unwrap(), "dll");
        assert_eq!(fs::read_to_string(out.join("sub/a.so")).unwrap(), "so");
        assert!(!out.join("META-INF").exists());
        assert!(!dir.join("evil.dll").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn marker_skips_repeated_extraction() {
        let dir = std::env::temp_dir().join(format!("xlauncher-marker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("n.jar");
        let mut w = zip::ZipWriter::new(fs::File::create(&jar).unwrap());
        w.start_file("lwjgl.dll", SimpleFileOptions::default()).unwrap();
        w.write_all(b"dll").unwrap();
        w.finish().unwrap();

        let out = dir.join("natives");
        let jars = vec![(jar, Vec::new())];
        extract_all(&jars, &out).unwrap();
        assert!(out.join(".extracted").is_file());
        fs::remove_file(out.join("lwjgl.dll")).unwrap();
        extract_all(&jars, &out).unwrap();
        assert!(!out.join("lwjgl.dll").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
