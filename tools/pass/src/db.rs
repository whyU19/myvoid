use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use keepass::db::EntryRef;
use keepass::{Database, DatabaseKey};

fn resolve_totp(e: &EntryRef) -> String {
    if let Some(otp) = e.get_raw_otp_value() {
        if !otp.trim().is_empty() {
            return otp.to_string();
        }
    }

    let Some(seed) = e.get("TOTP Seed") else {
        return String::new();
    };
    let seed = seed.trim();
    if seed.is_empty() {
        return String::new();
    }

    let (period, digits) = e
        .get("TOTP Settings")
        .and_then(|settings| settings.split_once(';'))
        .and_then(|(p, d)| Some((p.trim().parse::<u32>().ok()?, d.trim().parse::<u32>().ok()?)))
        .unwrap_or((30, 6));

    let label = e.get_title().unwrap_or("");
    let user = e.get_username().unwrap_or("");
    let encoded_label = urlencoding_encode(&format!("{label}:{user}"));
    let encoded_issuer = urlencoding_encode(label);

    format!(
        "otpauth://totp/{encoded_label}?secret={seed}&period={period}&digits={digits}&issuer={encoded_issuer}"
    )
}

pub fn current_totp_code(raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        return None;
    }

    let totp: keepass::db::TOTP = raw.parse().ok()?;
    let otp_code = totp.value_now().ok()?;

    Some(otp_code.code)
}

fn urlencoding_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub const ARCHIVED_TAG: &str = "archived";

pub struct Entry {
    pub name: String,
    pub user: String,
    pub password: String,
    pub url: String,
    pub totp: String,
    pub archived: bool,
}

pub fn unlock_database(
    path: &Path,
    password: &str,
    keyfile_path: Option<&Path>,
) -> anyhow::Result<Vec<Entry>> {
    let mut file =
        fs::File::open(path).with_context(|| format!("couldn't open {}", path.display()))?;

    let key = build_database_key(password, keyfile_path)?;
    let db = Database::open(&mut file, key).map_err(|err| match keyfile_path {
        Some(_) => anyhow::anyhow!("unlock failed with password + keyfile: {err}"),
        None => anyhow::anyhow!("unlock failed with password: {err}"),
    })?;

    Ok(db
        .iter_all_entries()
        .map(|e| Entry {
            name: e.get_title().unwrap_or("(no title)").to_string(),
            user: e.get_username().unwrap_or_default().to_string(),
            password: e.get_password().unwrap_or_default().to_string(),
            url: e.get_url().unwrap_or_default().to_string(),
            totp: resolve_totp(&e),
            archived: e.tags.iter().any(|tag| tag == ARCHIVED_TAG),
        })
        .collect())
}

pub fn create_database(
    path: &Path,
    password: &str,
    keyfile_path: Option<&Path>,
) -> anyhow::Result<()> {
    if path.exists() {
        anyhow::bail!("a file already exists at {}", path.display());
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("couldn't create {}", parent.display()))?;
    }

    let key = build_database_key(password, keyfile_path)?;
    let db = Database::new();

    write_to_disk(path, &key, &db)
}

pub fn build_database_key(
    password: &str,
    keyfile_path: Option<&Path>,
) -> anyhow::Result<DatabaseKey> {
    let mut key = DatabaseKey::new().with_password(password);

    if let Some(path) = keyfile_path {
        let mut keyfile = fs::File::open(path)
            .with_context(|| format!("couldn't open keyfile {}", path.display()))?;

        if keyfile
            .metadata()
            .with_context(|| format!("couldn't inspect keyfile {}", path.display()))?
            .len()
            == 0
        {
            anyhow::bail!("keyfile {} is empty", path.display());
        }

        key = key
            .with_keyfile(&mut keyfile)
            .with_context(|| format!("couldn't read keyfile {}", path.display()))?;
    }

    Ok(key)
}

