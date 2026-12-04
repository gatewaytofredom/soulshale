# Soulshale commands

Besides Vanilla's commands (and Paper's `/plugins`, `/version` with `commands.bukkit-commands`),
Soulshale has its own admin commands under `/soulshale <subcommand>`, alias `/soul`, also with
the namespace: `/soulshale:soulshale`, `/soulshale:soul`. They cost nothing while nobody uses
them: the figures are read when a command asks, and the profiler measures only while a profile
runs. `/soulshale` alone lists the subcommands the sender may use.

Each subcommand has its own permission node `soulshale.command.<subcommand>`. A permission
plugin (LuckPerms through the Paper layer, or a native plugin's permission provider) can grant
or deny it; without its answer the default operator level below applies. The command tree a
client gets shows only what the player may use. Texts are translatable
(`soulshale.command.*`) with English as the fallback.

| Command | Default | What |
|---|---|---|
| `/soulshale version` | everyone | Version, Minecraft version and commit, author, website and licence. Works in every profile; plain `/version` stays Vanilla's (or Bukkit's with `commands.bukkit-commands`). |
| `/soulshale tps` | level 2 | Ticks per second over the last 5 s, 1 min and 5 min, like Paper's `/tps`. Also `/soulshale:tps`, and `/tps` when `commands.bukkit-commands` is on (`paper` and `spigot` profiles). |
| `/soulshale mspt` | level 2 | Tick times (average, minimum, maximum in ms) over the last 5 s, 1 min and 5 min, like Paper's `/mspt`. Also `/soulshale:mspt`, and `/mspt` with `commands.bukkit-commands`. |
| `/soulshale status` | level 3 | TPS and tick times (average, p50, p95, max per window), resident memory of the process with its peak and limit, CPU use since the last `status`, players, per world the loaded chunks, entities and block entities, uptime and version. |
| `/soulshale memory` | level 3 | Resident memory of the process and what the worlds' chunks (blocks, light, heightmaps), entities and block entities take (per world on hover); the rest is code, caches, network buffers, the allocator and plugins. |
| `/soulshale chunks [<world>]` | level 3 | The chunks with the most entities and block entities, in one world or all; hover shows the entity types, a click teleports there. |
| `/soulshale entities [<world> [<type>]]` | level 3 | Entities by type; with a type the chunks with the most of it (click to teleport). |
| `/soulshale profile [<seconds>]` | level 4 | Profiles the server for 1 to 600 seconds (default 10): time per tick phase and world (network, plugins including the Paper layer, block ticks and redstone, chunk system, spawning, random ticks, entities, block entities, tracking, chunk sending, saving), entities by type, the chunks whose entities take the most time, and synchronous chunk loads. The summary goes to the sender (with hover and teleport clicks), the full report to `profiles/profile-<date>.txt` in the server folder. One profile at a time. |
| `/soulshale reload config` | level 4 | Reloads `soulshale.toml` and names the changed keys that apply now and those that need a restart. Also from the console. |
| `/soulshale debug <player>` | level 4 | Client edition and version (Java, Java through the multi-version layer, Bedrock), brand, language, ping, address, world, view distance (effective, client, server) and the packet rates over the next second. |
| `/soulshale session` | level 2 | Whether session recording (`debug.session-recording`) is on, and the running session: its start (UTC, the name of its folder), ticks and marks. Also from the console. |
| `/soulshale session mark [<note>]` | level 2 | Marks the running session for checking at the current tick: `meta.json` of the recording gets `"marked": true` and the mark with its tick and note (the note is not recorded as a command). The nightly replay replays marked sessions first, at least up to the last mark, names the marks in its report, and the test servers keep them. Also from the console. |
| `/soulshale plugins [list]` | level 4 | Every plugin, native ones and the Paper/Spigot plugins of the Bukkit layer, with version and state (enabled in green, disabled in red). Also from the console. |
| `/soulshale plugins reload` | level 4 | Loads all Paper/Spigot plugins anew while the server runs and players stay online: the plugins are disabled in reverse order (they save as on a shutdown), the Bukkit layer drops their classes and loads itself and every plugin jar in `plugins/` from disk (new and changed jars and their configs), then enables them. Players see no join or quit; plugins find them online as after a reload on Paper. The plugins load in the background, only disabling and enabling run in the tick. One line tells how many plugins run and how long it took; a plugin that fails to load or enable is named and stays off, the others run. Unlike Paper's `/reload`, no class of the old plugins stays in memory. Also from the console. |
| `/soulshale plugins reload <plugin>` | level 4 | Loads one plugin, and the plugins that need it (`depend`), anew from its jar. Plugins that keep state in static fields or in other plugins can break this way; `/soulshale plugins reload` is the safe way. |
| `/soulshale plugins disable <plugin>` | level 4 | Disables a plugin and the plugins that need it. They stay disabled after a restart (`plugins/bukkit/disabled-plugins.txt`) until `/soulshale plugins enable <plugin>`. |
| `/soulshale plugins enable <plugin>` | level 4 | Enables a disabled plugin (loading it first if it is not loaded); its dependencies must be enabled. |
| `/soulshale plugins load <file>` | level 4 | Loads and enables a jar put into `plugins/` while the server runs. A plugin that listens to events no other plugin needed so far, or that needs Minecraft's internals while they are not loaded, gets them with `/soulshale plugins reload`. |
| `/soulshale tablist <targets> set <header> <footer>` | level 3 | Sets the header and footer of the player list (Tab) for the target players, each a text component like in `/tellraw` (`""` leaves one empty). `/soulshale tablist <targets> clear` empties both. Nothing is stored: players who join later see no header or footer until the command runs again, so a script that keeps them current runs it regularly (for example from the console or RCON with `@a`). Not recorded in session recordings. |

With `plugins.development`, the console also has `soulshale plugin reload <id>` (a new build of a
native plugin).
