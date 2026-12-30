use crate::{
    archive::{self, Kind},
    download::{self, DXMT, ENGINE, STEAM},
    integrity::Release,
    preflight, Result,
};
use std::{
    env,
    fs::{self, DirBuilder, OpenOptions},
    io::Write,
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
pub const CLIENT: &str = "bottle/drive_c/Program Files (x86)/Steam";
const GAME: &str = "steamapps/common/Counter-Strike Global Offensive/game/bin/win64/cs2.exe";
const O_NOFOLLOW: i32 = 0x100; // Darwin <sys/fcntl.h>
const RECEIPT: &str = "active";
const METAL: &str = "lib/wine/x86_64-windows/winemetal.dll";
pub type Progress<'a> = &'a dyn Fn(u8, &str);

#[derive(Clone)]
pub struct Kit {
    pub home: PathBuf,
    pub root: PathBuf,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Install,
    Open,
    Play { log: bool, cap: bool },
    Practice,
    Report,
    Stop,
    Rollback,
    Check,
}
impl Action {
    fn logging(self) -> bool {
        matches!(self, Self::Practice | Self::Play { log: true, .. })
    }
}
fn game_args(action: Action, low: bool) -> Vec<&'static str> {
    let mut args = vec![
        "-applaunch",
        "730",
        "-novid",
        "-nojoy",
        "-windowed",
        "-w",
        if low { "1280" } else { "1920" },
        "-h",
        if low { "720" } else { "1080" },
    ];
    if action.logging() {
        args.push("-condebug");
    }
    if matches!(action, Action::Play { cap: true, .. } | Action::Practice) {
        args.extend(["+fps_max", "60", "+fps_max_ui", "60"]);
    }
    if action == Action::Practice {
        args.extend([
            "-noborder",
            "+game_type",
            "0",
            "+game_mode",
            "0",
            "+bot_join_after_player",
            "0",
            "+sv_lan",
            "1",
            "+map",
            "de_dust2",
        ]);
    }
    args
}
fn plain(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_file())
}
fn directory(p: &Path) -> Result<()> {
    if !p.try_exists()? {
        DirBuilder::new().mode(0o700).create(p)?
    }
    if !p.symlink_metadata()?.is_dir() {
        return Err("Expected a private folder, found a link or file.".into());
    }
    Ok(())
}
fn check_shader_cache(path: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    for file in fs::read_dir(path)? {
        let meta = file?.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 {
            return Err(
                "Unexpected shader cache entry. Check the CS2Kit Mac shaders folder.".into(),
            );
        }
    }
    Ok(())
}
fn contained(root: &Path, path: &Path) -> Result<()> {
    if !path.canonicalize()?.starts_with(root.canonicalize()?) {
        return Err("A folder points outside this installation. Check your Steam library.".into());
    }
    Ok(())
}
fn slot(name: &str) -> bool {
    name.strip_prefix("runtime-")
        .is_some_and(|s| s.len() <= 24 && !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension("installing");
    if temp.symlink_metadata().is_ok() {
        fs::remove_file(&temp)?
    }
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    fs::rename(temp, path)?;
    Ok(())
}
fn status(mut cmd: Command, timeout: u64, problem: &str) -> Result<()> {
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait()? {
            return if s.success() {
                Ok(())
            } else {
                Err(format!("{problem} ({s}).").into())
            };
        }
        if start.elapsed().as_secs() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{problem} Timed out. Quit Steam and retry.").into());
        }
        std::thread::sleep(Duration::from_millis(150))
    }
}
fn direct() -> bool {
    if env::vars_os().any(|(k, v)| {
        matches!(
            k.to_string_lossy().to_ascii_lowercase().as_str(),
            "http_proxy" | "https_proxy" | "all_proxy"
        ) && !v.is_empty()
    }) {
        return false;
    }
    preflight::query("/usr/sbin/scutil", &["--proxy"]).is_some_and(|s| {
        s.contains("<dictionary>")
            && !s
                .lines()
                .any(|l| l.contains("Enable") && l.trim_end().ends_with(": 1"))
    })
}
fn idle() -> Result<()> {
    let names = preflight::query("/bin/ps", &["-axww", "-o", "comm="])
        .ok_or("Could not check running games.")?;
    if names.lines().any(|n| {
        matches!(
            n.trim()
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "steam.exe" | "cs2.exe" | "steamwebhelper.exe"
        )
    }) {
        return Err("Quit Windows Steam and CS2 before installing, repairing or restoring.".into());
    }
    Ok(())
}
fn quiet(cmd: &mut Command) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}
struct Pending(PathBuf);
impl Pending {
    fn keep(mut self) {
        self.0.clear()
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

impl Kit {
    pub fn new(home: PathBuf) -> Self {
        let root = home.join("Library/Application Support/CS2Kit Mac");
        Self { home, root }
    }
    pub fn steam(&self) -> PathBuf {
        self.root.join(CLIENT).join("Steam.exe")
    }
    pub fn game(&self) -> bool {
        let path = self.root.join(CLIENT).join(GAME);
        plain(&path) && contained(&self.root, &path).is_ok()
    }
    fn slots(&self) -> Vec<String> {
        let path = self.root.join(RECEIPT);
        if !plain(&path) {
            return vec![];
        }
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .take(2)
            .take_while(|n| slot(n))
            .map(String::from)
            .collect()
    }
    fn active(&self) -> Option<PathBuf> {
        self.slots().first().map(|n| self.root.join(n))
    }
    pub fn previous(&self) -> bool {
        self.slots().len() == 2
    }
    pub fn installed(&self) -> bool {
        self.active().is_some_and(|r| plain(&r.join("bin/wine")))
            && plain(&self.steam())
            && plain(&self.root.join("bottle/system.reg"))
    }
    fn activate(&self, name: &str) -> Result<()> {
        if !slot(name) {
            return Err("Invalid runtime name.".into());
        }
        let old = self.slots();
        let previous = old.first().map_or("", String::as_str);
        atomic(
            &self.root.join(RECEIPT),
            format!("{name}\n{previous}\n").as_bytes(),
        )?;
        // Only remove an obsolete, app-created runtime after successful activation.
        if let Some(stale) = old.get(1) {
            let path = self.root.join(stale);
            if stale != name
                && stale != previous
                && plain(&path.join(".cs2kit-runtime"))
                && path.symlink_metadata().is_ok_and(|m| m.is_dir())
            {
                let _ = fs::remove_dir_all(path);
            }
        }
        Ok(())
    }
    fn wine(&self, rt: &Path, exe: &str) -> Command {
        let mut cmd = Command::new(rt.join("bin").join(exe));
        cmd.env("HOME", &self.home)
            .env("WINEPREFIX", self.root.join("bottle"))
            .env("CX_ROOT", rt)
            .env("DYLD_FALLBACK_LIBRARY_PATH", rt.join("lib"))
            .env(
                "PATH",
                format!("{}/bin:/usr/bin:/bin:/usr/sbin:/sbin", rt.display()),
            )
            .env("WINEDEBUG", "-all")
            .env("WINEMSYNC", "1")
            .env("WINEESYNC", "0")
            .env("DXMT_SHADER_CACHE", "1")
            .env("DXMT_SHADER_CACHE_PATH", self.root.join("shaders"))
            .env("MTL_HUD_ENABLED", "0")
            .env_remove("WINEDLLOVERRIDES")
            .env_remove("WINELOADER")
            .env_remove("WINESERVER")
            .current_dir(&self.root);
        quiet(&mut cmd);
        cmd
    }
    fn call(&self, rt: &Path, args: &[&str], seconds: u64, err: &str) -> Result<()> {
        let mut cmd = self.wine(rt, "wine");
        cmd.args(args);
        status(cmd, seconds, err)
    }
    fn inspect(&self, rt: &Path) -> Result<Release> {
        if !rt.symlink_metadata()?.is_dir() {
            return Err("Unexpected runtime link.".into());
        }
        contained(&self.root, rt)?;
        for n in [
            "bin/wine",
            "bin/wineserver",
            METAL,
            "lib/wine/x86_64-unix/winemetal.so",
            "lib/wine/x86_64-windows/d3d11.dll",
        ] {
            let p = rt.join(n);
            if !plain(&p) {
                return Err("Incomplete runtime. Choose Repair.".into());
            }
            contained(rt, &p)?;
        }
        let release = crate::integrity::runtime(rt)?;
        self.call(
            rt,
            &["--version"],
            20,
            "Cannot run Wine. Check Rosetta and choose Repair",
        )?;
        Ok(release)
    }
    fn wait_idle(&self) -> Result<()> {
        idle()?;
        if let Some(active) = self.active() {
            // Wine may still be flushing its registry after the Steam window closes.
            // Never execute binaries from a damaged installation to repair it.
            if active.symlink_metadata().is_ok_and(|m| m.is_dir())
                && crate::integrity::runtime(&active).is_ok()
            {
                let mut wait = self.wine(&active, "wineserver");
                wait.arg("-w");
                status(
                    wait,
                    60,
                    "Wait for Windows apps to close before changing runtime",
                )?;
            }
        }
        Ok(())
    }
    fn stage_runtime(&self, rt: &Path, cache: &Path, report: Progress) -> Result<()> {
        // A verified installed slot can repair the app even if both upstream
        // archives disappear. Never share writable files with the rollback slot.
        report(4, "Checking for a verified local runtime");
        let mut legacy = None;
        for slot in self.slots() {
            let source = self.root.join(slot);
            match crate::integrity::runtime(&source) {
                Ok(Release::Current) => {
                    report(35, "Preparing a fresh runtime from verified local files");
                    copy_tree(&source, rt, &mut (2 << 30))?;
                    return crate::integrity::current(rt);
                }
                Ok(Release::Preview1) => legacy = Some(source),
                Err(_) => continue,
            }
        }
        if let Some(source) = legacy {
            report(
                30,
                "Keeping verified Wine files and upgrading graphics support",
            );
            copy_tree(&source, rt, &mut (2 << 30))?;
            archive::unpack(DXMT.get(cache)?, rt, Kind::Metal)?;
            return crate::integrity::current(rt);
        }
        report(6, "Downloading and verifying Wine 10");
        let wine = ENGINE.get(cache)?;
        report(
            22,
            &format!(
                "Verifying {} Mac support libraries",
                archive::LIBS.lines().count()
            ),
        );
        let (libs, source) = download::support(cache)?;
        report(38, "Verifying DXMT 0.81");
        let dxmt = DXMT.get(cache)?;
        report(48, "Preparing a private copy of Wine");
        archive::unpack(wine, rt, Kind::Wine)?;
        archive::unpack(libs, rt, Kind::Support(source))?;
        report(63, "Installing Metal graphics support");
        archive::unpack(dxmt, rt, Kind::Metal)?;
        crate::integrity::current(rt)
    }
    fn install(&self, report: Progress, proxy: bool) -> Result<String> {
        self.wait_idle()?;
        let cache = self.root.join("downloads");
        directory(&cache)?;
        let name = format!(
            "runtime-{}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        );
        let rt = self.root.join(&name);
        DirBuilder::new().mode(0o700).create(&rt)?;
        let pending = Pending(rt.clone());
        self.stage_runtime(&rt, &cache, report)?;
        let installer = if !plain(&self.steam()) {
            report(65, "Verifying the Steam installer");
            Some(STEAM.get(&cache)?)
        } else {
            None
        };
        self.inspect(&rt)?;
        atomic(
            &rt.join(".cs2kit-runtime"),
            b"sikarugir-10 dxmt-0.81 support-11.23\n",
        )?;
        let prefix = self.root.join("bottle");
        directory(&prefix)?;
        let fresh = !plain(&prefix.join("system.reg"));
        self.wait_idle()?;
        if plain(&self.steam()) {
            self.check_client()?
        }
        report(71, "Preparing the Windows Steam environment");
        // Never discard a runtime once a Wine process could be using it.
        pending.keep();
        if fresh {
            self.call(&rt, &["wineboot", "--init"], 600, "Wine setup failed")?;
        }
        for (key, n, v) in [
            (r"HKCU\Software\Wine", "Version", "win10"),
            (r"HKCU\Software\Wine\AppDefaults\cs2.exe", "Version", "win8"),
        ] {
            self.call(
                &rt,
                &["reg", "add", key, "/v", n, "/t", "REG_SZ", "/d", v, "/f"],
                90,
                "Could not configure Wine",
            )?;
        }
        if fresh || !plain(&self.steam()) {
            let key = r"HKCU\Software\Wine\AppDefaults\steam.exe\DllOverrides";
            if !proxy && direct() {
                self.call(
                    &rt,
                    &[
                        "reg", "add", key, "/v", "winhttp", "/t", "REG_SZ", "/d", "", "/f",
                    ],
                    90,
                    "Steam network setup failed",
                )?;
            }
        }
        report(86, "Installing the official Windows Steam client");
        if !plain(&self.steam()) {
            let sys = prefix.join("drive_c/windows/system32");
            contained(&prefix, &sys)?;
            atomic(&sys.join("winemetal.dll"), &fs::read(rt.join(METAL))?)?;
            let file = installer.ok_or("Steam disappeared during repair. Retry setup.")?;
            let installer = cache.join(STEAM.name());
            use std::os::unix::fs::MetadataExt;
            let stored = installer.symlink_metadata()?;
            let original = file.metadata()?;
            if !stored.is_file()
                || stored.dev() != original.dev()
                || stored.ino() != original.ino()
                || archive::digest(&mut std::fs::File::open(&installer)?)? != STEAM.sha
            {
                return Err("Steam installer changed during setup. Retry setup.".into());
            }
            let mut cmd = self.wine(&rt, "wine");
            cmd.arg(installer).arg("/S");
            status(cmd, 900, "Steam setup failed")?;
            for _ in 0..60 {
                if plain(&self.steam()) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1))
            }
        }
        report(96, "Checking Steam and activating the runtime");
        for _ in 0..60 {
            if plain(&prefix.join("system.reg")) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1))
        }
        if !plain(&prefix.join("system.reg")) {
            return Err("Wine has not finished starting. Retry setup.".into());
        }
        self.check_client()?;
        self.switch(&name)?;
        Ok(if self.game() {
            "Repair complete. DXMT 0.81 is ready. Open Steam to play."
        } else {
            "Ready. Open Steam, sign in there and install Counter-Strike 2 from your Library."
        }
        .into())
    }
    // Both upgrade and restore must install the Wine bridge matching the slot.
    // A crash between renames is detected by the pre-launch digest check.
    fn switch(&self, name: &str) -> Result<()> {
        if !slot(name) {
            return Err("Invalid runtime name.".into());
        }
        let prefix = self.root.join("bottle");
        let sys = prefix.join("drive_c/windows/system32");
        contained(&prefix, &sys)?;
        let bridge = sys.join("winemetal.dll");
        let before = match bridge.symlink_metadata() {
            Ok(meta) if meta.is_file() && meta.len() < 1024 * 1024 => Some(fs::read(&bridge)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => return Err("Unexpected Metal support file. Check your installation.".into()),
        };
        atomic(&bridge, &fs::read(self.root.join(name).join(METAL))?)?;
        if let Err(e) = self.activate(name) {
            if let Some(old) = before {
                atomic(&bridge, &old)?;
            } else {
                fs::remove_file(bridge)?;
            }
            return Err(e);
        }
        Ok(())
    }
    fn check_client(&self) -> Result<()> {
        if !plain(&self.steam()) {
            return Err("Steam is missing. Choose Repair to reinstall it.".into());
        }
        contained(&self.root.join("bottle"), &self.steam())?;
        let library = self.root.join(CLIENT).join("steamapps");
        if library.symlink_metadata().is_ok() {
            contained(&self.root.join("bottle"), &library)?
        }
        Ok(())
    }
    pub fn run(&self, action: Action, report: Progress, proxy: bool, low: bool) -> Result<String> {
        if !self.home.is_absolute() || self.home.to_string_lossy().contains([':', '\n', '\r']) {
            return Err("Unsupported home folder.".into());
        }
        for sub in [
            "Library",
            "Library/Application Support",
            "Library/Application Support/CS2Kit Mac",
        ] {
            directory(&self.home.join(sub))?
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .mode(0o600)
            .write(true)
            .custom_flags(O_NOFOLLOW)
            .open(self.root.join("operation.lock"))?;
        lock.try_lock()
            .map_err(|_| "Another CS2Kit operation is running.")?;
        let shaders = self.root.join("shaders");
        directory(&shaders)?;
        if !matches!(action, Action::Stop | Action::Report) {
            check_shader_cache(&shaders)?;
        }
        if action == Action::Install {
            if preflight::query("/usr/bin/arch", &["-x86_64", "/usr/bin/true"]).is_none() {
                return Err(
                    "This Mac cannot run Intel programs. Check Rosetta and macOS compatibility."
                        .into(),
                );
            }
            if crate::host::free(&self.home).unwrap_or(0) < 20 << 30 {
                return Err(
                    "Free at least 20 GiB for setup. CS2 needs more space in Steam.".into(),
                );
            }
            return self.install(report, proxy);
        }
        let rt = self.active().ok_or("Install Steam first.")?;
        let prefix = self.root.join("bottle");
        if !prefix.symlink_metadata()?.is_dir() {
            return Err("Invalid Steam installation folder.".into());
        }
        self.check_client()?;
        if action == Action::Report {
            return crate::frames::report(&self.console_log()?);
        }
        if action == Action::Rollback {
            self.wait_idle()?;
            let name = self.slots().get(1).ok_or("No previous runtime.")?.clone();
            self.inspect(&self.root.join(&name))?;
            self.switch(&name)?;
            return Ok("Previous runtime restored. Your game data is unchanged.".into());
        }
        report(25, "Checking runtime files");
        let release = self.inspect(&rt)?;

        let sys = prefix.join("drive_c/windows/system32/winemetal.dll");
        if !matches!(action, Action::Stop)
            && (!plain(&sys)
                || archive::digest(&mut std::fs::File::open(sys)?)?
                    != archive::digest(&mut std::fs::File::open(rt.join(METAL))?)?)
        {
            return Err("Metal support in the Steam environment changed. Choose Repair.".into());
        }
        if action == Action::Check {
            return Ok(match release {
                Release::Preview1 => {
                    "DXMT 0.80 verified. Quit Steam and choose Repair to upgrade to 0.81."
                }
                Release::Current => "DXMT 0.81, Wine and Steam checked.",
            }
            .into());
        }
        let mut cmd = self.wine(&rt, "wine");
        cmd.arg(self.steam()).current_dir(self.root.join(CLIENT));
        if action == Action::Stop {
            if !self.owns_steam() {
                return Err(
                    "No active Steam client could be confirmed for this installation.".into(),
                );
            }
            if preflight::query("/bin/ps", &["-axww", "-o", "comm="])
                .is_none_or(|s| s.to_lowercase().contains("cs2.exe"))
            {
                return Err("Quit CS2 before closing Steam.".into());
            }
            cmd.arg("-shutdown");
            status(cmd, 45, "Could not ask Steam to quit")?;
            for _ in 0..15 {
                if !self.owns_steam() {
                    return Ok(
                        "Windows Steam quit. Steam Cloud may have synced your game settings."
                            .into(),
                    );
                }
                std::thread::sleep(Duration::from_secs(1))
            }
            return Ok("Asked Steam to quit. Wait for cloud saves to finish.".into());
        }
        if !self.owns_steam() {
            idle()?;
        }
        let launch_game = matches!(action, Action::Play { .. } | Action::Practice);
        if launch_game {
            if !self.game() {
                return Err("Install CS2 in the Windows Steam Library first.".into());
            }
            report(60, "Checking CS2 game files");
            crate::integrity::game(&self.root, &self.root.join(CLIENT))?;
            cmd.args(game_args(action, low));
        }
        let practice = if action.logging() {
            let game = self.root.join(CLIENT).join(GAME);
            if self.process_id(&game).is_some() {
                return Err("Quit CS2 before starting a logged session.".into());
            }
            let path = self.console_log()?;
            let previous = log_header(&path)?;
            (action == Action::Practice).then_some((game, path, previous))
        } else {
            None
        };
        report(85, "Opening Windows Steam");
        let mut child = cmd.process_group(0).spawn()?;
        std::thread::sleep(Duration::from_secs(2));
        if let Some(s) = child.try_wait()? {
            if !s.success() {
                return Err(
                    "Steam closed unexpectedly. Check your connection or choose Repair.".into(),
                );
            }
        } else {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        if let Some((game, path, previous)) = practice {
            report(
                88,
                "Waiting for CS2. Check Steam for sign-in or update prompts.",
            );
            let mut seen = false;
            let mut misses = 0;
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(120) {
                if let Some(pid) = self.process_id(&game) {
                    if !seen {
                        report(91, "CS2 started. Waiting for the local Dust II server.");
                        seen = true;
                    }
                    misses = 0;
                    if local_session(&path, &previous).unwrap_or(false) {
                        report(
                            95,
                            "Dust II connected. Checking that CS2 stays open for 30 seconds.",
                        );
                        let window = Duration::from_secs(30);
                        let since = Instant::now();
                        let stayed = crate::host::stayed_open(pid, window).unwrap_or_else(|_| {
                            // Restricted process notifications. Keep the same identity checks.
                            while let Some(left) = window.checked_sub(since.elapsed()) {
                                std::thread::sleep(left.min(Duration::from_secs(2)));
                                if self.process_id(&game) != Some(pid) {
                                    return false;
                                }
                            }
                            true
                        });
                        if !stayed || self.process_id(&game) != Some(pid) {
                            return Err("CS2 closed or changed during the practice check.".into());
                        }
                        return Ok(
                            "Dust II connected locally. CS2 stayed open for 30 seconds.".into()
                        );
                    }
                } else if seen {
                    misses += 1;
                    if misses >= 3 {
                        return Err("Lost track of CS2 during startup. Check Steam, then try 720p or Repair.".into());
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
            return Err(
                "Could not confirm practice within two minutes. Check CS2 and Windows Steam."
                    .into(),
            );
        }
        Ok(if launch_game {
            "Launch requested through Steam. If prompted, sign in and choose Play."
        } else {
            "Allow Steam to update. Sign in there, then install Counter-Strike 2 from your Library."
        }
        .into())
    }
    fn console_log(&self) -> Result<PathBuf> {
        let client = self.root.join(CLIENT);
        let dir = client.join("steamapps/common/Counter-Strike Global Offensive/game/csgo");
        contained(&client, &dir)?;
        Ok(dir.join("console.log"))
    }
    fn owns_steam(&self) -> bool {
        self.process_id(&self.steam()).is_some()
    }
    fn process_id(&self, exe: &Path) -> Option<u32> {
        // After Steam replaces and restarts itself ps may no longer expose
        // WINEPREFIX. Require both mapped files by inode. Never signal a PID.
        let rt = self.active()?;
        let list = preflight::query("/bin/ps", &["-axww", "-o", "pid=,comm="])?;
        list.lines().find_map(|l| {
            let (pid, name) = l.trim().split_once(' ')?;
            if !name.trim().rsplit(['/', '\\']).next().is_some_and(|s| {
                exe.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new(s)))
            }) || !pid.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let items = preflight::query(
                "/usr/sbin/lsof",
                &["-nP", "-a", "-d", "txt", "-p", pid, "-Fn"],
            )?;
            let id = pid.parse::<u32>().ok()?;
            matches_client(&items, exe, &rt.join("bin/wine")).then_some(id)
        })
    }
}
// CS2 replaces console.log at startup. Never reuse the previous session's
// markers or include any console text, account names or addresses in diagnostics.
fn log_prefix(path: &Path, limit: u64) -> Result<Vec<u8>> {
    use std::{io::Read, os::unix::fs::MetadataExt};
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Ok(meta) if meta.is_file() && meta.nlink() == 1 => {}
        _ => return Err("Unexpected console log. Check your Steam library.".into()),
    }
    let mut bytes = vec![];
    OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW)
        .open(path)?
        .take(limit)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
fn log_header(path: &Path) -> Result<Vec<u8>> {
    log_prefix(path, 128)
}
fn local_session(path: &Path, previous: &[u8]) -> Result<bool> {
    let data = log_prefix(path, 1024 * 1024)?;
    if !previous.is_empty() && data.starts_with(previous) {
        return Ok(false);
    }
    let text = String::from_utf8_lossy(&data);
    let mut lines = text.lines();
    Ok([
        "[Server] SV:  Spawn Server: de_dust2",
        "[Client] CL:  Connected to 'loopback:",
        "[SignonState] CL:  CNetworkGameClient::OnSwitchLoopModeFinished( game : success )",
    ]
    .iter()
    .all(|marker| lines.any(|line| line.contains(marker))))
}
// Called only for a pinned, immutable source and an empty private stage.
// The stage is independently enumerated and hashed before using any binary.
fn copy_tree(source: &Path, dest: &Path, budget: &mut u64) -> Result<()> {
    use std::io::Read;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Unsupported runtime filename.")?;
        let target = dest.join(name);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            DirBuilder::new().mode(0o700).create(&target)?;
            copy_tree(&entry.path(), &target, budget)?;
            continue;
        }
        if !kind.is_file() {
            return Err("Unexpected link or device in the local runtime.".into());
        }
        if matches!(
            name,
            ".cs2kit-runtime"
                | ".DS_Store"
                | "libicudata.76.dylib"
                | "libicuuc.76.dylib"
                | "liblzma.5.dylib"
                | "libxml2.2.dylib"
                | "libxslt.1.dylib"
        ) {
            continue;
        }
        let input = OpenOptions::new()
            .read(true)
            .custom_flags(O_NOFOLLOW)
            .open(entry.path())?;
        let meta = input.metadata()?;
        *budget = budget
            .checked_sub(meta.len())
            .ok_or("Local runtime exceeds the staging limit.")?;
        let mode = if matches!(name, "wine" | "wineserver") {
            0o700
        } else {
            0o600
        };
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(target)?;
        if std::io::copy(&mut input.take(meta.len()), &mut output)? != meta.len() {
            return Err("Runtime file changed during repair.".into());
        }
    }
    Ok(())
}
fn matches_client(items: &str, steam: &Path, wine: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    [steam, wine].iter().all(|expected| {
        let Ok(meta) = expected.metadata() else {
            return false;
        };
        items
            .lines()
            .filter_map(|line| line.strip_prefix('n'))
            .filter(|p| {
                p.starts_with('/')
                    && Path::new(p)
                        .file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case(expected.file_name().unwrap()))
            })
            .any(|p| fs::metadata(p).is_ok_and(|m| m.ino() == meta.ino() && m.dev() == meta.dev()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    #[test]
    fn practice_is_opt_in_and_uses_steam() {
        let normal = game_args(
            Action::Play {
                log: false,
                cap: false,
            },
            false,
        );
        assert_eq!(&normal[..2], ["-applaunch", "730"]);
        assert!(normal.ends_with(&["-w", "1920", "-h", "1080"]));
        assert!(!normal.contains(&"-condebug"));
        let record = game_args(
            Action::Play {
                log: true,
                cap: false,
            },
            false,
        );
        assert!(record.starts_with(&normal));
        assert_eq!(&record[normal.len()..], ["-condebug"]);
        let capped = game_args(
            Action::Play {
                log: false,
                cap: true,
            },
            false,
        );
        assert!(capped.starts_with(&normal));
        assert_eq!(
            &capped[normal.len()..],
            ["+fps_max", "60", "+fps_max_ui", "60"]
        );
        let practice = game_args(Action::Practice, true);
        assert!(practice.contains(&"-condebug"));
        assert!(!practice.contains(&"+log"));
        assert_eq!(&practice[..2], ["-applaunch", "730"]);
        assert!(practice
            .windows(4)
            .any(|s| s == ["-w", "1280", "-h", "720"]));
        assert!(practice.ends_with(&["+sv_lan", "1", "+map", "de_dust2"]));
    }
    #[test]
    fn shader_cache_rejects_linked_entries() {
        let kit = sandbox("shaders");
        let dir = kit.root.join("shaders");
        directory(&dir).unwrap();
        let db = dir.join("shaders_320.db");
        fs::write(&db, "example").unwrap();
        check_shader_cache(&dir).unwrap();
        let link = dir.join("shaders_320.db-wal");
        symlink(&db, &link).unwrap();
        assert!(check_shader_cache(&dir).is_err());
        fs::remove_file(link).unwrap();
        fs::hard_link(&db, kit.root.join("outside")).unwrap();
        assert!(check_shader_cache(&dir).is_err());
        fs::remove_dir_all(kit.home).unwrap();
    }
    #[test]
    fn dxmt_uses_a_private_persistent_cache() {
        use std::ffi::OsStr;
        let kit = Kit::new("/test home".into());
        let cmd = kit.wine(&kit.root, "wine");
        let vars = cmd.get_envs().collect::<std::collections::HashMap<_, _>>();
        assert_eq!(vars[OsStr::new("DXMT_SHADER_CACHE")], Some(OsStr::new("1")));
        assert_eq!(
            vars[OsStr::new("DXMT_SHADER_CACHE_PATH")],
            Some(kit.root.join("shaders").as_os_str())
        );
    }
    fn sandbox(label: &str) -> Kit {
        let home = std::env::temp_dir().join(format!("cs2kit-{label}-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let kit = Kit::new(home);
        fs::create_dir_all(&kit.root).unwrap();
        kit
    }
    #[test]
    fn practice_requires_a_new_log_and_local_connection_in_order() {
        let kit = sandbox("practice");
        let log = kit.root.join("console.log");
        let empty = log_header(&log).unwrap();
        let spawn = "[Server] SV:  Spawn Server: de_dust2";
        let connected = "[Client] CL:  Connected to 'loopback:1'";
        let ready =
            "[SignonState] CL:  CNetworkGameClient::OnSwitchLoopModeFinished( game : success )";
        for invalid in [
            format!("{spawn}\n{ready}"),
            format!("{ready}\n{connected}\n{spawn}"),
        ] {
            fs::write(&log, invalid).unwrap();
            assert!(!local_session(&log, &empty).unwrap());
        }
        fs::write(&log, format!("{spawn}\r\n{connected}\r\n{ready}\r\n")).unwrap();
        assert!(local_session(&log, &empty).unwrap());
        assert!(!local_session(&log, &log_header(&log).unwrap()).unwrap());
        let alias = kit.root.join("other");
        symlink(&log, &alias).unwrap();
        assert!(log_header(&alias).is_err());
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn local_repair_is_bounded_and_independent() {
        let kit = sandbox("restage");
        let src = kit.root.join("source");
        let dest = kit.root.join("stage");
        fs::create_dir_all(src.join("lib")).unwrap();
        fs::create_dir(&dest).unwrap();
        fs::write(src.join("lib/libxml2.2.dylib"), b"retired").unwrap();
        fs::write(src.join("lib/test"), b"file").unwrap();
        copy_tree(&src, &dest, &mut 4).unwrap();
        assert!(!dest.join("lib/libxml2.2.dylib").exists());
        fs::write(dest.join("lib/test"), b"changed").unwrap();
        assert_eq!(fs::read(src.join("lib/test")).unwrap(), b"file");
        assert!(crate::integrity::current(&dest).is_err());
        fs::remove_dir_all(dest.join("lib")).unwrap();
        assert!(copy_tree(&src, &dest, &mut 3).is_err());
        fs::remove_dir_all(dest.join("lib")).unwrap();
        symlink(src.join("lib/test"), src.join("lib/link")).unwrap();
        assert!(copy_tree(&src, &dest, &mut 20).is_err());
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn restore_switches_metal_and_reverts_it_on_receipt_failure() {
        let kit = sandbox("bridge");
        let sys = kit.root.join("bottle/drive_c/windows/system32");
        fs::create_dir_all(&sys).unwrap();
        let bridge = sys.join("winemetal.dll");
        for slot in ["runtime-1", "runtime-2"] {
            let file = kit.root.join(slot).join(METAL);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, slot).unwrap();
            kit.switch(slot).unwrap();
            assert_eq!(fs::read_to_string(&bridge).unwrap(), slot);
        }
        kit.switch("runtime-1").unwrap();
        assert_eq!(fs::read(&bridge).unwrap(), b"runtime-1");
        fs::create_dir(kit.root.join("active.installing")).unwrap();
        assert!(kit.switch("runtime-2").is_err());
        assert_eq!(fs::read(&bridge).unwrap(), b"runtime-1");
        assert_eq!(kit.slots(), ["runtime-1", "runtime-2"]);
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn rejects_invalid_receipts() {
        for bad in [
            "",
            "..",
            "/tmp",
            "runtime-",
            "runtime-12/..",
            "runtime-1:other",
            "runtime-1/../runtime-2",
        ] {
            assert!(!slot(bad))
        }
        assert!(slot("runtime-123"))
    }
    #[test]
    fn activate_restore_and_preserve_unmanaged_folders() {
        let kit = sandbox("slots");
        for name in ["runtime-1", "runtime-2", "runtime-3"] {
            fs::create_dir(kit.root.join(name)).unwrap()
        }
        kit.activate("runtime-1").unwrap();
        assert!(!kit.previous());
        kit.activate("runtime-2").unwrap();
        assert!(kit.previous());
        kit.activate("runtime-1").unwrap();
        assert_eq!(kit.slots(), ["runtime-1", "runtime-2"]);
        kit.activate("runtime-3").unwrap();
        assert!(kit.root.join("runtime-2").is_dir());
        assert!(kit.activate("../runtime-4").is_err());
        assert_eq!(kit.slots(), ["runtime-3", "runtime-1"]);
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn prevent_shared_steam_library_and_linked_cache() {
        let kit = sandbox("shared");
        let dir = kit.root.join(CLIENT);
        fs::create_dir_all(&dir).unwrap();
        fs::write(kit.steam(), b"fixture").unwrap();
        assert!(kit.check_client().is_ok());
        symlink(&kit.home, dir.join("steamapps")).unwrap();
        assert!(kit.check_client().is_err());
        let p = kit.root.join("downloads");
        symlink(&kit.home, &p).unwrap();
        assert!(directory(&p).is_err());
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn ownership_requires_both_mappings() {
        let kit = sandbox("owner");
        let steam = kit.root.join("Steam.exe");
        let wine = kit.root.join("wine");
        fs::write(&steam, b"test").unwrap();
        fs::write(&wine, b"test").unwrap();
        let maps = format!("p9\nn{}\nn{}\n", steam.display(), wine.display());
        assert!(matches_client(&maps, &steam, &wine));
        assert!(!matches_client(&maps, &steam, &kit.home.join("wine")));
        assert!(!matches_client(
            "p9\nn/other/Steam.exe\nn/other/wine",
            &steam,
            &wine
        ));
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn private_install_lock_excludes_competitors() {
        let kit = sandbox("lock");
        let file = std::fs::File::create(kit.root.join("operation.lock")).unwrap();
        file.try_lock().unwrap();
        let err = kit
            .run(Action::Install, &|_, _| panic!("started"), false, false)
            .unwrap_err();
        assert!(err.to_string().contains("Another CS2Kit"));
        fs::remove_dir_all(kit.home).unwrap()
    }
    #[test]
    fn interrupted_activation_does_not_replace_active_receipt() {
        let kit = sandbox("partial");
        kit.activate("runtime-1").unwrap();
        fs::create_dir(kit.root.join("active.installing")).unwrap();
        assert!(kit.activate("runtime-2").is_err());
        assert_eq!(kit.slots(), ["runtime-1"]);
        fs::remove_dir_all(kit.home).unwrap()
    }
}
