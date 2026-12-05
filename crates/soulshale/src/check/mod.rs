//! `soulshale check`: which plugins of a Paper, Spigot or Bukkit server are expected to work on
//! Soulshale, before switching. Reads the folder only: the plugin jars (their descriptor and
//! what their classes refer to, without running them), the results of the Bukkit layer's plugin
//! tests and its API gaps that ship with the binary, and the settings and worlds the first
//! start would take over.

mod jar;
mod output;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use soulshale_config::{LEGACY_FILE, PROPERTIES_FILE, SOULSHALE_FILE, ServerProperties};

use jar::Jar;

/// The results of the Bukkit layer's plugin tests (`known-plugins.tsv`).
const KNOWN_PLUGINS: &str = include_str!("../../data/known-plugins.tsv");
/// What the Bukkit layer does not implement of the Paper API (`bukkit-api-gaps.tsv`).
const API_GAPS: &str = include_str!("../../data/bukkit-api-gaps.tsv");
/// The newest class file version the Bukkit layer's Java runtime (Java 25) loads.
const MAX_CLASS_VERSION: u16 = 69;
/// The API methods a reason names at most.
const NAMED_GAPS: usize = 3;

/// What a plugin is expected to do on Soulshale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Works,
    Limits,
    NotWorking,
    Unknown,
}

impl Verdict {
    /// How the table shows it.
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Works => "works",
            Verdict::Limits => "works with limits",
            Verdict::NotWorking => "known not to work",
            Verdict::Unknown => "unknown",
        }
    }

    /// Its name in the JSON output.
    pub fn key(self) -> &'static str {
        match self {
            Verdict::Works => "works",
            Verdict::Limits => "limits",
            Verdict::NotWorking => "not_working",
            Verdict::Unknown => "unknown",
        }
    }
}

/// One plugin jar and what is expected of it.
#[derive(Debug)]
pub struct Row {
    pub file: String,
    pub name: String,
    pub version: String,
    pub verdict: Verdict,
    pub reason: String,
    /// The plugins it cannot load without.
    pub depend: Vec<String>,
    /// The API methods it calls that the Bukkit layer does not implement (`Type.method`).
    pub gaps: Vec<String>,
    /// The server internals its classes refer to.
    pub internals: Vec<&'static str>,
    /// The server internals its strings name (looked up by reflection).
    pub reflection: Vec<&'static str>,
}

/// The whole result.
#[derive(Debug, Default)]
pub struct Report {
    pub dir: PathBuf,
    pub plugins: Vec<Row>,
    /// Jars in `plugins/` that are no plugins, with why.
    pub skipped: Vec<(String, String)>,
    /// What the first start would take over, one line each.
    pub migration: Vec<String>,
}

pub fn run(mut args: impl Iterator<Item = String>, usage: &str) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut json = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--dir" => match args.next() {
                Some(path) => dir = PathBuf::from(path),
                None => return invalid(&arg, usage),
            },
            path if !path.starts_with('-') => dir = PathBuf::from(path),
            _ => return invalid(&arg, usage),
        }
    }
    if !dir.is_dir() {
        eprintln!("{} is no folder", dir.display());
        return ExitCode::FAILURE;
    }
    let report = check(&dir);
    if json {
        println!("{}", output::json(&report));
    } else {
        print!("{}", output::table(&report, output::color()));
    }
    ExitCode::SUCCESS
}

fn invalid(arg: &str, usage: &str) -> ExitCode {
    eprintln!("Invalid option {arg:?}\n\n{usage}");
    ExitCode::FAILURE
}

