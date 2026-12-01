//! notif: notification history, the same idea as `clipboard history`.
//!
//!   notif history   pick a past notification with the menu tool; the choice
//!                   is shown on the bar again
//!
//! `status` (the notification daemon) records every notification under
//! `~/.cache/notifications`: one file per entry plus an index, with no count
//! limit (old notifications are never discarded). This tool only reads that
//! history.

use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::process::{Command, Stdio};

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("history") => history(),
        _ => {
            eprintln!("usage: notif history");
            std::process::exit(2);
        }
    }
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// Menu over ~/.cache/notifications/index; the choice is shown again.
fn history() {
    let base = format!("{}/.cache/notifications", home());
    let Ok(index) = std::fs::read_to_string(format!("{}/index", base)) else { return };
    // v2 keeps the index oldest first (cheap append); the old store was newest first
    let v2 = std::fs::read_to_string(format!("{}/version", base)).map(|v| v.trim() == "2").unwrap_or(false);
    let mut lines: Vec<&str> = index.lines().collect();
    if v2 {
        lines.reverse();
    }
    let mut items = String::new();
    for line in lines {
        let Some((slot, label)) = line.split_once('\t') else { continue };
        if slot.is_empty() || !slot.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let path = format!("{}/{}", base, slot);
        if !std::path::Path::new(&path).exists() {
            continue;
        }
        items.push_str(&format!("{}\ttext:{}\t{}\n", label, path, slot));
    }
    if items.is_empty() {
        return;
    }

    let Ok(mut menu) = Command::new(format!("{}/.local/bin/menu", home()))
        .args(["-t", "-l", "15", "-p", "Notifications>"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return;
    };
    if let Some(mut stdin) = menu.stdin.take() {
        let _ = stdin.write_all(items.as_bytes());
    }
    let Ok(out) = menu.wait_with_output() else { return };
    if !out.status.success() {
        return;
    }

    let choice = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    let Some((_, slot)) = choice.rsplit_once('\t') else { return };
    let Ok(entry) = std::fs::read_to_string(format!("{}/{}", base, slot)) else { return };
    let mut lines = entry.lines();
    let _time = lines.next().unwrap_or("");
    let summary = lines.next().unwrap_or("");
    let body = lines.next().unwrap_or("");
    show(summary, body);
}

/// Put a past notification back on the bar through the file that `status`
/// polls. This bypasses D-Bus, so the replay is not added to the history.
fn show(summary: &str, body: &str) {
    let text = match (summary.is_empty(), body.is_empty()) {
        (true, true) => return,
        (true, false) => body.to_string(),
        (false, true) => summary.to_string(),
        (false, false) => format!("{}: {}", summary, body),
    };
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
    let exp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 10;
    let _ = std::fs::write(format!("/tmp/bar-msg-{}", uid), format!("{}\n{}\n\n", exp, text));
}
