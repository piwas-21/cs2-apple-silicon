//! Developer-only offline check. This binary is never included in the DMG.
pub mod archive;
pub mod download;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use download::{Source, BACKUP, PRIMARY};
use std::{
    fs::{self, DirBuilder, File},
    os::unix::fs::DirBuilderExt,
    path::Path,
};

fn verify(source: &Source, path: &Path, dest: &Path) -> Result<()> {
    let mut file = File::open(path)?;
    if archive::digest(&mut file)? != source.sha {
        return Err(format!("Unrecognized {}", source.name()).into());
    }
    DirBuilder::new().mode(0o700).create(dest)?;
    archive::unpack(file, dest, archive::Kind::Support(source.root))
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("Supply the local Wine Devel and Wine Staging 11.23 archive paths.".into());
    }
    let dir = std::env::temp_dir().join(format!("cs2kit-inventory-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&dir)?;
    let result = verify(&PRIMARY, Path::new(&args[0]), &dir.join("devel"))
        .and_then(|_| verify(&BACKUP, Path::new(&args[1]), &dir.join("staging")));
    fs::remove_dir_all(dir)?;
    result?;
    print!("{}", archive::LIBS);
    Ok(())
}
