use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::{API_GAPS, Verdict, check, output};

fn utf8(pool: &mut Vec<Vec<u8>>, text: &str) -> u16 {
    let len = u16::try_from(text.len()).unwrap().to_be_bytes();
    pool.push([&[1], &len[..], text.as_bytes()].concat());
    u16::try_from(pool.len()).unwrap()
}

fn class_ref(pool: &mut Vec<Vec<u8>>, name: &str) -> u16 {
    let index = utf8(pool, name).to_be_bytes();
    pool.push([&[7], &index[..]].concat());
    u16::try_from(pool.len()).unwrap()
}

/// A class file with the constant pool entries of the given class references, method calls
/// (owner, name, descriptor) and strings; nothing after the pool.
fn class(major: u16, classes: &[&str], calls: &[(&str, &str, &str)], strings: &[&str]) -> Vec<u8> {
    let mut pool = Vec::new();
    for name in classes {
        class_ref(&mut pool, name);
    }
    for (owner, name, descriptor) in calls {
        let owner = class_ref(&mut pool, owner).to_be_bytes();
        let name = utf8(&mut pool, name).to_be_bytes();
        let descriptor = utf8(&mut pool, descriptor).to_be_bytes();
        pool.push([&[12], &name[..], &descriptor[..]].concat());
        let nat = u16::try_from(pool.len()).unwrap().to_be_bytes();
        pool.push([&[11], &owner[..], &nat[..]].concat());
    }
    for text in strings {
        utf8(&mut pool, text);
    }
    let count = u16::try_from(pool.len() + 1).unwrap().to_be_bytes();
    [
        &[0xCA, 0xFE, 0xBA, 0xBE, 0, 0],
        &major.to_be_bytes()[..],
        &count[..],
        &pool.concat(),
    ]
    .concat()
}

