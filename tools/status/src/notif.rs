//! org.freedesktop.Notifications server (runs on its own thread, forwards to the bar).

use std::collections::HashMap;
use std::sync::Mutex;

use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::zvariant::{OwnedValue, Value};

pub enum IconSrc {
    Path(String),
    Raw { data: Vec<u8>, w: i32, h: i32, stride: i32, ch: i32 },
}

pub struct Notif {
    pub text: String,
    pub secs: i64,
    pub icon: Option<IconSrc>,
}

/// Append a line to ~/.local/state/status.log (what the notification daemon saw).
fn log(msg: &str) {
    use std::io::Write;
    let dir = format!("{}/.local/state", std::env::var("HOME").unwrap_or_default());
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{}/status.log", dir)) {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "{} {}", t, msg);
    }
}

/// What we advertise on org.freedesktop.Notifications.GetCapabilities.
///
/// "actions" is required even though the bar cannot run notification actions:
/// Firefox checks for it and silently falls back to its own XUL popup (which
/// does not show anything under dwl) when a notification is clickable.
const CAPABILITIES: [&str; 5] = ["actions", "body", "body-markup", "icon-static", "persistence"];

/// Notification history: `~/.cache/notifications` (files "<id>", "head",
/// "index", "version"). Each entry holds the timestamp, summary and body on
/// separate lines. Entries are tiny, so the history is never capped: old
/// notifications are kept forever. `index` is oldest first (cheap append), so
/// `notif history` can show the newest first like `clipboard history`.
const HIST_SLOTS: usize = 50; // old layout size, only used by the migration

struct History {
    dir: std::path::PathBuf,
    next_id: usize,
    last: Option<(String, String)>,
}

impl History {
    fn new() -> History {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        let dir = std::path::PathBuf::from(home).join(".cache/notifications");
        let _ = std::fs::create_dir_all(&dir);
        let mut hist = History { dir, next_id: 0, last: None };
        hist.migrate();
        hist
    }

    /// The old store was a 50-slot ring, so entries got overwritten. Rename
    /// those files to increasing ids, oldest first, to keep everything.
    fn migrate(&mut self) {
        let version = self.dir.join("version");
        if std::fs::read_to_string(&version).map(|v| v.trim() == "2").unwrap_or(false) {
            let head = std::fs::read_to_string(self.dir.join("head"))
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok());
            self.next_id = head.unwrap_or_else(|| self.max_id() + 1);
            return;
        }
        let head = std::fs::read_to_string(self.dir.join("head"))
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .map(|h| h % HIST_SLOTS)
            .unwrap_or(0);
        let mut old: Vec<usize> = (0..HIST_SLOTS).filter(|i| self.dir.join(i.to_string()).exists()).collect();
        // age 0 = newest, so sort by descending age to get the oldest first
        old.sort_by_key(|i| std::cmp::Reverse((head + HIST_SLOTS - 1 - i) % HIST_SLOTS));
        let mut id = self.max_id().max(HIST_SLOTS - 1) + 1;
        for slot in old {
            if std::fs::rename(self.dir.join(slot.to_string()), self.dir.join(id.to_string())).is_ok() {
                id += 1;
            }
        }
        self.next_id = id;
        let _ = std::fs::write(self.dir.join("head"), id.to_string());
        self.rebuild_index();
        let _ = std::fs::write(&version, "2");
    }

    fn max_id(&self) -> usize {
        let mut max = 0;
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let name = e.file_name();
                let Some(n) = name.to_str() else { continue };
                if let Ok(id) = n.parse::<usize>() {
                    max = max.max(id);
                }
            }
        }
        max
    }

    fn store(&mut self, summary: &str, body: &str) {
        let summary = clean(summary);
        let body = clean(body);
        if summary.is_empty() && body.is_empty() {
            return;
        }
        let key = (summary.clone(), body.clone());
        if self.last.as_ref() == Some(&key) {
            return;
        }
        self.last = Some(key);

        let content = format!("{}\n{}\n{}\n", now_secs(), summary, body);
        let id = self.next_id;
        if std::fs::write(self.dir.join(id.to_string()), content).is_err() {
            return;
        }
        self.next_id = id + 1;
        let _ = std::fs::write(self.dir.join("head"), self.next_id.to_string());
        self.append_index(id);
    }

    /// One "index" line for entry `id`, or None when it is gone/empty.
    fn index_line(&self, id: usize) -> Option<String> {
        let text = std::fs::read_to_string(self.dir.join(id.to_string())).ok()?;
        let mut lines = text.lines();
        let _time = lines.next().unwrap_or("");
        let summary = lines.next().unwrap_or("");
        let body = lines.next().unwrap_or("");
        let label = match (summary.is_empty(), body.is_empty()) {
            (true, true) => return None,
            (true, false) => body.to_string(),
            (false, true) => summary.to_string(),
            (false, false) => format!("{}: {}", summary, body),
        };
        Some(format!("{}\t{}\n", id, label))
    }

    fn append_index(&self, id: usize) {
        use std::io::Write;
        let Some(line) = self.index_line(id) else { return };
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("index")) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn rebuild_index(&self) {
        let mut ids: Vec<usize> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let name = e.file_name();
                let Some(n) = name.to_str() else { continue };
                if let Ok(id) = n.parse::<usize>() {
                    ids.push(id);
                }
            }
        }
        ids.sort_unstable();
        let mut out = String::new();
        for id in ids {
            if let Some(line) = self.index_line(id) {
                out.push_str(&line);
            }
        }
        let _ = std::fs::write(self.dir.join("index"), out);
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

