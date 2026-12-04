//! Installing a scenario's world folder: its data pack and the saved data of a recorded level.

use std::path::Path;

/// Copies the scenario data pack `name` into the world's `datapacks/` folder; returns the flat
/// layers of its dimensions.
pub(super) fn install_datapack(
    world_dir: &Path,
    name: &str,
) -> Result<super::PackDimensions, String> {
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy(&entry.path(), &target)?;
            } else {
                std::fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }
    let source = crate::golden::crate_dir().join("datapacks").join(name);
    copy(&source, &world_dir.join("datapacks").join(name))
        .map_err(|e| format!("data pack {}: {e}", source.display()))?;
    let mut dimensions = Vec::new();
    let data = source.join("data");
    for namespace in std::fs::read_dir(&data).map_err(|e| e.to_string())? {
        let namespace = namespace.map_err(|e| e.to_string())?;
        let Ok(files) = std::fs::read_dir(namespace.path().join("dimension")) else {
            continue;
        };
        for file in files {
            let path = file.map_err(|e| e.to_string())?.path();
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let layers = json
                .pointer("/generator/settings/layers")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("{}: only flat dimensions are supported", path.display()))?
                .iter()
                .map(|l| {
                    let block = l.get("block").and_then(serde_json::Value::as_str);
                    let height = l.get("height").and_then(serde_json::Value::as_u64);
                    match (block, height.and_then(|h| u32::try_from(h).ok())) {
                        (Some(b), Some(h)) => Ok((b.to_owned(), h)),
                        _ => Err(format!("{}: invalid layer {l}", path.display())),
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or("invalid dimension file name")?;
            dimensions.push((
                format!("{}:{stem}", namespace.file_name().to_string_lossy()),
                layers,
            ));
        }
    }
    Ok(dimensions)
}

/// The saved data of a world that command logic keeps (`world.level`, #352): the scoreboard,
/// the custom boss bars, the game rules, the scheduled functions and the command storage of
/// every namespace.
const LEVEL_DATA: &[&str] = &[
    "scoreboard.dat",
    "custom_boss_events.dat",
    "game_rules.dat",
    "scheduled_events.dat",
];

/// Copies the data packs and the saved data of command logic of the world folder `level`
/// into the scenario world `world_dir` (`world.level`, `ScenarioRecorder.installLevel`).
pub(super) fn install_level(level: &Path, world_dir: &Path) -> Result<(), String> {
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        if from.is_dir() {
            std::fs::create_dir_all(to)?;
            for entry in std::fs::read_dir(from)? {
                let entry = entry?;
                copy(&entry.path(), &to.join(entry.file_name()))?;
            }
        } else {
            std::fs::copy(from, to)?;
        }
        Ok(())
    }
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let packs = level.join("datapacks");
    if packs.is_dir() {
        copy(&packs, &world_dir.join("datapacks")).map_err(|e| io(&packs, e))?;
    }
    let Ok(namespaces) = std::fs::read_dir(level.join("data")) else {
        return Ok(());
    };
    for namespace in namespaces.flatten() {
        let name = namespace.file_name();
        let target = world_dir.join("data").join(&name);
        let files: Vec<&str> = if name == "minecraft" {
            LEVEL_DATA
                .iter()
                .copied()
                .chain(["command_storage.dat"])
                .collect()
        } else {
            vec!["command_storage.dat"]
        };
        for file in files {
            let from = namespace.path().join(file);
            if from.is_file() {
                std::fs::create_dir_all(&target).map_err(|e| io(&target, e))?;
                std::fs::copy(&from, target.join(file)).map_err(|e| io(&from, e))?;
            }
        }
    }
    Ok(())
}
