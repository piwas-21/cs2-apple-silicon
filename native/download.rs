//! Verified cache, availability-only fallback. All sources are compile-time pins.
use crate::{archive::digest, Result};
use std::{
    fs::{self, File, OpenOptions},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
};
pub struct Source {
    pub url: &'static str,
    pub sha: &'static str,
    pub root: &'static str,
}
pub const ENGINE:Source=Source{
url:"https://github.com/Sikarugir-App/Engines/releases/download/v1.0/WS12WineSikarugir10.0_6.tar.xz",
sha:"9da7ee0cbf386522f3a9906943726d9c3c125dbbd9ab120e3cde80e88d6091b2",
root:""};
pub const PRIMARY:Source=Source{
url:"https://github.com/Gcenx/macOS_Wine_builds/releases/download/11.23/wine-devel-11.23-macos-x64.tar.xz",
sha:"65b8b5c9a3efce2c9048e3f1210d2e16800266fd641b4ed608a74332fad23a40",
root:"Wine Devel.app/Contents/Resources/wine/lib/"};
pub const BACKUP:Source=Source{
url:"https://github.com/Gcenx/macOS_Wine_builds/releases/download/11.23/wine-staging-11.23-macos-x64.tar.xz",
sha:"a0ed1eb91bdb90e255c62c4ad60521ac4b7b88bbb8759775c61d8921ef5eed63",
root:"Wine Staging.app/Contents/Resources/wine/lib/"};
pub const DXMT: Source = Source {
    url: "https://github.com/3Shain/DXMT/releases/download/v0.80/dxmt-v0.80-builtin.tar.gz",
    sha: "8f260e36b5739e68f3bad613381441385c4dc7b85b78ba8de653d5a6a264529d",
    root: "",
};
pub const STEAM: Source = Source {
    url: "https://cdn.cloudflare.steamstatic.com/client/installer/SteamSetup.exe",
    sha: "7d3654531c32d941b8cae81c4137fc542172bfa9635f169cb392f245a0a12bcb",
    root: "",
};
impl Source {
    pub fn name(&self) -> &'static str {
        self.url.rsplit('/').next().unwrap()
    }
    fn cached(&self, dir: &Path) -> Result<Option<File>> {
        let path = dir.join(self.name());
        if let Ok(meta) = path.symlink_metadata() {
            if !meta.is_file() {
                return Err("Unexpected cache link or directory.".into());
            }
            let mut file = File::open(&path)?;
            if digest(&mut file)? == self.sha {
                return Ok(Some(file));
            }
        }
        Ok(None)
    }
    fn fetch(&self, dir: &Path) -> Result<Option<File>> {
        let tmp = dir.join("partial");
        if tmp.symlink_metadata().is_ok() {
            fs::remove_file(&tmp)?
        }
        let mut file = OpenOptions::new()
            .create_new(true)
            .mode(0o600)
            .read(true)
            .write(true)
            .open(&tmp)?;
        // First flag disables .curlrc. A file descriptor keeps curl away from cache paths.
        let status = Command::new("/usr/bin/curl")
            .args([
                "-q",
                "--fail",
                "--silent",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-filesize",
                "384000000",
                "--retry",
                "2",
                "--connect-timeout",
                "20",
                "--max-time",
                "900",
                self.url,
            ])
            .stdout(file.try_clone()?)
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            fs::remove_file(tmp)?;
            return Ok(None);
        }
        if digest(&mut file)? != self.sha {
            fs::remove_file(tmp)?;
            return Err(format!("{} changed or is damaged. Nothing was installed from it. Check for a newer CS2Kit release.",self.name()).into());
        }
        file.sync_all()?;
        fs::rename(tmp, dir.join(self.name()))?;
        Ok(Some(file))
    }
    pub fn get(&self, dir: &Path) -> Result<File> {
        if let Some(f) = self.cached(dir)? {
            return Ok(f);
        }
        self.fetch(dir)?.ok_or_else(|| {
            format!(
                "Could not download {}. Check your connection and try again.",
                self.name()
            )
            .into()
        })
    }
}
pub fn support(dir: &Path) -> Result<(File, &'static str)> {
    for s in [&PRIMARY, &BACKUP] {
        if let Some(f) = s.cached(dir)? {
            return Ok((f, s.root));
        }
    }
    for s in [&PRIMARY, &BACKUP] {
        if let Some(f) = s.fetch(dir)? {
            return Ok((f, s.root));
        }
    }
    Err("Both library sources are unavailable. Check your connection or try later.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_is_content_checked() {
        let dir = std::env::temp_dir().join(format!("cs2kit-download-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let fixture = Source {
            url: "https://example.invalid/fixture",
            root: "",
            sha: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let p = dir.join("fixture");
        fs::write(&p, b"abc").unwrap();
        assert!(fixture.cached(&dir).unwrap().is_some());
        fs::write(&p, b"changed").unwrap();
        assert!(fixture.cached(&dir).unwrap().is_none());
        fs::remove_file(&p).unwrap();
        std::os::unix::fs::symlink(&dir, &p).unwrap();
        assert!(fixture.cached(&dir).is_err());
        fs::remove_dir_all(dir).unwrap()
    }
    #[test]
    fn all_sources_pinned() {
        for s in [&ENGINE, &PRIMARY, &BACKUP, &DXMT, &STEAM] {
            assert!(s.url.starts_with("https://"));
            assert_eq!(s.sha.len(), 64);
            assert!(s.sha.bytes().all(|b| b.is_ascii_hexdigit()))
        }
    }
}