/// Checks the server folder `dir`.
pub fn check(dir: &Path) -> Report {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("plugins"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jar")))
        .collect();
    files.sort();
    let jars = read_all(&files);
    let known = Known::parse(KNOWN_PLUGINS);
    let gaps = Gaps::parse(API_GAPS);
    let present: HashSet<String> = jars
        .iter()
        .filter_map(|(_, jar)| jar.as_ref().ok()?.descriptor.as_ref())
        .flat_map(|d| std::iter::once(&d.name).chain(&d.provides))
        .map(|n| n.to_lowercase())
        .collect();
    let mut report = Report {
        dir: dir.to_path_buf(),
        migration: migration(dir),
        ..Report::default()
    };
    for (path, jar) in &jars {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match jar {
            Err(e) => report.skipped.push((file, e.clone())),
            Ok(jar) => match &jar.descriptor {
                None => report.skipped.push((
                    file,
                    "no plugin.yml or paper-plugin.yml: not a Bukkit or Paper plugin".to_owned(),
                )),
                Some(d) => report
                    .plugins
                    .push(evaluate(file, jar, d, &present, &known, &gaps)),
            },
        }
    }
    propagate(&mut report.plugins);
    report
        .plugins
        .sort_by_key(|row| (row.name.to_lowercase(), row.file.clone()));
    report
}

/// Reads the jars, on as many threads as there are cores.
fn read_all(files: &[PathBuf]) -> Vec<(PathBuf, Result<Jar, String>)> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(files.len()));
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(files.len());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let jar = jar::read(path);
                    out.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((path.clone(), jar));
                }
            });
        }
    });
    let mut out = out
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What is expected of one plugin jar.
fn evaluate(
    file: String,
    jar: &Jar,
    d: &jar::Descriptor,
    present: &HashSet<String>,
    known: &Known,
    gaps: &Gaps,
) -> Row {
    let gaps = gaps.called(jar);
    let (verdict, reason) = verdict(jar, d, present, known, &gaps);
    Row {
        file,
        name: d.name.clone(),
        version: d.version.clone(),
        verdict,
        reason,
        depend: d.depend.clone(),
        gaps,
        internals: jar.internals.iter().copied().collect(),
        reflection: jar.reflection.iter().copied().collect(),
    }
}

fn verdict(
    jar: &Jar,
    d: &jar::Descriptor,
    present: &HashSet<String>,
    known: &Known,
    gaps: &[String],
) -> (Verdict, String) {
    let missing: Vec<&str> = d
        .depend
        .iter()
        .filter(|n| !present.contains(&n.to_lowercase()))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return (
            Verdict::NotWorking,
            format!("needs {}, which is not in plugins/", missing.join(", ")),
        );
    }
    if jar.class_version > MAX_CLASS_VERSION {
        return (
            Verdict::NotWorking,
            format!(
                "built for Java {}; the Bukkit layer runs Java 25",
                jar.class_version.saturating_sub(44)
            ),
        );
    }
    let server = soulshale_data::version::VERSION_ID;
    if let Some(api) = &d.api_version
        && numbers(api) > numbers(server)
    {
        return (
            Verdict::NotWorking,
            format!("made for Minecraft {api} (api-version), newer than {server}"),
        );
    }
    if let Some(k) = known.get(&d.name) {
        let mut reason = k.reason.to_owned();
        if !k.version.is_empty() && k.version != d.version {
            reason.push_str(&format!(" (version {} tested)", k.version));
        }
        return (k.verdict, reason);
    }
    let named = || {
        let mut text = gaps[..gaps.len().min(NAMED_GAPS)].join(", ");
        if gaps.len() > NAMED_GAPS {
            text.push_str(&format!(" and {} more", gaps.len() - NAMED_GAPS));
        }
        text
    };
    if !jar.internals.is_empty() {
        let list: Vec<&str> = jar.internals.iter().copied().collect();
        let mut reason = format!(
            "not tested; uses server internals ({}), which the Bukkit layer provides only in part",
            list.join(", ")
        );
        if !gaps.is_empty() {
            reason.push_str(&format!(
                "; calls API it does not implement yet: {}",
                named()
            ));
        }
        return (Verdict::Unknown, reason);
    }
    if !gaps.is_empty() {
        return (
            Verdict::Limits,
            format!(
                "not tested; calls API the Bukkit layer does not implement yet: {}",
                named()
            ),
        );
    }
    let mut reason = "not tested; uses only API the Bukkit layer implements".to_owned();
    if !jar.reflection.is_empty() {
        let list: Vec<&str> = jar.reflection.iter().copied().collect();
        reason.push_str(&format!(
            "; may look up server internals by name ({})",
            list.join(", ")
        ));
    }
    (Verdict::Works, reason)
}

