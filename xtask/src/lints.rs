//! `cargo xtask lints [--update]`: the clean-code ratchet (#502).
//!
//! Runs clippy over the workspace and holds every warning against the committed baseline
//! `lint-baseline.toml`: the warnings of each lint in each file and the length of each source
//! file. Existing debt may only shrink; a warning or an oversized file beyond the baseline fails
//! the check. `--update` writes the current state as the new baseline, but refuses to grow the
//! debt of a crate (warnings may move between the files of one crate, for example when a file is
//! split) or to let a file grow past its recorded length.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::Result;

/// The baseline file, relative to the repository root.
const BASELINE: &str = "lint-baseline.toml";
/// Source files may have at most this many lines unless the baseline records more.
const MAX_FILE_LINES: usize = 1500;
/// At most this many warnings are shown per failing file and lint.
const SHOW: usize = 10;
/// The crash-point lints. Like clippy's own exemption of `#[cfg(test)]` code (clippy.toml), they
/// do not apply to integration tests, benches, examples and build scripts: a panic there fails a
/// test or a build, never a running server.
const CRASH_LINTS: [&str; 5] = [
    "clippy::unwrap_used",
    "clippy::expect_used",
    "clippy::panic",
    "clippy::todo",
    "clippy::unimplemented",
];
const EXEMPT_TARGETS: [&str; 4] = ["test", "bench", "example", "custom-build"];

/// Warnings per file and lint, with the rendered messages to show when the count is too high.
#[derive(Default)]
struct Found {
    counts: BTreeMap<String, BTreeMap<String, usize>>,
    rendered: BTreeMap<(String, String), Vec<String>>,
}

/// The recorded debt: warnings per file and lint, lines per oversized file.
#[derive(Default)]
struct Baseline {
    lints: BTreeMap<String, BTreeMap<String, usize>>,
    lines: BTreeMap<String, usize>,
}

pub fn run(root: &Path, args: &[&str]) -> Result<()> {
    let update = match args {
        [] => false,
        ["--update"] => true,
        _ => return Err("usage: cargo xtask lints [--update]".to_owned()),
    };
    let found = clippy(root)?;
    let lines = file_lines(root)?;
    let path = root.join(BASELINE);
    let baseline = if path.is_file() {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{BASELINE}: {e}"))?;
        Some(parse(&text)?)
    } else {
        None
    };
    if update {
        if let Some(old) = &baseline {
            refuse_growth(old, &found, &lines)?;
        }
        let new = Baseline {
            lints: found.counts,
            lines: lines
                .into_iter()
                .filter(|(_, n)| *n > MAX_FILE_LINES)
                .collect(),
        };
        std::fs::write(&path, render(&new)).map_err(|e| format!("{BASELINE}: {e}"))?;
        println!("lints: wrote {BASELINE} ({})", summary(&new));
        return Ok(());
    }
    let baseline = baseline.ok_or_else(|| {
        format!("{BASELINE} is missing; create it with `cargo xtask lints --update`")
    })?;
    check(&baseline, &found, &lines)
}

/// Compares the current state with the baseline and prints every excess.
fn check(baseline: &Baseline, found: &Found, lines: &BTreeMap<String, usize>) -> Result<()> {
    let mut failures = 0;
    let mut below = 0;
    for (file, lints) in &found.counts {
        for (lint, &count) in lints {
            let allowed = recorded(&baseline.lints, file, lint);
            if count > allowed {
                failures += 1;
                eprintln!("{file}: {count} × {lint}, the baseline allows {allowed}:");
                let shown = found.rendered.get(&(file.clone(), lint.clone()));
                for message in shown.into_iter().flatten().take(SHOW) {
                    eprintln!("{message}");
                }
            }
        }
    }
    for (file, lints) in &baseline.lints {
        for (lint, &allowed) in lints {
            if recorded(&found.counts, file, lint) < allowed {
                below += 1;
            }
        }
    }
    for (file, &n) in lines {
        let allowed = baseline
            .lines
            .get(file)
            .copied()
            .unwrap_or(0)
            .max(MAX_FILE_LINES);
        if n > allowed {
            failures += 1;
            eprintln!(
                "{file}: {n} lines, at most {allowed} allowed: split it along a clear seam \
                 instead of growing it"
            );
        }
    }
    below += baseline
        .lines
        .iter()
        .filter(|(file, n)| lines.get(*file).copied().unwrap_or(0) < **n)
        .count();
    if below > 0 {
        println!(
            "lints: {below} baseline entries are above the current state; lower them with \
             `cargo xtask lints --update` and commit {BASELINE}"
        );
    }
    if failures > 0 {
        return Err(format!(
            "lints: {failures} new clean-code violations (see above). Fix them; an `allow` needs \
             `reason = \"...\"`. The rules are in CONTRIBUTING.md (Clean code)."
        ));
    }
    println!("lints: no new violations");
    Ok(())
}