struct Notifier {
    tx: Mutex<Sender<Notif>>,
    hist: History,
    next: u32,
}

fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn icon_from_hints(hints: &HashMap<String, OwnedValue>, app_icon: &str) -> Option<IconSrc> {
    for key in ["image-data", "image_data", "icon_data"] {
        if let Some(v) = hints.get(key) {
            if let Value::Structure(s) = &**v {
                let f = s.fields();
                if f.len() >= 7 {
                    let int = |v: &Value| if let Value::I32(i) = v { Some(*i) } else { None };
                    let (w, h, stride) = (int(&f[0])?, int(&f[1])?, int(&f[2])?);
                    let ch = int(&f[5])?;
                    if let Value::Array(a) = &f[6] {
                        let data: Vec<u8> = a
                            .iter()
                            .filter_map(|x| if let Value::U8(b) = x { Some(*b) } else { None })
                            .collect();
                        return Some(IconSrc::Raw { data, w, h, stride, ch });
                    }
                }
            }
        }
    }
    for key in ["image-path", "image_path"] {
        if let Some(v) = hints.get(key) {
            if let Value::Str(s) = &**v {
                return Some(IconSrc::Path(s.to_string()));
            }
        }
    }
    if app_icon.starts_with('/') || app_icon.starts_with("file://") {
        return Some(IconSrc::Path(app_icon.to_string()));
    }
    None
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notifier {
    fn get_capabilities(&self) -> Vec<String> {
        log(&format!("GetCapabilities -> {:?}", CAPABILITIES));
        CAPABILITIES.iter().map(|s| s.to_string()).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        log(&format!("Notify app={} summary={:?} expire={}", app_name, summary, expire_timeout));
        let _ = actions;
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            self.next = self.next.wrapping_add(1).max(1);
            self.next
        };
        let s = clean(&summary);
        let b = clean(&body);
        self.hist.store(&s, &b);
        let text = if b.is_empty() { s } else if s.is_empty() { b } else { format!("{}: {}", s, b) };
        let secs = match expire_timeout {
            t if t > 0 => ((t as i64 + 999) / 1000).min(15),
            0 => 10,
            _ => 5,
        };
        if !text.is_empty() {
            let icon = icon_from_hints(&hints, &app_icon);
            if let Ok(tx) = self.tx.lock() {
                let _ = tx.send(Notif { text, secs, icon });
            }
        }
        id
    }

    fn close_notification(&self, _id: u32) {}

    fn get_server_information(&self) -> (String, String, String, String) {
        log("GetServerInformation");
        ("status".to_string(), "void".to_string(), "0.1".to_string(), "1.2".to_string())
    }
}

pub fn spawn(tx: Sender<Notif>) {
    std::thread::spawn(move || {
        let n = Notifier { tx: Mutex::new(tx), hist: History::new(), next: 0 };
        let built = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.name("org.freedesktop.Notifications"))
            .and_then(|b| b.serve_at("/org/freedesktop/Notifications", n))
            .and_then(|b| b.build());
        match built {
            Ok(_conn) => {
                log("notification daemon running (org.freedesktop.Notifications)");
                loop {
                    std::thread::park();
                }
            }
            Err(e) => {
                log(&format!("notification daemon NOT running: {}", e));
                eprintln!("status: notification daemon disabled: {}", e);
            }
        }
    });
}