/// A plugin that needs one that is known not to work does not work either.
fn propagate(rows: &mut [Row]) {
    loop {
        let broken: HashSet<String> = rows
            .iter()
            .filter(|r| r.verdict == Verdict::NotWorking)
            .map(|r| r.name.to_lowercase())
            .collect();
        let mut changed = false;
        for row in rows.iter_mut().filter(|r| r.verdict != Verdict::NotWorking) {
            if let Some(dep) = row
                .depend
                .iter()
                .find(|d| broken.contains(&d.to_lowercase()))
            {
                row.verdict = Verdict::NotWorking;
                row.reason = format!("needs {dep}, which is known not to work");
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

/// The numbers of a version (`26.3.1` → `[26, 3, 1]`), up to the first part that is none.
fn numbers(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map_while(|part| part.trim().parse().ok())
        .collect()
}

/// A plugin of the Bukkit layer's plugin tests.
struct KnownPlugin {
    verdict: Verdict,
    version: &'static str,
    reason: &'static str,
}

/// The plugins of the Bukkit layer's plugin tests, by lower-case name.
struct Known(HashMap<String, KnownPlugin>);

impl Known {
    fn parse(text: &'static str) -> Known {
        let plugins = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let name = fields.next()?;
                let verdict = match fields.next()? {
                    "works" => Verdict::Works,
                    "limits" => Verdict::Limits,
                    "not" => Verdict::NotWorking,
                    _ => return None,
                };
                let version = fields.next()?;
                let reason = fields.next()?;
                Some((
                    name.to_lowercase(),
                    KnownPlugin {
                        verdict,
                        version,
                        reason,
                    },
                ))
            })
            .collect();
        Known(plugins)
    }

    fn get(&self, name: &str) -> Option<&KnownPlugin> {
        self.0.get(&name.to_lowercase())
    }
}

/// The Paper API methods the Bukkit layer does not implement.
struct Gaps {
    /// By the interface that declares them: name plus descriptor.
    methods: HashMap<&'static str, HashSet<&'static str>>,
    /// Each API type that inherits some of them: those supertypes.
    supertypes: HashMap<&'static str, Vec<&'static str>>,
}

impl Gaps {
    fn parse(text: &'static str) -> Gaps {
        let mut gaps = Gaps {
            methods: HashMap::new(),
            supertypes: HashMap::new(),
        };
        for line in text.lines() {
            let mut fields = line.split('\t');
            match (fields.next(), fields.next(), fields.next()) {
                (Some("M"), Some(owner), Some(method)) => {
                    gaps.methods.entry(owner).or_default().insert(method);
                }
                (Some("S"), Some(owner), Some(supers)) => {
                    gaps.supertypes.insert(owner, supers.split(',').collect());
                }
                _ => {}
            }
        }
        gaps
    }

    /// The calls of `jar` to methods the layer does not implement, as `Type.method`.
    fn called(&self, jar: &Jar) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (owner, method) in &jar.calls {
            // Bukkit's static methods hand over to the server's.
            let owner = if owner == "org/bukkit/Bukkit" {
                "org/bukkit/Server"
            } else {
                owner.as_str()
            };
            let inherited = self.supertypes.get(owner).into_iter().flatten().copied();
            let declaring = std::iter::once(owner).chain(inherited).find(|t| {
                self.methods
                    .get(t)
                    .is_some_and(|m| m.contains(method.as_str()))
            });
            if let Some(declaring) = declaring {
                let simple = declaring.rsplit('/').next().unwrap_or(declaring);
                let name = method.split('(').next().unwrap_or(method);
                let shown = format!("{}.{name}", simple.replace('$', "."));
                if !out.contains(&shown) {
                    out.push(shown);
                }
            }
        }
        out.sort();
        out
    }
}

/// What the first start in `dir` would take over, as its log would say it.
fn migration(dir: &Path) -> Vec<String> {
    if dir.join(SOULSHALE_FILE).exists() || dir.join(LEGACY_FILE).exists() {
        return vec![format!(
            "{SOULSHALE_FILE} exists already: the server starts with it and migrates nothing"
        )];
    }
    if !soulshale_config::migrate::is_bukkit_folder(dir) {
        return vec![
            "No bukkit.yml, spigot.yml or Paper config/ files: the first start writes the \
             default soulshale.toml"
                .to_owned(),
        ];
    }
    let map = std::fs::read(dir.join(PROPERTIES_FILE))
        .map(|bytes| soulshale_config::properties::parse(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default();
    let properties = ServerProperties::from_map(&map);
    soulshale_config::migrate::migrate(dir, &properties)
        .map(|m| m.log)
        .unwrap_or_default()
        .into_iter()
        // The plugins are what the rest of the check is about.
        .filter(|line| !line.starts_with("plugins/:"))
        .collect()
}

#[cfg(test)]
mod tests;