/// Writes a jar with the entries into `plugins/`.
fn jar(dir: &Path, file: &str, entries: &[(&str, Vec<u8>)]) {
    let mut zip =
        zip::ZipWriter::new(std::fs::File::create(dir.join("plugins").join(file)).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

fn yml(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// A method the layer does not implement, inherited: (subtype, declaring type, method).
fn inherited_gap() -> (&'static str, &'static str, &'static str) {
    let methods: Vec<(&str, &str)> = API_GAPS
        .lines()
        .filter_map(|l| l.strip_prefix("M\t")?.split_once('\t'))
        .collect();
    API_GAPS
        .lines()
        .filter_map(|l| l.strip_prefix("S\t")?.split_once('\t'))
        .find_map(|(sub, supers)| {
            let declaring = supers.split(',').next()?;
            let method = methods.iter().find(|(t, _)| *t == declaring)?.1;
            Some((sub, declaring, method))
        })
        .unwrap()
}

fn listing(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        out.push(entry.path());
        if entry.path().is_dir() {
            out.extend(listing(&entry.path()));
        }
    }
    out.sort();
    out
}

/// Writes the sample server folder; returns the expected gap of `Gap.jar` (`Type.method`).
fn sample_folder(dir: &Path) -> String {
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    std::fs::write(dir.join("bukkit.yml"), "spawn-limits:\n  monsters: 20\n").unwrap();
    std::fs::write(dir.join("server.properties"), "level-name=world\n").unwrap();
    let get_name = (
        "org/bukkit/entity/Player",
        "getName",
        "()Ljava/lang/String;",
    );
    let (sub, declaring, method) = inherited_gap();
    let (name, descriptor) = method.split_at(method.find('(').unwrap());
    let api = class(65, &["org/bukkit/plugin/java/JavaPlugin"], &[get_name], &[]);
    jar(
        dir,
        "Clean.jar",
        &[
            (
                "plugin.yml",
                yml("name: Clean\nversion: 1.0\nmain: a.Clean\napi-version: '1.21'\n"),
            ),
            ("a/Clean.class", api.clone()),
            // Version adapters for older versions are never loaded on this one.
            (
                "a/nms/v1_20_R3/Adapter.class",
                class(65, &["net/minecraft/server/level/ServerPlayer"], &[], &[]),
            ),
            (
                "a/Other.class",
                class(
                    65,
                    &["org/bukkit/craftbukkit/v1_16_R3/CraftServer"],
                    &[],
                    &[],
                ),
            ),
        ],
    );
    jar(
        dir,
        "Gap.jar",
        &[
            ("plugin.yml", yml("name: Gap\nversion: 2\nmain: a.Gap\n")),
            (
                "a/Gap.class",
                class(65, &[], &[get_name, (sub, name, descriptor)], &[]),
            ),
        ],
    );
    jar(
        dir,
        "Nms.jar",
        &[
            ("plugin.yml", yml("name: Nms\nversion: 3\nmain: a.Nms\n")),
            (
                "a/Nms.class",
                class(65, &["net/minecraft/server/MinecraftServer"], &[], &[]),
            ),
        ],
    );
    jar(
        dir,
        "Reflect.jar",
        &[
            ("plugin.yml", yml("name: Reflect\nversion: 3\nmain: a.R\n")),
            (
                "a/R.class",
                class(65, &[], &[], &["org.bukkit.craftbukkit.CraftServer"]),
            ),
        ],
    );
    jar(
        dir,
        "NeedsVault.jar",
        &[
            (
                "plugin.yml",
                yml("name: NeedsVault\nversion: 1\nmain: a.N\ndepend: [Vault]\n"),
            ),
            ("a/N.class", api.clone()),
        ],
    );
    jar(
        dir,
        "PaperDep.jar",
        &[
            (
                "paper-plugin.yml",
                yml(
                    "name: PaperDep\nversion: 1\nmain: a.P\ndependencies:\n  server:\n    Clean:\n      load: BEFORE\n    Optional:\n      required: false\n",
                ),
            ),
            ("a/P.class", api.clone()),
        ],
    );
    jar(
        dir,
        "Java26.jar",
        &[
            ("plugin.yml", yml("name: Java26\nversion: 1\nmain: a.J\n")),
            ("a/J.class", class(70, &[], &[], &[])),
            ("META-INF/versions/27/a/J.class", class(71, &[], &[], &[])),
        ],
    );
    jar(
        dir,
        "fvd.jar",
        &[
            (
                "plugin.yml",
                yml("name: FartherViewDistance\nversion: 10.6.0\nmain: a.F\n"),
            ),
            ("a/F.class", api.clone()),
        ],
    );
    jar(
        dir,
        "NeedsFvd.jar",
        &[
            (
                "plugin.yml",
                yml("name: NeedsFvd\nversion: 1\nmain: a.X\ndepend:\n  - FartherViewDistance\n"),
            ),
            ("a/X.class", api.clone()),
        ],
    );
    jar(
        dir,
        "we.jar",
        &[
            (
                "plugin.yml",
                yml("name: WorldEdit\nversion: 7.4.6\nmain: a.W\n"),
            ),
            (
                "a/W.class",
                class(65, &["net/minecraft/world/level/Level"], &[], &[]),
            ),
        ],
    );
    jar(dir, "library.jar", &[("a/Lib.class", api.clone())]);
    std::fs::write(dir.join("plugins/broken.jar"), b"not a zip").unwrap();
    let simple = declaring.rsplit('/').next().unwrap().replace('$', ".");
    format!("{simple}.{name}")
}

#[test]
fn checks_sample_plugins() {
    let dir = std::env::temp_dir().join(format!("soulshale-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let gap = sample_folder(&dir);
    let before = listing(&dir);

    let report = check(&dir);
    let row = |name: &str| report.plugins.iter().find(|r| r.name == name).unwrap();
    assert_eq!(row("Clean").verdict, Verdict::Works, "{:?}", row("Clean"));
    assert_eq!(row("Gap").verdict, Verdict::Limits, "{:?}", row("Gap"));
    assert_eq!(row("Gap").gaps, vec![gap]);
    assert_eq!(row("Nms").verdict, Verdict::Unknown);
    assert!(
        row("Nms").reason.contains("net.minecraft"),
        "{}",
        row("Nms").reason
    );
    assert_eq!(row("Reflect").verdict, Verdict::Works);
    assert!(row("Reflect").reason.contains("CraftBukkit"));
    assert_eq!(row("NeedsVault").verdict, Verdict::NotWorking);
    assert!(row("NeedsVault").reason.contains("Vault"));
    assert_eq!(
        row("PaperDep").verdict,
        Verdict::Works,
        "{:?}",
        row("PaperDep")
    );
    assert_eq!(row("PaperDep").depend, vec!["Clean".to_owned()]);
    assert_eq!(row("Java26").verdict, Verdict::NotWorking);
    assert!(row("Java26").reason.contains("Java 26"));
    assert_eq!(row("FartherViewDistance").verdict, Verdict::NotWorking);
    assert_eq!(row("NeedsFvd").verdict, Verdict::NotWorking);
    assert!(row("NeedsFvd").reason.contains("FartherViewDistance"));
    // A tested plugin: its result wins over the scan.
    assert_eq!(row("WorldEdit").verdict, Verdict::Works);
    let skipped: Vec<&str> = report.skipped.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(skipped, ["broken.jar", "library.jar"]);
    assert!(
        report.migration.iter().any(|l| l.contains("bukkit.yml")),
        "{:?}",
        report.migration
    );

    let table = output::table(&report, false);
    assert!(table.contains("5 of 10 plugins are expected to work (1 of them with limits), 4 known not to work, 1 unknown."), "{table}");
    assert!(!table.contains('\x1b'));
    let json: serde_json::Value = serde_json::from_str(&output::json(&report)).unwrap();
    assert_eq!(json["summary"]["plugins"], 10);
    assert_eq!(json["plugins"].as_array().unwrap().len(), 10);
    // Read-only: the folder is as it was.
    assert_eq!(listing(&dir), before);
    let _ = std::fs::remove_dir_all(&dir);
}
