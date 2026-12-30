//! Read-only host checks. No shell, external crates, account identifiers or network.
use std::{path::Path, process::Command};

const GIB: u64 = 1 << 30;

pub fn query(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

pub fn storage(bytes: Option<u64>) -> &'static str {
    match bytes {
        Some(n) if n >= 90 * GIB => "estimateMet",
        Some(n) if n >= 20 * GIB => "runtimeOnly",
        Some(_) => "low",
        None => "unknown",
    }
}

pub fn system(major: Option<u32>) -> &'static str {
    match major {
        Some(15..=27) => "candidate",
        Some(0..=14) => "tooOld",
        Some(_) => "unvalidated",
        None => "unknown",
    }
}

pub fn rosetta() -> bool {
    Path::new("/Library/Apple/usr/libexec/oah/libRosettaRuntime").is_file()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_do_not_round_up() {
        assert_eq!(storage(None), "unknown");
        assert_eq!(storage(Some(20 * GIB - 1)), "low");
        assert_eq!(storage(Some(20 * GIB)), "runtimeOnly");
        assert_eq!(storage(Some(90 * GIB - 1)), "runtimeOnly");
        assert_eq!(storage(Some(90 * GIB)), "estimateMet");
    }
    #[test]
    fn keep_unknown_and_future_systems_explicit() {
        assert_eq!(system(None), "unknown");
        assert_eq!(system(Some(12)), "tooOld");
        assert_eq!(system(Some(14)), "tooOld");
        assert_eq!(system(Some(15)), "candidate");
        assert_eq!(system(Some(27)), "candidate");
        assert_eq!(system(Some(28)), "unvalidated");
    }
}
