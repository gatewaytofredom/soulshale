//! The Soulshale server binary: a thin CLI over `soulshale-server`.

mod cpu;
mod health;
mod license;
mod logfile;
mod logger;
mod runtime;
mod terminal;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use soulshale_server::{ServerBuilder, ServerHandle, StartError};

// musl's allocator is slow with many threads; the static (Docker) build uses mimalloc, and so
// does its glibc build for plugins (soulshale-gnu, feature `mimalloc`).
#[cfg(any(target_env = "musl", feature = "mimalloc"))]
#[global_allocator]
static GLOBAL: Allocator = Allocator;

/// mimalloc, with blocks of 128-512 KiB on pages of their own (#412).
///
/// mimalloc keeps blocks of 84-512 KiB on shared 4 MiB pages and hands a page back only once
/// all its blocks are free: a few long-lived buffers of that size kept whole pages resident
/// with freed buffers around them (about 12 MiB after a player walked). A block of more than
/// 512 KiB gets a page of its own, which goes back as soon as the block is freed, and only its
/// touched part is resident; so blocks from 128 KiB on are asked for at that size (below
/// 128 KiB this saved nothing more). With the purge delay below, a freed page is reused
/// before it goes back while such blocks come often (generating chunks), so they cost no
/// more than on a shared page.
#[cfg(any(target_env = "musl", feature = "mimalloc"))]
struct Allocator;

#[cfg(any(target_env = "musl", feature = "mimalloc"))]
impl Allocator {
    /// The smallest block that gets a page of its own.
    const OWN_PAGE_MIN: usize = 128 * 1024;
    /// The size a block with a page of its own is asked for: just above mimalloc's largest
    /// block on shared pages (`MI_LARGE_MAX_OBJ_SIZE`, 512 KiB on 64-bit).
    const OWN_PAGE: usize = 512 * 1024 + 1;

    #[inline]
    fn size(size: usize) -> usize {
        if (Self::OWN_PAGE_MIN..Self::OWN_PAGE).contains(&size) {
            Self::OWN_PAGE
        } else {
            size
        }
    }
}

#[cfg(any(target_env = "musl", feature = "mimalloc"))]
mod mi {
    use core::ffi::c_void;

    // Part of the mimalloc library the global allocator links.
    unsafe extern "C" {
        pub fn mi_malloc_aligned(size: usize, alignment: usize) -> *mut c_void;
        pub fn mi_realloc_aligned(p: *mut c_void, size: usize, alignment: usize) -> *mut c_void;
    }
}

// SAFETY: mimalloc's functions as `mimalloc::MiMalloc` calls them; a block is only asked for
// larger than the layout, and mimalloc frees and reallocates any of its blocks whatever size it
// was asked for.
#[cfg(any(target_env = "musl", feature = "mimalloc"))]
unsafe impl std::alloc::GlobalAlloc for Allocator {
    #[inline]
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: see the impl.
        unsafe { mi::mi_malloc_aligned(Self::size(layout.size()), layout.align()).cast() }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        // At its own size: zeroing a reused page of its own would touch all of it.
        // SAFETY: see the impl.
        unsafe { std::alloc::GlobalAlloc::alloc_zeroed(&mimalloc::MiMalloc, layout) }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: see the impl.
        unsafe { std::alloc::GlobalAlloc::dealloc(&mimalloc::MiMalloc, ptr, layout) }
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new: usize) -> *mut u8 {
        // SAFETY: see the impl.
        unsafe { mi::mi_realloc_aligned(ptr.cast(), Self::size(new), layout.align()).cast() }
    }
}

/// mimalloc's defaults for this server, set before mimalloc reads its options (the program's
/// first constructors run before mimalloc's own); `MIMALLOC_<OPTION>` variables still win.
/// Committing arena memory only on use keeps transparent huge pages from filling and freed
/// memory from staying resident (#313: 20-60 MiB less RSS at idle and under load, #164).
/// Freed pages go back after 10 ms (mimalloc's default; 100 ms for arena pages) instead of at
/// once: the same RSS after load (the server's memory releases force it), and a page of its
/// own ([`Allocator`]) freed and asked for again soon after is not faulted in anew (#412).
#[cfg(all(target_os = "linux", any(target_env = "musl", feature = "mimalloc")))]
#[used]
#[unsafe(link_section = ".init_array.00100")]
static MIMALLOC_DEFAULTS: extern "C" fn() = {
    extern "C" fn set() {
        unsafe extern "C" {
            fn mi_option_set_default(option: core::ffi::c_int, value: core::ffi::c_long);
        }
        // mimalloc's `mi_option_t`: arena_eager_commit and purge_delay.
        const ARENA_EAGER_COMMIT: core::ffi::c_int = 4;
        const PURGE_DELAY: core::ffi::c_int = 15;
        // SAFETY: only sets the default values of two options; allocates nothing.
        unsafe {
            mi_option_set_default(ARENA_EAGER_COMMIT, 0);
            mi_option_set_default(PURGE_DELAY, 10);
        }
    }
    set
};

