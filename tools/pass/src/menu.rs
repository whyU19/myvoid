use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::Context;

/// Use the tool installed by setup when it exists, otherwise rely on PATH.
pub fn tool(name: &str) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let installed = PathBuf::from(&home).join(".local/bin").join(name);
    if installed.is_file() {
        installed
    } else {
        PathBuf::from(name)
    }
}

fn run(args: &[&str], input: &[u8]) -> anyhow::Result<Option<String>> {
    let mut child = Command::new(tool("menu"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| "couldn't run the menu launcher")?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input)
            .with_context(|| "couldn't write to the menu launcher")?;
    }

    let output = child
        .wait_with_output()
        .with_context(|| "couldn't wait for the menu launcher")?;

    if !output.status.success() {
        return Ok(None);
    }

    Ok(Some(
        String::from_utf8_lossy(&output.stdout)
            .trim_end_matches(['\n', '\r'])
            .to_string(),
    ))
}

/// Pick one line from `items`; None means the launcher was cancelled.
pub fn pick(items: &str, prompt: &str) -> anyhow::Result<Option<String>> {
    run(&["-l", "15", "-p", prompt], items.as_bytes())
}

/// Ask for a masked value; None means the launcher was cancelled.
pub fn prompt(prompt: &str) -> anyhow::Result<Option<String>> {
    run(&["-P", "-p", prompt], b"")
}
