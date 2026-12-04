//! `[dashboard]`: a small web dashboard for the server owner.
//!
//! A recorder thread writes joins, leaves (the player list, looked at every few seconds), the
//! player count (every minute) and chat lines (sent over a channel) to append-only files in
//! `data-dir`; a second thread serves one static page and the data it shows over plain HTTP.
//! Off, neither thread runs and the chat path only checks an `Option`.
//!
//! Files: `events.jsonl` (`{"t":<unix secs>,"e":"start"|"join"|"leave","n":<name>,"u":<uuid>}`),
//! `counts.csv` (`<unix secs>,<players>`), `chat.jsonl` (`{"t":..,"n":<name>,"m":<text>}`).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use soulshale_config::DashboardRules;

use crate::global::Global;

const EVENTS: &str = "events.jsonl";
const COUNTS: &str = "counts.csv";
const CHAT: &str = "chat.jsonl";
const PAGE: &str = include_str!("dashboard.html");
/// How often the recorder looks at the player list.
const POLL: Duration = Duration::from_secs(5);
/// How often the player count is written.
const COUNT_EVERY: Duration = Duration::from_secs(60);
/// Days of the player count graph and the sessions sent to the page.
const SHOWN_DAYS: u64 = 7;
/// Sessions and chat lines sent to the page.
const SHOWN_ROWS: usize = 300;

/// The chat side of the recorder, kept in [`Global`] while the dashboard is on.
#[derive(Debug)]
pub(crate) struct ChatLog(Sender<(String, String)>);

impl ChatLog {
    /// Records a chat line of `name` (the text the player sent, before plugins format it).
    pub(crate) fn chat(&self, name: &str, text: &str) {
        let _ = self.0.send((name.to_owned(), text.to_owned()));
    }
}

/// What [`start`] needs after the [`Global`] exists.
pub(crate) struct Pending {
    rules: DashboardRules,
    dir: PathBuf,
    chat: Receiver<(String, String)>,
}

/// The chat log for [`Global`] and what [`start`] needs, or nothing when the dashboard is off.
pub(crate) fn prepare(rules: &DashboardRules, server_dir: &Path) -> Option<(ChatLog, Pending)> {
    if !rules.enabled {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    let dir = server_dir.join(&rules.data_dir);
    Some((
        ChatLog(tx),
        Pending {
            rules: rules.clone(),
            dir,
            chat: rx,
        },
    ))
}

/// Starts the recorder and the web page.
pub(crate) fn start(pending: Pending, global: &Arc<Global>) {
    let Pending { rules, dir, chat } = pending;
    let Some(bind) = bind_address(&rules) else {
        return;
    };
    if let Err(e) = fs::create_dir_all(&dir) {
        log::warn!("Dashboard disabled: cannot create {}: {e}", dir.display());
        return;
    }
    let listener = match TcpListener::bind(bind) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("Dashboard disabled: cannot listen on {bind}: {e}");
            return;
        }
    };
    let started = unix_now();
    let page = PageData {
        dir: dir.clone(),
        password: rules.password.clone(),
        version: global.version.clone(),
        started,
        retention: u64::from(rules.retention_days) * 86_400,
    };
    let recorder = Recorder {
        dir,
        global: Arc::downgrade(global),
        chat,
        retention: page.retention,
        online: HashMap::new(),
    };
    let spawned = std::thread::Builder::new()
        .name("dashboard-recorder".into())
        .spawn(move || recorder.run())
        .and_then(|_| {
            std::thread::Builder::new()
                .name("dashboard-http".into())
                .spawn(move || serve(&listener, &page))
        });
    match spawned {
        Ok(_) => log::info!("Dashboard on http://{bind}/"),
        Err(e) => log::warn!("Dashboard disabled: {e}"),
    }
}

fn bind_address(rules: &DashboardRules) -> Option<SocketAddr> {
    let Ok(bind) = rules.bind.parse::<SocketAddr>() else {
        log::warn!(
            "Dashboard disabled: dashboard.bind {:?} is no address with port",
            rules.bind
        );
        return None;
    };
    if !bind.ip().is_loopback() && rules.password.is_empty() {
        log::warn!(
            "Dashboard disabled: dashboard.bind is not a loopback address and dashboard.password is empty"
        );
        return None;
    }
    Some(bind)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn append(dir: &Path, file: &str, line: &str) {
    let written = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(file))
        .and_then(|mut f| writeln!(f, "{line}"));
    if let Err(e) = written {
        log::warn!("Dashboard: cannot write {file}: {e}");
    }
}

/// The recorder thread's state.
struct Recorder {
    dir: PathBuf,
    global: Weak<Global>,
    chat: Receiver<(String, String)>,
    retention: u64,
    /// Online players by UUID, as last seen.
    online: HashMap<u128, String>,
}

