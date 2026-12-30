//! Runtime manifest is anchored in the app. A per-build CS2 baseline only
//! detects subsequent local changes. Steam remains the authority for game files.
use crate::{archive::digest, Result};
use std::{
    fs::{self, File},
    path::Path,
};
const PREVIEW_1: &str = "2d8d76d817a33a5321f5237ab6e3cd287e4c93ae9c7a2df80095759873d5e6e8";
const RUNTIME: &str = "5449d52e18cba3a904176cbf9ffc83e8a4edc6a946394c283237fa92142c41ba";

fn collect(root: &Path, dir: &Path, game: bool, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(root, &file, game, out)?;
            continue;
        }
        if !kind.is_file() {
            return Err("Unexpected link or device in the installation.".into());
        }
        let name = file
            .strip_prefix(root)?
            .to_str()
            .ok_or("Unsupported filename.")?;
        if name.contains(['\n', '\r']) {
            return Err("Invalid filename.".into());
        }
        if game {
            let suffix = file
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if !matches!(suffix.as_str(), "exe" | "dll" | "sys" | "so" | "dylib") {
                continue;
            }
        } else if matches!(name, ".cs2kit-runtime" | ".DS_Store") {
            continue;
        }
        out.push(name.into());
    }
    Ok(())
}
fn fingerprint(root: &Path, game: bool) -> Result<String> {
    let mut files = Vec::new();
    collect(root, root, game, &mut files)?;
    if files.is_empty() {
        return Err("No installed files available.".into());
    }
    files.sort_unstable();
    let mut manifest = String::new();
    for name in files {
        let hash = digest(&mut File::open(root.join(&name))?)?;
        manifest.push_str(&format!("{hash}  {name}\n"));
    }
    crate::archive::hash_bytes(manifest.as_bytes())
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Release {
    Preview1,
    Current,
}
pub fn runtime(root: &Path) -> Result<Release> {
    if !root.symlink_metadata()?.is_dir() {
        return Err("Unexpected runtime link.".into());
    }
    match fingerprint(root, false)?.as_str() {
        RUNTIME => Ok(Release::Current),
        PREVIEW_1 => Ok(Release::Preview1),
        _ => Err("Runtime contents changed. Choose Repair to restore the verified release.".into()),
    }
}
pub fn current(root: &Path) -> Result<()> {
    if runtime(root)? != Release::Current {
        return Err("The staged runtime does not match this release.".into());
    }
    Ok(())
}
fn field<'a>(acf: &'a str, key: &str) -> Option<&'a str> {
    acf.lines().find_map(|line| {
        let mut f = line.split('"');
        f.next()?;
        if f.next()? != key {
            return None;
        }
        f.next()?;
        f.next()
    })
}
pub fn game(root: &Path, steam: &Path) -> Result<()> {
    let path = steam.join("steamapps/appmanifest_730.acf");
    let dir = steam.join("steamapps/common/Counter-Strike Global Offensive/game/bin/win64");
    for p in [&path, &dir] {
        if !p.canonicalize()?.starts_with(steam.canonicalize()?) {
            return Err("Steam library points outside this installation.".into());
        }
    }
    let acf = fs::read_to_string(path)?;
    let id = field(&acf, "buildid")
        .filter(|s| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit()))
        .ok_or("Waiting for Steam to finish installing CS2.")?;
    if field(&acf, "appid") != Some("730") || field(&acf, "StateFlags") != Some("4") {
        return Err("Wait for Steam to finish updating CS2 and try again.".into());
    }
    let current = fingerprint(&dir, true)?;
    let path = root.join(format!("cs2-{id}.sha256"));
    match path.symlink_metadata(){
 Err(e) if e.kind()==std::io::ErrorKind::NotFound=>crate::runtime::atomic(&path,current.as_bytes()),
 Ok(m) if m.is_file()&&fs::read_to_string(path)?==current=>Ok(()),
 _=>Err("This build’s game files changed. In Steam, open CS2 Properties → Installed Files → Verify integrity.".into())
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acf_fields() {
        assert_eq!(field("\t\"buildid\"\t\"73001\"", "buildid"), Some("73001"));
        assert_eq!(field("", "appid"), None)
    }
    #[test]
    fn changed_game_is_blocked() {
        let root = std::env::temp_dir().join(format!("cs2kit-game-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let game_dir = root.join("steamapps/common/Counter-Strike Global Offensive/game/bin/win64");
        fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("cs2.exe");
        fs::write(&exe, b"test").unwrap();
        let manifest = root.join("steamapps/appmanifest_730.acf");
        fs::write(
            &manifest,
            "\"appid\" \"730\"\n\"StateFlags\" \"4\"\n\"buildid\" \"12\"",
        )
        .unwrap();
        game(&root, &root).unwrap();
        game(&root, &root).unwrap();
        fs::write(&exe, b"changed").unwrap();
        assert!(game(&root, &root).is_err());
        fs::write(
            &manifest,
            "\"appid\" \"730\"\n\"StateFlags\" \"4\"\n\"buildid\" \"../13\"",
        )
        .unwrap();
        assert!(game(&root, &root).is_err());
        fs::remove_dir_all(root).unwrap()
    }
}