fn write_to_disk(path: &Path, key: &DatabaseKey, db: &Database) -> anyhow::Result<()> {
    let tmp_path = sibling_tmp_path(path);

    {
        let mut file = fs::File::create(&tmp_path)
            .with_context(|| format!("couldn't create {}", tmp_path.display()))?;

        db.save(&mut file, key.clone())
            .map_err(|err| anyhow::anyhow!("failed to write database: {err}"))?;
    }

    fs::rename(&tmp_path, path).with_context(|| format!("couldn't replace {}", path.display()))?;

    Ok(())
}

fn sibling_tmp_path(path: &Path) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::{create_database, unlock_database};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    const XML_V1_KEYFILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<KeyFile>
    <Meta>
        <Version>1.00</Version>
    </Meta>
    <Key>
        <Data>NXyYiJMHg3ls+eBmjbAjWec9lcOToJiofbhNiFMTJMw=</Data>
    </Key>
</KeyFile>"#;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("pass-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).expect("test directory should be created");
            Self(path)
        }

        fn join(&self, path: impl AsRef<Path>) -> PathBuf {
            self.0.join(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn password_only_databases_still_unlock() {
        let dir = TestDir::new();
        let database_path = dir.join("password-only.kdbx");

        create_database(&database_path, "correct horse", None)
            .expect("password-only database should be created");
        unlock_database(&database_path, "correct horse", None)
            .expect("password-only database should unlock");
    }

    #[test]
    fn password_and_keyfile_databases_require_both_factors() {
        let dir = TestDir::new();
        let database_path = dir.join("composite.kdbx");
        let keyfile_path = dir.join("database.keyx");
        fs::write(&keyfile_path, XML_V1_KEYFILE).expect("XML v1 keyfile should be written");

        create_database(&database_path, "correct horse", Some(&keyfile_path))
            .expect("composite-key database should be created");
        unlock_database(&database_path, "correct horse", Some(&keyfile_path))
            .expect("database should unlock with password and keyfile");

        assert!(unlock_database(&database_path, "correct horse", None).is_err());
        assert!(unlock_database(&database_path, "wrong password", Some(&keyfile_path)).is_err());
    }

    #[test]
    fn missing_and_empty_keyfiles_have_clear_errors() {
        let dir = TestDir::new();
        let database_path = dir.join("placeholder.kdbx");
        let missing_keyfile = dir.join("missing.keyx");
        let empty_keyfile = dir.join("empty.keyx");
        fs::write(&database_path, []).expect("placeholder database should be written");
        fs::write(&empty_keyfile, []).expect("empty keyfile should be written");

        let missing_error = unlock_database(&database_path, "secret", Some(&missing_keyfile))
            .err()
            .expect("missing keyfile should fail")
            .to_string();
        assert!(missing_error.contains("couldn't open keyfile"));
        assert!(missing_error.contains(&missing_keyfile.display().to_string()));

        let empty_error = unlock_database(&database_path, "secret", Some(&empty_keyfile))
            .err()
            .expect("empty keyfile should fail")
            .to_string();
        assert!(empty_error.contains("keyfile"));
        assert!(empty_error.contains("is empty"));
    }

    #[test]
    fn wrong_keyfile_error_preserves_the_root_cause() {
        let dir = TestDir::new();
        let database_path = dir.join("composite.kdbx");
        let correct_keyfile = dir.join("correct.keyx");
        let wrong_keyfile = dir.join("wrong.keyx");
        fs::write(&correct_keyfile, [7_u8; 32]).expect("correct keyfile should be written");
        fs::write(&wrong_keyfile, [9_u8; 32]).expect("wrong keyfile should be written");

        create_database(&database_path, "secret", Some(&correct_keyfile))
            .expect("composite-key database should be created");

        let error = unlock_database(&database_path, "secret", Some(&wrong_keyfile))
            .err()
            .expect("wrong keyfile should fail")
            .to_string();
        assert!(error.contains("password + keyfile"));
        assert!(error.contains("Incorrect key"));
    }
}
