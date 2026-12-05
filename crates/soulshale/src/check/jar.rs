//! Reading a plugin jar without running it: its `plugin.yml` or `paper-plugin.yml` and what its
//! classes refer to (a scan of each class file's constant pool).

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use soulshale_config::migrate::Yaml;

/// The largest entry read from a jar; larger entries are skipped.
const MAX_ENTRY: u64 = 32 * 1024 * 1024;

/// Packages of the Paper API whose calls are looked up in the layer's gaps.
const API_PACKAGES: [&str; 3] = [
    "org/bukkit/",
    "io/papermc/paper/",
    "com/destroystokyo/paper/",
];

/// Server internals a plugin can refer to: class name prefix, the same in a string (a lookup by
/// reflection), and what they are called.
const INTERNALS: [(&str, &str, &str); 6] = [
    (
        "net/minecraft/",
        "net.minecraft.",
        "Minecraft (net.minecraft)",
    ),
    (
        "org/bukkit/craftbukkit/",
        "org.bukkit.craftbukkit",
        "CraftBukkit",
    ),
    ("ca/spottedleaf/", "ca.spottedleaf.", "Paper's chunk system"),
    (
        "io/papermc/paper/adventure/PaperAdventure",
        "io.papermc.paper.adventure.PaperAdventure",
        "Paper internals",
    ),
    (
        "io/papermc/paper/configuration/",
        "io.papermc.paper.configuration.",
        "Paper internals",
    ),
    (
        "org/spigotmc/SpigotConfig",
        "org.spigotmc.SpigotConfig",
        "Spigot internals",
    ),
];

/// What a jar tells about itself.
#[derive(Debug, Default)]
pub struct Jar {
    /// Its plugin descriptor; `None` for a jar that is no Bukkit or Paper plugin.
    pub descriptor: Option<Descriptor>,
    /// The newest class file version among its classes (the base ones of a multi-release jar).
    pub class_version: u16,
    /// Server internals its classes refer to directly.
    pub internals: BTreeSet<&'static str>,
    /// Server internals named in its strings (looked up by reflection).
    pub reflection: BTreeSet<&'static str>,
    /// The Paper API methods it calls: the class named in the call and name plus descriptor.
    pub calls: BTreeSet<(String, String)>,
}

/// A `plugin.yml` or `paper-plugin.yml`.
#[derive(Debug, Default)]
pub struct Descriptor {
    /// `name`.
    pub name: String,
    /// `version`.
    pub version: String,
    /// `api-version`.
    pub api_version: Option<String>,
    /// The plugins it cannot load without.
    pub depend: Vec<String>,
    /// The names it also answers to (`provides`).
    pub provides: Vec<String>,
}

/// Reads the jar at `path`.
pub fn read(path: &Path) -> Result<Jar, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("not a readable jar ({e})"))?;
    let mut jar = Jar::default();
    let mut paper = None;
    let mut bukkit = None;
    let mut bytes = Vec::new();
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index(i) else {
            continue;
        };
        let Ok(name) = entry.name().map(std::borrow::Cow::into_owned) else {
            continue;
        };
        if !entry.is_file() || entry.size() > MAX_ENTRY {
            continue;
        }
        let class = Path::new(&name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("class"))
            && !name.ends_with("module-info.class");
        let wanted = class || name == "plugin.yml" || name == "paper-plugin.yml";
        // A multi-release jar's classes for newer Java versions are only loaded on those.
        if !wanted || name.starts_with("META-INF/") {
            continue;
        }
        bytes.clear();
        if entry.take(MAX_ENTRY).read_to_end(&mut bytes).is_err() {
            continue;
        }
        if class {
            scan_class(&bytes, versioned(&name), &mut jar);
        } else {
            let text = String::from_utf8_lossy(&bytes);
            let yaml = Yaml::parse(text.trim_start_matches('\u{feff}'));
            if name == "plugin.yml" {
                bukkit = Some(yaml);
            } else {
                paper = Some(yaml);
            }
        }
    }
    // Paper loads a jar with both descriptors as a Paper plugin.
    jar.descriptor = match (paper, bukkit) {
        (Some(yaml), _) => descriptor(&yaml, true),
        (None, Some(yaml)) => descriptor(&yaml, false),
        (None, None) => None,
    };
    Ok(jar)
}

/// The descriptor of a plugin; `None` without a name.
fn descriptor(yaml: &Yaml, paper: bool) -> Option<Descriptor> {
    let text = |key: &str| yaml.at(&[key]).and_then(Yaml::text).map(str::to_owned);
    let list = |key: &str| match yaml.at(&[key]) {
        Some(Yaml::List(items)) => items.clone(),
        Some(Yaml::Scalar(item)) if !item.is_empty() => vec![item.clone()],
        _ => Vec::new(),
    };
    let name = text("name").filter(|n| !n.is_empty())?;
    let depend = if paper {
        // `dependencies.server.<name>`, required unless `required: false`.
        match yaml.at(&["dependencies", "server"]) {
            Some(Yaml::Map(entries)) => entries
                .iter()
                .filter(|(_, d)| d.at(&["required"]).and_then(Yaml::bool) != Some(false))
                .map(|(n, _)| n.clone())
                .collect(),
            _ => Vec::new(),
        }
    } else {
        list("depend")
    };
    Some(Descriptor {
        name,
        version: text("version").unwrap_or_default(),
        api_version: text("api-version").filter(|v| !v.is_empty()),
        depend,
        provides: list("provides"),
    })
}

