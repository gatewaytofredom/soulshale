//! Custom suggestion providers the game answers in `Source::suggest_custom` (Vanilla's
//! `.suggests(...)` lambdas; the client asks the server for them).

/// Online players that are not operators (`/op`).
pub const OP_CANDIDATES: &str = "op.candidates";
/// Names of operators (`/deop`).
pub const OPS: &str = "ops";
/// Online players that are not whitelisted (`/whitelist add`).
pub const WHITELIST_CANDIDATES: &str = "whitelist.candidates";
/// Whitelisted names (`/whitelist remove`).
pub const WHITELISTED: &str = "whitelist.names";
/// Time markers of the clock (`/time set <timemarker>`).
pub const TIME_MARKERS: &str = "time.markers";
/// Timelines of the clock (`/time query <timeline>`).
pub const TIMELINES: &str = "time.timelines";
/// Score holders: online players and tracked holders (`SUGGEST_SCORE_HOLDERS`).
pub const SCORE_HOLDERS: &str = "score.holders";
/// Objectives with the `trigger` criteria (`scoreboard players enable`).
pub const TRIGGER_OBJECTIVES: &str = "score.triggers";
/// Functions and function tags (`SUGGEST_FUNCTION`).
pub const FUNCTIONS: &str = "functions";
/// Command storage ids (`DataCommands.SUGGEST_STORAGE`).
pub const STORAGE: &str = "storage";
/// Boss bar ids.
pub const BOSSBARS: &str = "bossbars";
/// Stopwatch ids.
pub const STOPWATCHES: &str = "stopwatches";
/// Tags of the `targets` entities (`tag <targets> remove`).
pub const ENTITY_TAGS: &str = "entity.tags";
/// Modifier ids of an attribute of the `target` entity (`attribute ... modifier`).
pub const ATTRIBUTE_MODIFIERS: &str = "attribute.modifiers";
/// Trigger objectives the source has an unlocked score in (`TriggerCommand`).
pub const TRIGGERS: &str = "trigger.objectives";
/// Random sequences (`RandomCommand.suggestRandomSequence`).
pub const RANDOM_SEQUENCES: &str = "random.sequences";
/// Ids of scheduled functions (`ScheduleCommand.SUGGEST_SCHEDULE`).
pub const SCHEDULED: &str = "schedule.ids";
/// Names of banned players (`/pardon`).
pub const BANNED_PLAYERS: &str = "bans.players";
/// Banned IP addresses (`/pardon-ip`).
pub const BANNED_IPS: &str = "bans.ips";
/// Test instances (`TestCommand.suggestTestInstanceIds`).
pub const TEST_INSTANCES: &str = "test.instances";
/// The default tick rate (`/tick rate`).
pub const TICK_RATE: &str = "tick.rate";
/// Step times (`/tick step`).
pub const TICK_STEP: &str = "tick.step";
/// Sprint times (`/tick sprint`).
pub const TICK_SPRINT: &str = "tick.sprint";
/// Structure templates (`/place template`).
pub const TEMPLATES: &str = "templates";
/// Selected data packs (`DataPackCommand.SELECTED_PACKS`).
pub const SELECTED_PACKS: &str = "datapack.selected";
/// Available data packs that are not selected (`DataPackCommand.UNSELECTED_PACKS`).
pub const UNSELECTED_PACKS: &str = "datapack.unselected";
/// Entity types `summon` may create; the client answers it itself.
pub const SUMMONABLE_ENTITIES: &str = "minecraft:summonable_entities";
/// Sound event ids; the client answers it itself.
pub const AVAILABLE_SOUNDS: &str = "minecraft:available_sounds";
/// Post effect ids; the client answers it itself.
pub const POST_EFFECTS: &str = "minecraft:post_effects";
/// The criteria of the `advancement` argument (`/advancement ... only <advancement>`).
pub const ADVANCEMENT_CRITERIA: &str = "advancement.criteria";
/// Names of the server's plugins (`/version <plugin>`).
pub const PLUGINS: &str = "plugins";
/// Plugin files in the plugins folder that are not loaded (`/soulshale plugins load`).
pub const PLUGIN_FILES: &str = "plugin.files";
/// Common durations in seconds (`/soulshale profile`, `/soulshale lag`, `/soulshale restart`).
pub const SOULSHALE_SECONDS: &str = "soulshale.seconds";
/// Common radii in blocks (`/soulshale pregen <world> <radius>`).
pub const SOULSHALE_RADIUS: &str = "soulshale.radius";
/// The backups of the server (`/soulshale backup restore|export`).
pub const SOULSHALE_BACKUPS: &str = "soulshale.backups";
/// The forks of worlds (`/soulshale fork tp|reset|delete`).
pub const SOULSHALE_FORKS: &str = "soulshale.forks";
/// The scheduled tasks (`/soulshale schedule run|skip|pause|resume|remove`).
pub const SOULSHALE_SCHEDULE_TASKS: &str = "soulshale.schedule.tasks";
/// Examples of `<when>` (`/soulshale schedule add`).
pub const SOULSHALE_SCHEDULE_WHEN: &str = "soulshale.schedule.when";
/// The same quoted, for a `<when>` followed by a text.
pub const SOULSHALE_SCHEDULE_WHEN_QUOTED: &str = "soulshale.schedule.when.quoted";
/// The actions of `/soulshale replay`.
pub const SOULSHALE_REPLAY: &str = "soulshale.replay";
/// The filters of the block log (`/soulshale blocklog lookup`, `rollback`, `restore`).
pub const SOULSHALE_BLOCKLOG_FILTER: &str = "soulshale.blocklog.filter";
/// Keys of `soulshale.toml` (`/soulshale config get|reset`).
pub const SOULSHALE_CONFIG_KEY: &str = "soulshale.config.key";
/// A key of `soulshale.toml` and its value (`/soulshale config set`).
pub const SOULSHALE_CONFIG_SET: &str = "soulshale.config.set";
/// Sections of `soulshale.toml` (`/soulshale config list`).
pub const SOULSHALE_CONFIG_SECTION: &str = "soulshale.config.section";
