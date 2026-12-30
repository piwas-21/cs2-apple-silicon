//! Darwin libarchive and CommonCrypto. Extract only regular files to a new
//! private tree. No archive-supplied path is ever passed to an extractor.
use crate::Result;
use std::{
    collections::HashSet,
    ffi::{c_char, c_int, c_void, CStr},
    fs::{self, File, OpenOptions},
    io::{Read, Seek, Write},
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
    path::{Component, Path},
};

type Ptr = *mut c_void;
#[link(name = "archive")]
extern "C" {
    fn archive_read_new() -> Ptr;
    fn archive_read_free(a: Ptr) -> c_int;
    fn archive_read_support_filter_xz(a: Ptr) -> c_int;
    fn archive_read_support_filter_gzip(a: Ptr) -> c_int;
    fn archive_read_support_format_tar(a: Ptr) -> c_int;
    fn archive_read_open_fd(a: Ptr, fd: c_int, bs: usize) -> c_int;
    fn archive_read_next_header(a: Ptr, entry: *mut Ptr) -> c_int;
    fn archive_entry_pathname(e: Ptr) -> *const c_char;
    fn archive_entry_size(e: Ptr) -> i64;
    fn archive_entry_filetype(e: Ptr) -> u16;
    fn archive_entry_perm(e: Ptr) -> u16;
    fn archive_entry_hardlink(e: Ptr) -> *const c_char;
    fn archive_entry_symlink(e: Ptr) -> *const c_char;
    fn archive_read_data(a: Ptr, buf: Ptr, n: usize) -> isize;
    fn CC_SHA256_Init(c: Ptr) -> c_int;
    fn CC_SHA256_Update(c: Ptr, data: *const u8, len: u32) -> c_int;
    fn CC_SHA256_Final(d: *mut u8, c: Ptr) -> c_int;
}
pub fn digest(f: &mut File) -> Result<String> {
    f.rewind()?;
    // Darwin CC_SHA256_CTX holds two counters, 8 hash words, 16 data words and a count.
    let mut ctx = [0u64; 16];
    let c = ctx.as_mut_ptr().cast();
    let mut out = [0u8; 32];
    let mut block = vec![0; 256 * 1024];
    unsafe {
        if CC_SHA256_Init(c) != 1 {
            return Err("Cannot start checksum.".into());
        }
        loop {
            let n = f.read(&mut block)?;
            if n == 0 {
                break;
            }
            if CC_SHA256_Update(c, block.as_ptr(), n as u32) != 1 {
                return Err("Checksum failed.".into());
            }
        }
        if CC_SHA256_Final(out.as_mut_ptr(), c) != 1 {
            return Err("Checksum failed.".into());
        }
    }
    f.rewind()?;
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}
struct Reader(Ptr);
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            archive_read_free(self.0);
        }
    }
}
pub const LIBS: &str = include_str!("libraries.tsv");
const ABIS: [&str; 2] = ["x86_64-windows", "i386-windows"];
const DLLS: [&str; 4] = ["d3d11.dll", "d3d10core.dll", "dxgi.dll", "winemetal.dll"];
#[derive(Copy, Clone)]
pub enum Kind {
    Wine,
    Support(&'static str),
    Metal,
}
fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\n', '\r'])
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}
fn targets(kind: Kind, name: &str) -> Result<Vec<String>> {
    match kind {
        Kind::Wine => {
            let rel = name
                .strip_prefix("wswine.bundle/")
                .filter(|s| safe(s))
                .ok_or("Unexpected Wine file path.")?;
            Ok(vec![rel.to_string()])
        }
        Kind::Support(base) => Ok(LIBS
            .lines()
            .filter_map(|row| {
                let mut fields = row.split('\t');
                let input = fields.next()?;
                let output = fields.next()?;
                (name.strip_prefix(base) == Some(input)).then(|| format!("lib/{output}"))
            })
            .collect()),
        Kind::Metal => {
            let Some(file) = name.strip_prefix("v0.81/") else {
                return Ok(vec![]);
            };
            if file == "x86_64-unix/winemetal.so"
                || ABIS
                    .iter()
                    .any(|abi| DLLS.iter().any(|dll| file == format!("{abi}/{dll}")))
            {
                Ok(vec![format!("lib/wine/{file}")])
            } else {
                Ok(vec![])
            }
        }
    }
}
fn regular(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_file())
}
pub fn verify_libs(root: &Path) -> Result<()> {
    for line in LIBS.lines() {
        let row: Vec<_> = line.split('\t').collect();
        let p = root.join("lib").join(row[1]);
        if !regular(&p) || digest(&mut File::open(p)?)? != row[2] {
            return Err(format!("Invalid library {}. Run Repair.", row[1]).into());
        }
    }
    Ok(())
}
pub fn unpack(mut file: File, root: &Path, kind: Kind) -> Result<()> {
    file.rewind()?;
    // The reader borrows the descriptor. Entry strings are consumed before
    // advancing the reader and data goes into a bounded Rust-owned buffer.
    unsafe {
        let reader = Reader(archive_read_new());
        let a = reader.0;
        if a.is_null()
            || archive_read_support_filter_xz(a) != 0
            || archive_read_support_filter_gzip(a) != 0
            || archive_read_support_format_tar(a) != 0
            || archive_read_open_fd(a, file.as_raw_fd(), 65536) != 0
        {
            return Err("Cannot read the runtime archive.".into());
        }
        let mut seen = HashSet::new();
        let mut total = 0u64;
        let mut buf = vec![0u8; 131072];
        for i in 0..=60000 {
            let mut entry = std::ptr::null_mut();
            match archive_read_next_header(a, &mut entry) {
                1 => break,
                0 if i < 60000 && !entry.is_null() => (),
                _ => return Err("Damaged archive or too many files.".into()),
            }
            let raw = archive_entry_pathname(entry);
            if raw.is_null() {
                return Err("Missing archive path.".into());
            }
            let name = CStr::from_ptr(raw).to_str()?;
            if archive_entry_filetype(entry) == 0o040000 {
                continue;
            }
            let names = targets(kind, name)?;
            if names.is_empty() {
                continue;
            }
            if archive_entry_filetype(entry) != 0o100000
                || !archive_entry_hardlink(entry).is_null()
                || !archive_entry_symlink(entry).is_null()
            {
                return Err("Unexpected link in runtime.".into());
            }
            let size = archive_entry_size(entry);
            if !(0..=256 * 1024 * 1024).contains(&size) {
                return Err("Invalid member size.".into());
            }
            total += size as u64;
            if total > 2 * 1024 * 1024 * 1024 {
                return Err("Runtime archive is too large.".into());
            }
            let mut files = vec![];
            for target in names {
                if !safe(&target) || !seen.insert(target.clone()) {
                    return Err("Invalid or duplicate archive target.".into());
                }
                let dest = root.join(&target);
                let mut parent = root.to_owned();
                for component in Path::new(&target).parent().unwrap().components() {
                    parent.push(component);
                    if !parent.try_exists()? {
                        fs::create_dir(&parent)?
                    }
                    if !parent.symlink_metadata()?.is_dir() {
                        return Err("Unexpected link in the staged runtime.".into());
                    }
                }
                // DXMT deliberately replaces regular files from this just-extracted Wine tree.
                if matches!(kind, Kind::Metal) && regular(&dest) {
                    fs::remove_file(&dest)?
                }
                let mode = if archive_entry_perm(entry) & 0o111 != 0 {
                    0o700
                } else {
                    0o600
                };
                files.push(
                    OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .mode(mode)
                        .open(dest)?,
                );
            }
            let mut written = 0;
            loop {
                let n = archive_read_data(a, buf.as_mut_ptr().cast(), buf.len());
                if n == 0 {
                    break;
                }
                if n < 0 || written + n as i64 > size {
                    return Err("Damaged archive member.".into());
                }
                for f in &mut files {
                    f.write_all(&buf[..n as usize])?
                }
                written += n as i64;
            }
            if written != size {
                return Err("Incomplete runtime file.".into());
            }
        }
        match kind {
            Kind::Wine
                if !["bin/wine", "bin/wineserver", "share/wine/wine.inf"]
                    .iter()
                    .all(|n| seen.contains(*n)) =>
            {
                Err("Incomplete Wine engine.".into())
            }
            Kind::Metal if seen.len() != 9 => Err("Incomplete DXMT release.".into()),
            Kind::Support(_) if seen.len() != LIBS.lines().count() => {
                Err("Missing support libraries.".into())
            }
            Kind::Support(_) => verify_libs(root),
            _ => Ok(()),
        }
    }
}
pub fn hash_bytes(input: &[u8]) -> Result<String> {
    let mut ctx = [0u64; 16];
    let c = ctx.as_mut_ptr().cast();
    let mut out = [0u8; 32];
    unsafe {
        if CC_SHA256_Init(c) != 1
            || CC_SHA256_Update(c, input.as_ptr(), u32::try_from(input.len())?) != 1
            || CC_SHA256_Final(out.as_mut_ptr(), c) != 1
        {
            return Err("Checksum failed.".into());
        }
    }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn containment() {
        for p in [
            "../other",
            "/outside",
            "wswine.bundle/../file",
            "wswine.bundle//outside",
            "wswine.bundle/./",
            "wswine.bundle/a:b",
        ] {
            assert!(targets(Kind::Wine, p).is_err())
        }
        assert_eq!(
            targets(Kind::Wine, "wswine.bundle/bin/wine").unwrap(),
            ["bin/wine"]
        );
        assert!(targets(Kind::Metal, "v0.81/x86_64-windows/evil.dll")
            .unwrap()
            .is_empty());
    }
    #[test]
    fn mapping() {
        assert_eq!(LIBS.lines().count(), 39);
        for row in LIBS.lines() {
            let r: Vec<_> = row.split('\t').collect();
            assert_eq!(r.len(), 3);
            assert_eq!(r[2].len(), 64);
            assert!(safe(r[1]));
            assert!(!r[1].contains('/'))
        }
        assert_eq!(
            targets(Kind::Support("lib/"), "lib/libbz2.1.0.8.dylib")
                .unwrap()
                .len(),
            2
        );
    }
}