/// A constant pool entry, as far as the scan needs it.
#[derive(Clone, Copy)]
enum Constant<'a> {
    Utf8(&'a [u8]),
    Class(u16),
    NameAndType(u16, u16),
    MethodRef(u16, u16),
    Other,
}

/// Reads `n` bytes at `*at` and moves past them.
fn take<'a>(bytes: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let slice = bytes.get(*at..at.checked_add(n)?)?;
    *at += n;
    Some(slice)
}

fn u16_at(bytes: &[u8], at: &mut usize) -> Option<u16> {
    take(bytes, at, 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}

/// The constant pool of a class file and its version; `None` for a broken class file.
fn constant_pool(bytes: &[u8]) -> Option<(u16, Vec<Constant<'_>>)> {
    let mut at = 0;
    if take(bytes, &mut at, 4)? != [0xCA, 0xFE, 0xBA, 0xBE] {
        return None;
    }
    let _minor = u16_at(bytes, &mut at)?;
    let major = u16_at(bytes, &mut at)?;
    let count = usize::from(u16_at(bytes, &mut at)?);
    let mut pool = vec![Constant::Other; count.max(1)];
    let mut i = 1;
    while i < count {
        let tag = take(bytes, &mut at, 1)?[0];
        let mut wide = false;
        pool[i] = match tag {
            1 => {
                let len = usize::from(u16_at(bytes, &mut at)?);
                Constant::Utf8(take(bytes, &mut at, len)?)
            }
            7 => Constant::Class(u16_at(bytes, &mut at)?),
            10 | 11 => Constant::MethodRef(u16_at(bytes, &mut at)?, u16_at(bytes, &mut at)?),
            12 => Constant::NameAndType(u16_at(bytes, &mut at)?, u16_at(bytes, &mut at)?),
            3 | 4 | 9 | 17 | 18 => {
                take(bytes, &mut at, 4)?;
                Constant::Other
            }
            5 | 6 => {
                take(bytes, &mut at, 8)?;
                wide = true;
                Constant::Other
            }
            8 | 16 | 19 | 20 => {
                take(bytes, &mut at, 2)?;
                Constant::Other
            }
            15 => {
                take(bytes, &mut at, 3)?;
                Constant::Other
            }
            _ => return None,
        };
        // Long and double take two entries.
        i += if wide { 2 } else { 1 };
    }
    Some((major, pool))
}

/// Whether `name` names a Minecraft version the way version adapters do (`v1_20_R3`, `V1_16`):
/// such a class or reference is for an older version and never loaded on this one.
fn versioned(name: &str) -> bool {
    let bytes = name.as_bytes();
    let digits = |from: usize| {
        bytes[from.min(bytes.len())..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    bytes.iter().enumerate().any(|(i, b)| {
        let major = digits(i + 1);
        (*b == b'v' || *b == b'V')
            && major > 0
            && bytes.get(i + 1 + major) == Some(&b'_')
            && digits(i + 2 + major) > 0
    })
}

/// Adds what the class file `bytes` refers to to `jar`; the server internals only for a class
/// that is no version adapter (`adapter`).
fn scan_class(bytes: &[u8], adapter: bool, jar: &mut Jar) {
    let Some((major, pool)) = constant_pool(bytes) else {
        return;
    };
    jar.class_version = jar.class_version.max(major);
    let utf8 = |index: u16| match pool.get(usize::from(index)) {
        Some(Constant::Utf8(b)) => std::str::from_utf8(b).ok(),
        _ => None,
    };
    for constant in &pool {
        match *constant {
            Constant::Utf8(raw) => {
                let Ok(text) = std::str::from_utf8(raw) else {
                    continue;
                };
                if adapter || versioned(text) {
                    continue;
                }
                for (prefix, dotted, what) in INTERNALS {
                    if text.contains(prefix) {
                        jar.internals.insert(what);
                    } else if text.contains(dotted) {
                        jar.reflection.insert(what);
                    }
                }
            }
            Constant::MethodRef(class, name_and_type) => {
                let owner = match pool.get(usize::from(class)) {
                    Some(Constant::Class(name)) => utf8(*name),
                    _ => None,
                };
                let Some(owner) = owner.filter(|o| API_PACKAGES.iter().any(|p| o.starts_with(p)))
                else {
                    continue;
                };
                if let Some(Constant::NameAndType(name, descriptor)) =
                    pool.get(usize::from(name_and_type))
                    && let (Some(name), Some(descriptor)) = (utf8(*name), utf8(*descriptor))
                {
                    jar.calls
                        .insert((owner.to_owned(), format!("{name}{descriptor}")));
                }
            }
            _ => {}
        }
    }
}
