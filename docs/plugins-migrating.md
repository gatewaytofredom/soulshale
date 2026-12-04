# Migrating from 1.x

[Plugin development](plugins.md) › Migrating from 1.x

Plugins built for the 1.x API keep running unchanged: the server still loads them. New plugins
and new functions use 2.0; the 1.x API gets no new functions.

| 1.x | 2.0 |
|---|---|
| One table of functions with one version | Interfaces per area (`soulshale.players`, `soulshale.entities`, ...), each with its own version |
| `Registrar` with `on_join`, `on_block_break`, ... | `Load::on::<event::PlayerJoin>()`, `on::<event::BlockBreak>()`, ... with builders for priority and flags |
| One generic record for most events (`GameEvent` with `key`, `value`, `text`) | One typed record per event with named fields and setters for what may change |
| Items as SNBT strings | `ItemStack` handles with components and persistent data; SNBT for import and export |
| Worlds as a bare index | `World` handles that refuse an unloaded world |
| Block and entity types as text | `Key`s resolved once from names |
| `Ctx` methods with a world parameter (`ctx.set_velocity(world, entity, ..)`) | Views on the subject (`ctx.entity(uuid).set_velocity(..)`) checked against the owner |
| `Server` for thread-safe calls | `Player`, `World` and free functions (`server::broadcast`, `scheduler::run_on`) |
| `Result<(), Status>`; errors without a message | `Result<_, Error>` with a code and the server's message |
| Handlers return nothing | Handlers return `Result`; errors are logged |
| `enable` owns every world | `enable` runs on the global owner without worlds; `EXCLUSIVE_LIFECYCLE` asks for all worlds |
| `threading = "concurrent"` still serialised Rust handlers | `ConcurrentPlugin` handlers get `&Self` and run at once |

Steps:

1. Set `api = "2.0"` in `plugin.toml` and depend on the 2.0 SDK.
2. Replace `Registrar` by `Load`: `load.on::<..>().handle(..)?`, `load.command(..)?`,
   `load.config(..)?`.
3. Replace world parameters by views: `ctx.entity(uuid)`, `ctx.player(uuid)`,
   `ctx.world(world)`; thread-safe calls by `Player::new(uuid)` and the free functions.
4. Replace item SNBT by `ItemStack`; resolve type names to `Key`s in `load`.
5. Return `Result` from handlers and use `?`.
