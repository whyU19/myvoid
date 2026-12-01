use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::Context;

use crate::menu::tool;

fn fnv(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in data {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Copy through `clipboard --secret`: the value is kept out of the clipboard
/// history. A detached copy of this program clears it again after `timeout`
/// unless something else has replaced it in the meantime.
pub fn copy_secret(text: &str, timeout: Duration) -> anyhow::Result<()> {
    let mut child = Command::new(tool("clipboard"))
        .arg("--secret")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| "couldn't run the clipboard tool")?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .with_context(|| "couldn't write to the clipboard tool")?;
    }

    let status = child
        .wait()
        .with_context(|| "couldn't wait for the clipboard tool")?;
    if !status.success() {
        anyhow::bail!("the clipboard tool exited with {status}");
    }

    if !timeout.is_zero() {
        schedule_clear(fnv(text.as_bytes()), timeout.as_secs());
    }

    Ok(())
}

fn schedule_clear(hash: u64, seconds: u64) {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("pass"));
    let _ = Command::new(exe)
        .arg("--internal-clear")
        .arg(hash.to_string())
        .arg(seconds.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// Wait, then clear the clipboard only if it still holds the copied value.
pub fn clear_after(hash: u64, seconds: u64) -> anyhow::Result<()> {
    std::thread::sleep(Duration::from_secs(seconds));

    let current = Command::new(tool("clipboard"))
        .arg("paste")
        .stdin(Stdio::null())
        .output()
        .with_context(|| "couldn't read the clipboard")?;

    if !current.status.success() || fnv(&current.stdout) != hash {
        return Ok(());
    }

    let mut child = Command::new(tool("clipboard"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| "couldn't clear the clipboard")?;

    drop(child.stdin.take());
    let _ = child.wait();

    Ok(())
}