/// `--update` must not raise the debt: per crate and lint the total may not grow, and no file
/// may grow past its recorded length (or past the limit when it has none).
fn refuse_growth(old: &Baseline, found: &Found, lines: &BTreeMap<String, usize>) -> Result<()> {
    let totals = |lints: &BTreeMap<String, BTreeMap<String, usize>>| {
        let mut out: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (file, by_lint) in lints {
            for (lint, n) in by_lint {
                *out.entry((crate_of(file).to_owned(), lint.clone()))
                    .or_default() += n;
            }
        }
        out
    };
    let before = totals(&old.lints);
    let mut grown = Vec::new();
    for ((krate, lint), n) in totals(&found.counts) {
        let was = before
            .get(&(krate.clone(), lint.clone()))
            .copied()
            .unwrap_or(0);
        if n > was {
            grown.push(format!("{krate}: {n} × {lint} (baseline {was})"));
        }
    }
    for (file, &n) in lines {
        let allowed = old
            .lines
            .get(file)
            .copied()
            .unwrap_or(0)
            .max(MAX_FILE_LINES);
        if n > allowed {
            grown.push(format!("{file}: {n} lines (at most {allowed})"));
        }
    }
    if grown.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "lints --update only lowers the baseline; fix these first:\n  {}",
            grown.join("\n  ")
        ))
    }
}

/// The crate a file belongs to: its first two path components (`crates/x`, `tools/x`,
/// `examples/x`, `OUT_DIR/x`) or the first one (`xtask`).
fn crate_of(file: &str) -> &str {
    let mut parts = file.match_indices('/');
    let end = match file.split('/').next() {
        Some("crates" | "tools" | "examples" | "OUT_DIR") => parts.nth(1),
        _ => parts.next(),
    };
    end.map_or(file, |(i, _)| &file[..i])
}

fn recorded(map: &BTreeMap<String, BTreeMap<String, usize>>, file: &str, lint: &str) -> usize {
    map.get(file)
        .and_then(|l| l.get(lint))
        .copied()
        .unwrap_or(0)
}

/// Runs clippy with JSON messages and counts its warnings per file and lint. Errors fail.
fn clippy(root: &Path) -> Result<Found> {
    println!("== cargo clippy --workspace --all-targets --all-features --locked");
    let mut child = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()))
        .current_dir(root)
        .args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--locked",
        ])
        .arg("--message-format=json")
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cargo clippy: {e}"))?;
    let stdout = child.stdout.take().ok_or("cargo clippy: no output")?;
    let root_prefix = format!("{}/", root.display());
    let mut found = Found::default();
    let mut seen = BTreeSet::new();
    let mut errors = 0;
    for json in BufReader::new(stdout).lines() {
        let json = json.map_err(|e| format!("cargo clippy: {e}"))?;
        let Ok(message) = serde_json::from_str::<Value>(&json) else {
            continue;
        };
        if message["reason"] != "compiler-message" {
            continue;
        }
        let diagnostic = &message["message"];
        let rendered = diagnostic["rendered"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        match diagnostic["level"].as_str() {
            Some("warning") => {}
            Some("error") => {
                errors += 1;
                eprint!("{rendered}");
                continue;
            }
            _ => continue,
        }
        let Some((file, line_no, column)) = primary_span(diagnostic, &root_prefix) else {
            continue;
        };
        let lint = diagnostic["code"]["code"]
            .as_str()
            .unwrap_or("warnings")
            .to_owned();
        let kind = message["target"]["kind"][0].as_str().unwrap_or_default();
        if CRASH_LINTS.contains(&lint.as_str()) && EXEMPT_TARGETS.contains(&kind) {
            continue;
        }
        if !seen.insert((file.clone(), line_no, column, lint.clone())) {
            continue;
        }
        *found
            .counts
            .entry(file.clone())
            .or_default()
            .entry(lint.clone())
            .or_default() += 1;
        found
            .rendered
            .entry((file, lint))
            .or_default()
            .push(rendered);
    }
    let status = child.wait().map_err(|e| format!("cargo clippy: {e}"))?;
    if errors > 0 || !status.success() {
        return Err(format!("cargo clippy failed ({errors} errors, {status})"));
    }
    Ok(found)
}

