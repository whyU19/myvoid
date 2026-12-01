mod clipboard;
mod db;
mod menu;
mod util;

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};

use crate::util::expand_tilde;

/// Default KeePass vault. Edit this and rebuild to use another path.
const DATABASE: &str = "~/.local/share/pass/default.kdbx";

/// Optional keyfile for DATABASE. Set it to Some("~/...") and rebuild.
const KEYFILE: Option<&str> = None;

/// Seconds before a copied value is cleared from the clipboard (0 = never).
const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Parser)]
#[command(
    name = "pass",
    version,
    about = "KeePass password picker for the menu launcher",
    after_help = "Run `pass init` once to create a vault."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<CliCommand>,

    /// Which field to copy.
    #[arg(short, long, value_enum, default_value = "password")]
    field: Field,

    /// Open PATH as the KeePass vault for this session.
    #[arg(long, value_name = "PATH")]
    vault: Option<PathBuf>,

    /// Print the value instead of copying it.
    #[arg(long)]
    print: bool,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Create a new vault.
    Init {
        /// Vault path (default: the DATABASE constant in src/main.rs).
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Field {
    Password,
    User,
    Totp,
    Url,
}

impl Field {
    fn prompt(self) -> &'static str {
        match self {
            Field::Password => "Password",
            Field::User => "Username",
            Field::Totp => "TOTP",
            Field::Url => "URL",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Field::Password => "password",
            Field::User => "username",
            Field::Totp => "TOTP code",
            Field::Url => "URL",
        }
    }

    fn value(self, entry: &db::Entry) -> Option<String> {
        let value = match self {
            Field::Password => entry.password.clone(),
            Field::User => entry.user.clone(),
            Field::Totp => db::current_totp_code(&entry.totp)?,
            Field::Url => entry.url.clone(),
        };

        (!value.is_empty()).then_some(value)
    }
}

fn main() {
    if handle_internal_clear() {
        return;
    }

    let cli = Cli::parse();
    let notify_errors = !cli.print;

    let result = match cli.command {
        Some(CliCommand::Init { path }) => init(path),
        None => pick(cli.field, cli.vault, cli.print),
    };

    if let Err(error) = result {
        let message = format!("{error:#}");
        eprintln!("pass: {message}");
        if notify_errors {
            notify("Pass", &message);
        }
        std::process::exit(1);
    }
}

/// `pass --internal-clear HASH SECONDS` is the detached clipboard timeout.
fn handle_internal_clear() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--internal-clear") {
        return false;
    }

    let hash = args.next().and_then(|value| value.parse::<u64>().ok());
    let seconds = args.next().and_then(|value| value.parse::<u64>().ok());

    if let (Some(hash), Some(seconds)) = (hash, seconds) {
        let _ = clipboard::clear_after(hash, seconds);
    }

    true
}

fn pick(field: Field, vault: Option<PathBuf>, print: bool) -> anyhow::Result<()> {
    let explicit_vault = vault.is_some();
    let vault = resolve_vault(vault)?;
    let keyfile = keyfile_path();

    if !vault.is_file() {
        if explicit_vault {
            anyhow::bail!("vault not found: {}", vault.display());
        }

        let Some(choice) = menu::pick("Create a new vault\nCancel\n", "Vault not found>")? else {
            return Ok(());
        };

        if choice == "Create a new vault" {
            return init(Some(vault));
        }

        return Ok(());
    }

    let Some(password) = menu::prompt("Vault password>")? else {
        return Ok(());
    };

    let mut entries: Vec<db::Entry> = db::unlock_database(&vault, &password, keyfile.as_deref())?
        .into_iter()
        .filter(|entry| !entry.archived)
        .collect();

    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.user.to_lowercase().cmp(&b.user.to_lowercase()))
    });

    if entries.is_empty() {
        anyhow::bail!("vault has no entries");
    }

    let mut items = String::new();
    for (index, entry) in entries.iter().enumerate() {
        items.push_str(&format!("{}\t{}\n", menu_label(entry), index));
    }

    let prompt = format!("{}>", field.prompt());
    let Some(choice) = menu::pick(&items, &prompt)? else {
        return Ok(());
    };

    let index = choice
        .rsplit_once('\t')
        .and_then(|(_, index)| index.trim().parse::<usize>().ok())
        .context("unexpected menu choice")?;

    let entry = entries.get(index).context("unexpected menu choice")?;
    let value = field
        .value(entry)
        .with_context(|| format!("entry \"{}\" has no {}", entry.name, field.label()))?;

    if print {
        println!("{value}");
        return Ok(());
    }

    clipboard::copy_secret(&value, CLIPBOARD_TIMEOUT)?;
    notify(
        "Pass",
        &format!("{} for {} copied", field.prompt(), menu_label(entry)),
    );

    Ok(())
}

fn init(path: Option<PathBuf>) -> anyhow::Result<()> {
    let path = match path {
        Some(path) => absolute_path(path)?,
        None => database_path(),
    };

    if path.exists() {
        anyhow::bail!("a file already exists at {}", path.display());
    }

    let Some(password) = menu::prompt("New master password>")? else {
        return Ok(());
    };
    let Some(confirmation) = menu::prompt("Confirm master password>")? else {
        return Ok(());
    };

    if password != confirmation {
        anyhow::bail!("passwords don't match");
    }
    if password.is_empty() {
        anyhow::bail!("password cannot be empty");
    }

    db::create_database(&path, &password, keyfile_path().as_deref())?;

    println!("{}", path.display());
    notify("Pass", &format!("Vault created: {}", path.display()));

    Ok(())
}

fn resolve_vault(vault: Option<PathBuf>) -> anyhow::Result<PathBuf> {
    match vault {
        Some(path) => absolute_path(path),
        None => Ok(database_path()),
    }
}

fn database_path() -> PathBuf {
    expand_tilde(DATABASE)
}

fn keyfile_path() -> Option<PathBuf> {
    KEYFILE.map(expand_tilde)
}

fn absolute_path(path: PathBuf) -> anyhow::Result<PathBuf> {
    let path = if path.to_string_lossy().starts_with('~') {
        expand_tilde(&path.to_string_lossy())
    } else {
        path
    };

    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

fn menu_label(entry: &db::Entry) -> String {
    let name = sanitize(&entry.name);
    let user = sanitize(&entry.user);

    if user.is_empty() {
        name
    } else {
        format!("{name} - {user}")
    }
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn notify(summary: &str, body: &str) {
    let _ = Command::new("notify-send").args([summary, body]).status();
}
