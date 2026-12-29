//! Read-only host checks. No shell, external crates, account identifiers or network.
use std::{env, path::Path, process::Command};

const GIB: u64 = 1 << 30;

fn query(program: &str, args: &[&str]) -> Option<String> {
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

fn free_bytes(df: &str) -> Option<u64> {
    let fields = df.lines().nth(1)?.split_whitespace().collect::<Vec<_>>();
    let capacity = fields.iter().position(|v| v.ends_with('%'))?;
    let kib = fields.get(capacity.checked_sub(1)?)?.parse::<u64>().ok()?;
    kib.checked_mul(1024)
}

fn storage(bytes: Option<u64>) -> &'static str {
    match bytes {
        Some(n) if n >= 90 * GIB => "estimateMet",
        Some(n) if n >= 20 * GIB => "runtimeOnly",
        Some(_) => "low",
        None => "unknown",
    }
}

fn system(major: Option<u32>) -> &'static str {
    match major {
        Some(13..=27) => "candidate",
        Some(0..=12) => "tooOld",
        Some(_) => "unvalidated",
        None => "unknown",
    }
}

fn number(n: Option<u64>) -> String {
    n.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn main() {
    let arm = match query("/usr/sbin/sysctl", &["-n", "hw.optional.arm64"]).as_deref() {
        Some("1") => "true",
        Some("0") => "false",
        _ => "null",
    };
    let major = query("/usr/bin/sw_vers", &["-productVersion"])
        .and_then(|v| v.split('.').next()?.parse::<u32>().ok());
    let bytes = env::var("HOME")
        .ok()
        .filter(|home| Path::new(home).is_absolute())
        .and_then(|home| query("/bin/df", &["-kP", &home]))
        .and_then(|df| free_bytes(&df));
    // Presence is evidence only. Never trigger a Rosetta installation dialog.
    let rosetta = Path::new("/Library/Apple/usr/libexec/oah/libRosettaRuntime").is_file();
    println!(
        r#"{{"schema":1,"arm":{},"system":"{}","rosettaFile":{},"freeBytes":{},"storage":"{}"}}"#,
        arm,
        system(major),
        rosetta,
        number(bytes),
        storage(bytes)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_portable_df_and_rejects_bad_readings() {
        assert_eq!(
            free_bytes("header\n/dev/test 1024 500 524 49% /Home Folder"),
            Some(524 * 1024)
        );
        assert_eq!(free_bytes("header\n/dev/disk 100 0 100 0% /"), Some(102400));
        assert_eq!(free_bytes("header\n/dev/test 1 1 -2 99% /"), None);
        assert_eq!(free_bytes("header\ninvalid"), None);
        assert_eq!(free_bytes("header\n18446744073709551615 0% /"), None);
    }
    #[test]
    fn thresholds_do_not_round_up() {
        assert_eq!(storage(None), "unknown");
        assert_eq!(storage(Some(20 * GIB - 1)), "low");
        assert_eq!(storage(Some(20 * GIB)), "runtimeOnly");
        assert_eq!(storage(Some(90 * GIB - 1)), "runtimeOnly");
        assert_eq!(storage(Some(90 * GIB)), "estimateMet");
        assert_eq!(number(None), "null");
    }
    #[test]
    fn keep_unknown_and_future_systems_explicit() {
        assert_eq!(system(None), "unknown");
        assert_eq!(system(Some(12)), "tooOld");
        assert_eq!(system(Some(13)), "candidate");
        assert_eq!(system(Some(27)), "candidate");
        assert_eq!(system(Some(28)), "unvalidated");
    }
}