impl Recorder {
    fn run(mut self) {
        self.prune();
        append(
            &self.dir,
            EVENTS,
            &json!({"t": unix_now(), "e": "start"}).to_string(),
        );
        let mut next_poll = Instant::now();
        let mut next_count = Instant::now();
        let mut next_prune = Instant::now() + Duration::from_hours(24);
        loop {
            match self
                .chat
                .recv_timeout(next_poll.saturating_duration_since(Instant::now()))
            {
                Ok((name, text)) => {
                    let line = json!({"t": unix_now(), "n": name, "m": text});
                    append(&self.dir, CHAT, &line.to_string());
                    if Instant::now() < next_poll {
                        continue;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            next_poll = Instant::now() + POLL;
            if !self.poll() {
                return;
            }
            let now = Instant::now();
            if now >= next_count {
                next_count = now + COUNT_EVERY;
                append(
                    &self.dir,
                    COUNTS,
                    &format!("{},{}", unix_now(), self.online.len()),
                );
            }
            if now >= next_prune {
                next_prune = now + Duration::from_hours(24);
                self.prune();
            }
        }
    }

    /// Writes the joins and leaves since the last look; `false` once the server is gone.
    fn poll(&mut self) -> bool {
        let Some(global) = self.global.upgrade() else {
            return false;
        };
        let now: BTreeMap<u128, String> = global
            .players
            .snapshot()
            .into_iter()
            .map(|p| (p.uuid.0, p.name))
            .collect();
        drop(global);
        let t = unix_now();
        self.online.retain(|uuid, name| {
            let stays = now.contains_key(uuid);
            if !stays {
                let line = json!({"t": t, "e": "leave", "n": name, "u": format!("{uuid:032x}")});
                append(&self.dir, EVENTS, &line.to_string());
            }
            stays
        });
        for (uuid, name) in now {
            if !self.online.contains_key(&uuid) {
                let line = json!({"t": t, "e": "join", "n": name, "u": format!("{uuid:032x}")});
                append(&self.dir, EVENTS, &line.to_string());
                self.online.insert(uuid, name);
            }
        }
        true
    }

    /// Drops lines older than the retention from every file.
    fn prune(&self) {
        let oldest = unix_now().saturating_sub(self.retention);
        for file in [EVENTS, COUNTS, CHAT] {
            let path = self.dir.join(file);
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let kept: Vec<&str> = text
                .lines()
                .filter(|l| line_time(l).is_some_and(|t| t >= oldest))
                .collect();
            if kept.len() == text.lines().count() {
                continue;
            }
            let tmp = path.with_extension("tmp");
            let mut out = kept.join("\n");
            if !out.is_empty() {
                out.push('\n');
            }
            if let Err(e) = fs::write(&tmp, out).and_then(|()| fs::rename(&tmp, &path)) {
                log::warn!("Dashboard: cannot prune {file}: {e}");
            }
        }
    }
}

/// The time of a line of any of the files.
fn line_time(line: &str) -> Option<u64> {
    if line.starts_with('{') {
        serde_json::from_str::<Value>(line).ok()?.get("t")?.as_u64()
    } else {
        line.split(',').next()?.parse().ok()
    }
}

/// What the web thread needs.
struct PageData {
    dir: PathBuf,
    password: String,
    version: String,
    started: u64,
    retention: u64,
}

fn serve(listener: &TcpListener, page: &PageData) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if let Err(e) = answer(stream, page) {
            log::debug!("Dashboard request failed: {e}");
        }
    }
}

fn answer(mut stream: TcpStream, page: &PageData) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut head = Vec::new();
    let mut reader = BufReader::new(stream.try_clone()?).take(8192);
    loop {
        let before = head.len();
        reader.read_until(b'\n', &mut head)?;
        if head.len() == before || head.ends_with(b"\r\n\r\n") || head.ends_with(b"\n\n") {
            break;
        }
    }
    let head = String::from_utf8_lossy(&head);
    let path = head.split_whitespace().nth(1).unwrap_or("/");
    if !page.password.is_empty() && !authorised(&head, &page.password) {
        let body = "Authentication required";
        return write!(
            stream,
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"dashboard\", charset=\"UTF-8\"\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }
    let (status, kind, body) = match path {
        "/" | "/index.html" => ("200 OK", "text/html; charset=utf-8", PAGE.to_owned()),
        "/data.json" => (
            "200 OK",
            "application/json",
            data(page, unix_now()).to_string(),
        ),
        _ => ("404 Not Found", "text/plain", "Not found".to_owned()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body.as_bytes())
}

/// Basic authentication with `password` and any user name.
fn authorised(head: &str, password: &str) -> bool {
    let given = head.lines().find_map(|l| {
        let (name, value) = l.split_once(':')?;
        if !name.trim().eq_ignore_ascii_case("authorization") {
            return None;
        }
        let value = value.trim();
        let (scheme, token) = value.split_once(' ')?;
        scheme
            .eq_ignore_ascii_case("basic")
            .then(|| base64(token.trim()))?
    });
    let Some(given) = given else { return false };
    let Some(colon) = given.iter().position(|&b| b == b':') else {
        return false;
    };
    let given = &given[colon + 1..];
    let wanted = password.as_bytes();
    given.len() == wanted.len()
        && given
            .iter()
            .zip(wanted)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0u8);
    for c in text.bytes().take_while(|&c| c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = ((bits & 0xff) << 6) | u32::from(v);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push(u8::try_from((bits >> count) & 0xff).unwrap_or(0));
        }
    }
    Some(out)
}

fn read_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|t| t.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The page's data: version, start, online players, counts, sessions and chat.
fn data(page: &PageData, now: u64) -> Value {
    let shown = now.saturating_sub(SHOWN_DAYS * 86_400);
    let counts: Vec<(u64, u64)> = read_lines(&page.dir.join(COUNTS))
        .iter()
        .filter_map(|l| {
            let (t, n) = l.split_once(',')?;
            Some((t.parse().ok()?, n.parse().ok()?))
        })
        .collect();
    let (mut sessions, online) = sessions(&read_lines(&page.dir.join(EVENTS)), &counts);
    sessions.retain(|s| s.2.is_none_or(|end| end >= shown));
    let sessions: Vec<Value> = sessions
        .iter()
        .rev()
        .take(SHOWN_ROWS)
        .map(|(name, from, to)| json!({"name": name, "from": from, "to": to}))
        .collect();
    let chat: Vec<Value> = {
        let lines = read_lines(&page.dir.join(CHAT));
        let skip = lines.len().saturating_sub(SHOWN_ROWS);
        lines[skip..]
            .iter()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect()
    };
    json!({
        "now": now,
        "version": page.version,
        "started": page.started,
        "retentionDays": page.retention / 86_400,
        "online": online.iter().map(|(name, since)| json!({"name": name, "since": since})).collect::<Vec<_>>(),
        "counts": counts.iter().filter(|c| c.0 >= shown).map(|c| [c.0, c.1]).collect::<Vec<_>>(),
        "sessions": sessions,
        "chat": chat,
    })
}

/// A finished session: name, start, end (`None` while online).
type Session = (String, u64, Option<u64>);

/// The sessions of the event lines, oldest first, and the players online now with their
/// join time. A server start ends every open session at the last player count before it.
fn sessions(events: &[String], counts: &[(u64, u64)]) -> (Vec<Session>, Vec<(String, u64)>) {
    let mut done = Vec::new();
    let mut open: BTreeMap<String, (String, u64)> = BTreeMap::new();
    for line in events {
        let Ok(e) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let t = e.get("t").and_then(Value::as_u64).unwrap_or(0);
        let uuid = e.get("u").and_then(Value::as_str).unwrap_or("").to_owned();
        let name = e.get("n").and_then(Value::as_str).unwrap_or("").to_owned();
        match e.get("e").and_then(Value::as_str) {
            Some("join") => {
                open.insert(uuid, (name, t));
            }
            Some("leave") => {
                if let Some((name, from)) = open.remove(&uuid) {
                    done.push((name, from, Some(t)));
                }
            }
            Some("start") => {
                let last = counts.partition_point(|c| c.0 < t);
                let end = last.checked_sub(1).map_or(t, |i| counts[i].0);
                for (_, (name, from)) in std::mem::take(&mut open) {
                    done.push((name, from, Some(end.max(from))));
                }
            }
            _ => {}
        }
    }
    let mut online: Vec<(String, u64)> = open.into_values().collect();
    online.sort_by_key(|o| o.1);
    for (name, from) in &online {
        done.push((name.clone(), *from, None));
    }
    done.sort_by_key(|s| s.1);
    (done, online)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_pair_joins_and_end_at_restart() {
        let events: Vec<String> = [
            r#"{"t":100,"e":"start"}"#,
            r#"{"t":110,"e":"join","n":"Alex","u":"a"}"#,
            r#"{"t":120,"e":"join","n":"Steve","u":"s"}"#,
            r#"{"t":200,"e":"leave","n":"Alex","u":"a"}"#,
            r#"{"t":400,"e":"start"}"#,
            r#"{"t":410,"e":"join","n":"Alex","u":"a"}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        let counts = [(160, 2), (220, 1), (280, 1)];
        let (done, online) = sessions(&events, &counts);
        assert_eq!(
            done,
            vec![
                ("Alex".to_owned(), 110, Some(200)),
                ("Steve".to_owned(), 120, Some(280)),
                ("Alex".to_owned(), 410, None),
            ]
        );
        assert_eq!(online, vec![("Alex".to_owned(), 410)]);
    }

    #[test]
    fn basic_auth_checks_the_password() {
        // "admin:secret" and "x:wrong"
        let ok = "GET / HTTP/1.1\r\nAuthorization: Basic YWRtaW46c2VjcmV0\r\n\r\n";
        let bad = "GET / HTTP/1.1\r\nauthorization: basic eDp3cm9uZw==\r\n\r\n";
        assert!(authorised(ok, "secret"));
        assert!(!authorised(bad, "secret"));
        assert!(!authorised("GET / HTTP/1.1\r\n\r\n", "secret"));
    }
}