/// The workspace file of a diagnostic: its primary span, followed out of macros defined
/// elsewhere. Generated files under a build script's `OUT_DIR` become `OUT_DIR/<package>/<file>`
/// so the baseline does not depend on the build directory.
fn primary_span(diagnostic: &Value, root_prefix: &str) -> Option<(String, u64, u64)> {
    let mut span = diagnostic["spans"]
        .as_array()?
        .iter()
        .find(|s| s["is_primary"] == true)?;
    loop {
        let file = span["file_name"].as_str()?;
        let file = file.strip_prefix(root_prefix).unwrap_or(file);
        let in_tree = !file.starts_with('/') && !file.starts_with('<');
        if let Some((build, generated)) = file.split_once("/out/")
            && let Some(package) = build.rsplit('/').next()
        {
            let package = package
                .rsplit_once('-')
                .map_or(package, |(name, _hash)| name);
            let file = format!("OUT_DIR/{package}/{generated}");
            return Some((
                file,
                span["line_start"].as_u64()?,
                span["column_start"].as_u64()?,
            ));
        }
        if in_tree {
            let (line, column) = (span["line_start"].as_u64()?, span["column_start"].as_u64()?);
            return Some((file.to_owned(), line, column));
        }
        span = &span["expansion"]["span"];
        if span.is_null() {
            return None;
        }
    }
}

/// Line counts of the tracked Rust sources.
fn file_lines(root: &Path) -> Result<BTreeMap<String, usize>> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "-z", "--", "*.rs"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!("git ls-files: {}", out.status));
    }
    let mut lines = BTreeMap::new();
    for file in out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty()) {
        let file = String::from_utf8_lossy(file).into_owned();
        // A file deleted in the work tree but still in the index is simply skipped.
        let Ok(text) = std::fs::read_to_string(root.join(&file)) else {
            continue;
        };
        lines.insert(file, text.lines().count());
    }
    Ok(lines)
}

fn parse(text: &str) -> Result<Baseline> {
    let value: toml::Table = text.parse().map_err(|e| format!("{BASELINE}: {e}"))?;
    let count = |v: &toml::Value, at: &str| {
        v.as_integer()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| format!("{BASELINE}: {at}: expected a count"))
    };
    let mut baseline = Baseline::default();
    if let Some(lines) = value.get("lines").and_then(toml::Value::as_table) {
        for (file, n) in lines {
            baseline.lines.insert(file.clone(), count(n, file)?);
        }
    }
    if let Some(lints) = value.get("lints").and_then(toml::Value::as_table) {
        for (file, by_lint) in lints {
            let by_lint = by_lint
                .as_table()
                .ok_or_else(|| format!("{BASELINE}: {file}"))?;
            let entry = baseline.lints.entry(file.clone()).or_default();
            for (lint, n) in by_lint {
                entry.insert(lint.clone(), count(n, lint)?);
            }
        }
    }
    Ok(baseline)
}

fn render(baseline: &Baseline) -> String {
    let mut out = String::from(
        "# The clean-code ratchet (#502): existing debt that may only shrink. Checked by\n\
         # `cargo xtask lints` (part of scripts/quick-check.sh); lower it with\n\
         # `cargo xtask lints --update` after a clean-up. Never raise it by hand.\n\
         \n\
         # Source files longer than 1500 lines: they may not grow.\n\
         [lines]\n",
    );
    for (file, n) in &baseline.lines {
        let _ = writeln!(out, "\"{file}\" = {n}");
    }
    for (file, lints) in &baseline.lints {
        let _ = write!(out, "\n[lints.\"{file}\"]\n");
        for (lint, n) in lints {
            let _ = writeln!(out, "\"{lint}\" = {n}");
        }
    }
    out
}

fn summary(baseline: &Baseline) -> String {
    let warnings: usize = baseline.lints.values().flat_map(BTreeMap::values).sum();
    format!(
        "{warnings} warnings, {} oversized files",
        baseline.lines.len()
    )
}
