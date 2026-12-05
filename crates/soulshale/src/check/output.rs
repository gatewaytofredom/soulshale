//! How `soulshale check` shows its result: a table for the console, or JSON.

use std::fmt::Write as _;
use std::io::IsTerminal as _;

use super::{Report, Verdict};

/// The widest plugin name and version the table shows in full.
const NAME_WIDTH: usize = 32;
const VERSION_WIDTH: usize = 20;
/// The longest migration line the table shows in full.
const MIGRATION_WIDTH: usize = 220;

/// Whether the table gets colours: on a terminal, unless `SOULSHALE_COLOR` or `NO_COLOR` say
/// otherwise.
pub fn color() -> bool {
    match std::env::var("SOULSHALE_COLOR").as_deref() {
        Ok("always") => {
            crate::terminal::enable_vt();
            return true;
        }
        Ok("never") => return false,
        _ => {}
    }
    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return false;
    }
    std::io::stdout().is_terminal() && crate::terminal::enable_vt()
}

/// `text`, cut to `max` characters.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

/// `text` in the colour of `code` (an SGR code) when colours are on.
fn paint(text: &str, code: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

fn verdict_color(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Works => "32",
        Verdict::Limits => "33",
        Verdict::NotWorking => "31",
        Verdict::Unknown => "90",
    }
}

/// The counts of the summary: works, limits, not working, unknown.
fn counts(report: &Report) -> [usize; 4] {
    let mut counts = [0; 4];
    for row in &report.plugins {
        counts[match row.verdict {
            Verdict::Works => 0,
            Verdict::Limits => 1,
            Verdict::NotWorking => 2,
            Verdict::Unknown => 3,
        }] += 1;
    }
    counts
}

/// The summary line.
pub fn summary(report: &Report) -> String {
    let [works, limits, not, unknown] = counts(report);
    let total = report.plugins.len();
    if total == 0 {
        return "No Paper, Spigot or Bukkit plugins in plugins/.".to_owned();
    }
    let plural = if total == 1 {
        "plugin is"
    } else {
        "plugins are"
    };
    let mut text = format!("{} of {total} {plural} expected to work", works + limits);
    if limits > 0 {
        let _ = write!(text, " ({limits} of them with limits)");
    }
    if not > 0 {
        let _ = write!(text, ", {not} known not to work");
    }
    if unknown > 0 {
        let _ = write!(text, ", {unknown} unknown");
    }
    text.push('.');
    text
}

/// The table for the console.
pub fn table(report: &Report, color: bool) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Plugins in {} on Soulshale {} (Minecraft {})\n",
        report.dir.join("plugins").display(),
        env!("CARGO_PKG_VERSION"),
        soulshale_data::version::VERSION_ID
    );
    if !report.plugins.is_empty() {
        let names: Vec<String> = report
            .plugins
            .iter()
            .map(|r| cut(&r.name, NAME_WIDTH))
            .collect();
        let versions: Vec<String> = report
            .plugins
            .iter()
            .map(|r| cut(&r.version, VERSION_WIDTH))
            .collect();
        let width = |items: &[String], title: &str| {
            items
                .iter()
                .map(|s| s.chars().count())
                .chain([title.len()])
                .max()
                .unwrap_or(0)
        };
        let name_width = width(&names, "Plugin");
        let version_width = width(&versions, "Version");
        let result_width = Verdict::NotWorking.label().len();
        let header = format!(
            "{:name_width$}  {:version_width$}  {:result_width$}  Reason",
            "Plugin", "Version", "Result"
        );
        let _ = writeln!(out, "{}", paint(&header, "1", color));
        for ((row, name), version) in report.plugins.iter().zip(&names).zip(&versions) {
            let label = format!("{:result_width$}", row.verdict.label());
            let _ = writeln!(
                out,
                "{name:name_width$}  {version:version_width$}  {}  {}",
                paint(&label, verdict_color(row.verdict), color),
                row.reason
            );
        }
        out.push('\n');
    }
    let _ = writeln!(out, "{}", paint(&summary(report), "1", color));
    for (file, why) in &report.skipped {
        let _ = writeln!(out, "Skipped {file}: {why}");
    }
    let _ = writeln!(
        out,
        "Expected from the Bukkit layer's plugin tests and from reading the jars, not a \
         guarantee: try the server on a copy of this folder before you switch."
    );
    if !report.migration.is_empty() {
        let _ = writeln!(
            out,
            "\n{}",
            paint(
                "What the first start would take over (nothing is changed now):",
                "1",
                color
            )
        );
        for line in &report.migration {
            let _ = writeln!(out, "  - {}", cut(line, MIGRATION_WIDTH));
        }
    }
    out
}

/// The result as JSON.
pub fn json(report: &Report) -> String {
    let [works, limits, not, unknown] = counts(report);
    let plugins: Vec<serde_json::Value> = report
        .plugins
        .iter()
        .map(|r| {
            serde_json::json!({
                "file": r.file,
                "name": r.name,
                "version": r.version,
                "result": r.verdict.key(),
                "reason": r.reason,
                "depends": r.depend,
                "api_gaps": r.gaps,
                "internals": r.internals,
                "reflection": r.reflection,
            })
        })
        .collect();
    let skipped: Vec<serde_json::Value> = report
        .skipped
        .iter()
        .map(|(file, why)| serde_json::json!({ "file": file, "reason": why }))
        .collect();
    let value = serde_json::json!({
        "folder": report.dir.display().to_string(),
        "soulshale": env!("CARGO_PKG_VERSION"),
        "minecraft": soulshale_data::version::VERSION_ID,
        "summary": {
            "plugins": report.plugins.len(),
            "expected_to_work": works + limits,
            "works": works,
            "limits": limits,
            "not_working": not,
            "unknown": unknown,
            "text": summary(report),
        },
        "plugins": plugins,
        "skipped": skipped,
        "migration": report.migration,
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}
