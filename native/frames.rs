//! Local CS2 console statistics. Never retain free text from the game's log.
use crate::Result;
use std::{
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

const LIMIT: u64 = 8 << 20;
const EMPTY: &str =
    "No frame data found. Select Log play, play a round, then quit CS2 and try again.";

pub fn report(path: &Path) -> Result<String> {
    // O_NOFOLLOW | O_NONBLOCK on Darwin. Don't block on a substituted FIFO.
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(0x100 | 4)
        .open(path)
        .map_err(|_| EMPTY)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err("Expected a private console log.".into());
    }
    let start = meta.len().saturating_sub(LIMIT);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(meta.len() - start).read_to_end(&mut bytes)?;
    let tail = if start > 0 {
        bytes.splitn(2, |b| *b == b'\n').nth(1).unwrap_or_default()
    } else {
        &bytes
    };
    Ok(summary(&String::from_utf8_lossy(tail)))
}

fn number(s: &str) -> Option<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|n| (0.0..=1_000_000.0).contains(n))
}

fn fps(s: &str) -> Option<(f64, f64)> {
    let (avg, p1) = s.strip_prefix("FPS: Avg=")?.split_once(", P1=")?;
    Some((number(avg)?, number(p1)?))
}

fn body(line: &str) -> &str {
    // Strip CS2's optional MM/DD HH:MM:SS prefix only.
    let b = line.as_bytes();
    if b.len() >= 15
        && b[2] == b'/'
        && b[5] == b' '
        && b[8] == b':'
        && b[11] == b':'
        && b[14] == b' '
    {
        return line[15..].trim();
    }
    line.trim()
}

fn summary(log: &str) -> String {
    let (mut stalls, mut rendering, mut worst) = (0, 0, 0.0_f64);
    let mut last = None;
    let mut pending = None;
    let mut collecting = false;
    let mut lines = log.lines().map(body).peekable();
    while let Some(line) = lines.next() {
        if let Some(msg) = line.strip_prefix("[VProf]") {
            let msg = msg.trim();
            if msg.starts_with("Summary of ") {
                collecting = true;
                pending = None;
            } else if collecting && msg.starts_with("FPS:") {
                pending = fps(msg);
            } else if let Some(row) = msg.strip_prefix("FrameTotal ") {
                collecting = false;
                if let (Some((avg, p1)), Some(p99)) = (
                    pending.take(),
                    row.split_whitespace().nth(1).and_then(number),
                ) {
                    last = Some(format!(
                        "Last complete summary · {avg:.1} FPS · P1 {p1:.1} FPS · P99 {p99:.2} ms"
                    ));
                }
            }
            continue;
        }
        let Some(ms) = line
            .strip_prefix("FrameTotal:")
            .and_then(|s| s.trim().split_once("ms, tolerance:"))
            .and_then(|(v, _)| number(v))
        else {
            continue;
        };
        stalls += 1;
        worst = worst.max(ms);
        // Only count rendering when it accounts for a majority of exclusive time.
        if lines.peek() == Some(&"") {
            lines.next();
        }
        if lines.next_if(|s| s.starts_with("excl ms")).is_none() {
            continue;
        }
        if lines.next_if(|s| s.starts_with("----")).is_none() {
            continue;
        }
        if let Some(row) = lines.peek() {
            let mut columns = row.split_whitespace();
            let percent = columns
                .nth(1)
                .and_then(|s| s.strip_suffix('%'))
                .and_then(number);
            if percent.is_some_and(|p| p > 50. && p <= 100.)
                && columns.skip(1).eq(["Client", "Rendering"])
            {
                rendering += 1;
            }
        }
    }
    if last.is_none() && stalls == 0 {
        return EMPTY.into();
    }
    let first = last.unwrap_or_else(|| "No complete FPS summary yet.".into());
    let slow = if stalls == 0 {
        "No slow-frame entries in the log excerpt.".into()
    } else {
        let unit = if stalls == 1 { "frame" } else { "frames" };
        format!("Log excerpt · {stalls} slow {unit} · {rendering} mostly rendering · worst {worst:.1} ms")
    };
    format!("{first}\n{slow}")
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE:&str="12/29 12:34:56 [VProf] Summary of 800 frames\r\n[VProf] FPS: Avg=122.7, P1=63.9\n[VProf]   FrameTotal   8.15  15.64  800\n";
    #[test]
    fn separate_scopes_and_no_personal_data() {
        let msg=summary(&format!("{SAMPLE}private player name\nFrameTotal:  256.03ms, tolerance: 40ms\n\nexcl ms   excl %   incl ms   group\n--------\n222ms 86.7% 223ms Client Rendering\nFrameTotal:  122.11ms, tolerance: 40ms\n[VProf] Summary of 5 frames\n[VProf] FPS: Avg=9, P1=8"));
        assert_eq!(msg,"Last complete summary · 122.7 FPS · P1 63.9 FPS · P99 15.64 ms\nLog excerpt · 2 slow frames · 1 mostly rendering · worst 256.0 ms");
    }
    #[test]
    fn rejects_invalid_and_split_data() {
        assert_eq!(summary(&SAMPLE.replace("63.9", "NaN")), EMPTY);
        assert_eq!(summary(&SAMPLE.replace("15.64", "inf")), EMPTY);
        assert_eq!(
            summary(&SAMPLE.replace("FrameTotal", "Summary of 99 frames\n[VProf] FrameTotal")),
            EMPTY
        );
        assert!(summary("FrameTotal: 104.16ms, tolerance: 40ms").contains("1 slow frame ·"));
        assert_eq!(summary("chat: FrameTotal: 10ms, tolerance: 1ms"), EMPTY);
    }
    #[test]
    fn bounded_and_private() {
        let dir = std::env::temp_dir().join(format!("cs2kit-frames-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let log = dir.join("log");
        std::fs::write(&log, SAMPLE).unwrap();
        assert_eq!(report(&log).unwrap(), summary(SAMPLE));
        OpenOptions::new()
            .write(true)
            .open(&log)
            .unwrap()
            .set_len(LIMIT + 1024)
            .unwrap();
        assert_eq!(report(&log).unwrap(), EMPTY);
        let link = dir.join("link");
        std::os::unix::fs::symlink(&log, &link).unwrap();
        assert!(report(&link).is_err());
        std::fs::hard_link(&log, dir.join("hard")).unwrap();
        assert!(report(&log).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