/// Returns freed memory of the allocators to the system. glibc's malloc serves the server
/// itself without mimalloc, and C libraries and the Bukkit layer's Java runtime always: its
/// freed memory otherwise stays in the arenas of the threads that used it (#331).
fn release_memory() {
    #[cfg(any(target_env = "musl", feature = "mimalloc"))]
    release_thread_memory();
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `malloc_trim` may be called from any thread at any time.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Returns what the calling thread's mimalloc heap keeps: mimalloc reaches only that heap, so
/// the server runs it on every thread ([`ServerBuilder::thread_memory_release`]).
#[cfg(any(target_env = "musl", feature = "mimalloc"))]
fn release_thread_memory() {
    // Part of the mimalloc library the global allocator links.
    unsafe extern "C" {
        fn mi_collect(force: bool);
    }
    // SAFETY: `mi_collect` may be called from any thread at any time.
    unsafe { mi_collect(true) };
}

const USAGE: &str = "\
Usage: soulshale [command] [options]

Commands:
  run              Start the server (default)
  health           Send a status ping to the local server; exit code 0 if it answers
  convert          Convert the world into another format while the server is stopped
  export <target>  Write a copy of the world in another format into <target>
                   (default: a Vanilla (Anvil) copy of an own-format world)
  backup list      List the backups (backup.directory of soulshale.toml)
  backup restore <backup> [--to <folder>]
                   Restore a backup (latest, its time stamp or its name): into
                   <folder>, or in place of the worlds while the server is stopped
                   (the worlds are kept as the backup before-restore first)
  backup export <backup> [--to <file>]
                   Write an incremental backup as one zip archive (default:
                   <backup folder>/exports/<backup>.zip)
  upgrade-world    Rewrite every chunk of an own-format world written by an older
                   Minecraft version in this version (otherwise chunks are upgraded
                   when they are saved)
  version          Print the version
  license          Print the licence (LICENSE) and notices (NOTICE); with --third-party
                   the licences of the third-party software in the program

Options of run, health, convert, export, backup and upgrade-world:
  --dir <path>   Server folder with config files and worlds (default: current folder)

Options of convert:
  --to <format>  soulshale or anvil (default: storage.world-format of soulshale.toml).
                 The new files are verified before the old ones are moved into
                 world-format-backup/ (storage.keep-converted-files) or deleted.
                 An interrupted conversion is resumed by running it again

Options of export:
  --to <format>  anvil (default) or soulshale

Options of health:
  --port <port>  Port to ping (default: SOULSHALE_SERVER_PORT, else server-port of
                 server.properties, else 25565)

Environment:
  SOULSHALE_LOG=<level>   error, warn, info (default), debug or trace
  SOULSHALE_COLOR=<mode>  auto (default), always or never: console colours
                          (NO_COLOR also turns them off)
  SOULSHALE_<KEY>=<value> Overrides a key of soulshale.toml or server.properties
                          (e.g. SOULSHALE_SERVER_PORT, SOULSHALE_MOTD)";

fn main() -> ExitCode {
    soulshale_config::adopt_legacy_env();
    let mut args = std::env::args().skip(1);
    let command = args.next();
    match command.as_deref() {
        None | Some("run") => run(args),
        Some("health") => health::run(args, USAGE),
        Some("convert") => convert(args),
        Some("export") => export(args),
        Some("upgrade-world") => upgrade_world(args),
        Some("backup") => backup(args),
        Some("version" | "--version" | "-V") => {
            println!("{}\n{}", version(), about());
            ExitCode::SUCCESS
        }
        Some("license" | "--license") => match args.next().as_deref() {
            None => {
                license::print(false);
                ExitCode::SUCCESS
            }
            Some("--third-party") => {
                license::print(true);
                ExitCode::SUCCESS
            }
            Some(other) => {
                eprintln!("Invalid option {other:?}\n\n{USAGE}");
                ExitCode::FAILURE
            }
        },
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("Unknown command {other:?}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--dir", Some(path)) => dir = PathBuf::from(path),
            _ => {
                eprintln!("Invalid option {arg:?}\n\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    // The CPU build first, then the plugin runtime: with plugins, the static build gives way to
    // `soulshale-gnu`. In this order the process that logs is the one that decided.
    let baseline = cpu::dispatch();
    let runtime = runtime::dispatch(&dir, &version());
    logger::init();
    // An invalid configuration is reported by the server start; the file stays on then.
    if soulshale_config::Config::peek(&dir)
        .ok()
        .is_none_or(|config| config.server.logging.file)
    {
        logger::start_file(&dir);
    }
    license::write_missing(&dir);
    runtime.log();
    match baseline {
        Some(why) => log::info!("CPU build: {} ({why})", cpu::level()),
        None => log::info!("CPU build: {}", cpu::level()),
    }
    #[cfg(unix)]
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        log::warn!(
            "Running as root: a flaw in the server or a plugin would get full control of the \
             machine. Start it as an unprivileged user."
        );
    }

    let early_console = terminal::read_early();
    // Ctrl-C and SIGTERM are handled from the start on: during the start they stop the server
    // as soon as it can save, like Vanilla's shutdown hook.
    let signals = Signals::install();
    let server_signals = Arc::clone(&signals);
    // The tick loop runs on a thread named like Vanilla's, so log lines show "Server thread".
    let server_thread = std::thread::Builder::new()
        .name("Server thread".to_owned())
        .stack_size(soulshale_server::compute::TICK_THREAD_STACK)
        .spawn(move || {
            let signals = server_signals;
            let server = loop {
                let mut builder = ServerBuilder::new(dir.clone());
                builder.version(version());
                builder.memory_release(release_memory);
                #[cfg(any(target_env = "musl", feature = "mimalloc"))]
                builder.thread_memory_release(release_thread_memory);
                match builder.start() {
                    Ok(server) => break server,
                    Err(e @ StartError::Eula(_)) => {
                        log::error!("{e}");
                        if signals.stop_requested() || !terminal::accept_eula(&dir) {
                            return None;
                        }
                    }
                    Err(e) => {
                        log::error!("Failed to start the server: {e}");
                        return None;
                    }
                }
            };
            let handle = server.handle();
            signals.running(&handle);
            terminal::spawn_console(handle, early_console);
            Some(server.run())
        });
    let exit_code = match server_thread.map(|thread| thread.join()) {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => {
            log::error!("The server thread crashed");
            None
        }
        Err(e) => {
            log::error!("Cannot start the server thread: {e}");
            None
        }
    };
    terminal::finish();
    log::logger().flush();
    if let Some(code) = exit_code {
        // 0, or `restart.exit-code` after `/soulshale restart`.
        ExitCode::from(code)
    } else {
        terminal::hold_window();
        ExitCode::FAILURE
    }
}

/// Ctrl-C and SIGTERM, installed before the server starts.
#[derive(Default)]
struct Signals {
    /// A stop was asked for before the server ran.
    requested: AtomicBool,
    /// The running server.
    handle: Mutex<Option<ServerHandle>>,
}

impl Signals {
    fn install() -> Arc<Signals> {
        let signals = Arc::new(Signals::default());
        let handler = Arc::clone(&signals);
        if let Err(e) = ctrlc::set_handler(move || handler.signal()) {
            log::warn!("Cannot handle Ctrl-C and SIGTERM: {e}");
        }
        signals
    }

    /// A signal: stops the running server; during the start the server stops right after it
    /// (a world half created is never left behind), and a second signal ends the process.
    fn signal(&self) {
        let handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handle) = handle.as_ref() {
            handle.stop();
        } else if self.requested.swap(true, Ordering::SeqCst) {
            log::warn!("Stopping without saving");
            log::logger().flush();
            std::process::exit(130);
        } else {
            log::info!("Stopping once the start finished (signal again to stop at once)");
        }
    }

    fn stop_requested(&self) -> bool {
        self.requested.load(Ordering::SeqCst)
    }

    /// The server runs: signals stop it from now on, and one during the start stops it now.
    fn running(&self, server: &ServerHandle) {
        let mut handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        *handle = Some(server.clone());
        if self.stop_requested() {
            server.stop();
        }
    }
}

/// `Soulshale <version> (Minecraft <id>, <commit>)`.
fn version() -> String {
    format!(
        "Soulshale {} (Minecraft {}, {})",
        env!("CARGO_PKG_VERSION"),
        soulshale_data::version::VERSION_ID,
        env!("SOULSHALE_COMMIT")
    )
}

/// The author, website and licence line of `soulshale --version`.
fn about() -> String {
    format!(
        "by {}, {}, licensed under {}",
        env!("CARGO_PKG_AUTHORS"),
        env!("CARGO_PKG_HOMEPAGE"),
        env!("CARGO_PKG_LICENSE")
    )
}

/// `soulshale convert [--to <format>] [--dir <path>]`.
fn convert(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut to = None;
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next().as_deref()) {
            ("--dir", Some(path)) => dir = PathBuf::from(path),
            ("--to", Some("soulshale" | "vanillite")) => {
                to = Some(soulshale_storage::WorldFormat::Soulshale)
            }
            ("--to", Some("anvil")) => to = Some(soulshale_storage::WorldFormat::Anvil),
            _ => {
                eprintln!("Invalid option {arg:?}\n\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    logger::init();
    match soulshale_server::convert_world(&dir, to) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("Conversion failed: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `soulshale upgrade-world [--dir <path>]`.
fn upgrade_world(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--dir", Some(path)) => dir = PathBuf::from(path),
            _ => {
                eprintln!("Invalid option {arg:?}\n\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    logger::init();
    match soulshale_server::upgrade_world(&dir) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("Upgrade failed: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `soulshale backup list | restore <backup> [--to <folder>] | export <backup> [--to <file>]`
/// with `[--dir <path>]`.
fn backup(mut args: impl Iterator<Item = String>) -> ExitCode {
    let action = args.next();
    let mut dir = PathBuf::from(".");
    let mut backup = None;
    let mut to = None;
    while let Some(arg) = args.next() {
        let target = match arg.as_str() {
            "--dir" => &mut dir,
            "--to" => to.insert(PathBuf::new()),
            _ if backup.is_none() && !arg.starts_with("--") => {
                backup = Some(arg);
                continue;
            }
            _ => {
                eprintln!("Invalid option {arg:?}\n\n{USAGE}");
                return ExitCode::FAILURE;
            }
        };
        let Some(value) = args.next() else {
            eprintln!("{arg} needs a path\n\n{USAGE}");
            return ExitCode::FAILURE;
        };
        *target = PathBuf::from(value);
    }
    logger::init();
    let result = match (action.as_deref(), backup.as_deref()) {
        (Some("list"), None) => soulshale_server::backup_list(&dir).map(|list| {
            if list.is_empty() {
                println!("No backups");
            }
            for b in list {
                println!(
                    "{:<40} {:>12} bytes  {}",
                    b.display(),
                    b.size,
                    b.path.display()
                );
            }
        }),
        (Some("restore"), Some(backup)) => {
            soulshale_server::backup_restore(&dir, backup, to.as_deref()).map(|stats| {
                if let Some(saved) = &stats.saved {
                    log::info!("The replaced worlds are kept as {}", saved.display());
                }
                log::info!(
                    "Restored {backup}: {} files ({} bytes)",
                    stats.files,
                    stats.bytes
                );
            })
        }
        (Some("export"), Some(backup)) => soulshale_server::backup_export(&dir, backup, to)
            .map(|(out, len)| log::info!("Exported {backup} to {} ({len} bytes)", out.display())),
        _ => {
            eprintln!("backup needs list, restore <backup> or export <backup>\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("Backup {}: {e}", action.unwrap_or_default());
            ExitCode::FAILURE
        }
    }
}

/// `soulshale export <target> [--to <format>] [--dir <path>]`.
fn export(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut target = None;
    let mut to = soulshale_storage::WorldFormat::Anvil;
    while let Some(arg) = args.next() {
        match (arg.as_str(), target.is_none()) {
            ("--dir", _) => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a folder\n\n{USAGE}");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            ("--to", _) => match args.next().as_deref() {
                Some("anvil") => to = soulshale_storage::WorldFormat::Anvil,
                Some("soulshale" | "vanillite") => to = soulshale_storage::WorldFormat::Soulshale,
                _ => {
                    eprintln!("--to needs anvil or soulshale\n\n{USAGE}");
                    return ExitCode::FAILURE;
                }
            },
            (_, true) if !arg.starts_with("--") => target = Some(PathBuf::from(arg)),
            _ => {
                eprintln!("Invalid option {arg:?}\n\n{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(target) = target else {
        eprintln!("export needs a target folder\n\n{USAGE}");
        return ExitCode::FAILURE;
    };
    logger::init();
    match soulshale_server::export_world(&dir, &target, to) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("Export failed: {e}");
            ExitCode::FAILURE
        }
    }
}
