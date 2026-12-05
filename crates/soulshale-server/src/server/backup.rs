//! Backups (`backup.*`, `/soulshale backup`): the world is saved, then archived on a
//! background thread.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use soulshale_storage::backup::BackupSettings;

use super::Server;

impl Server {
    /// When the backup after one starting now is due.
    pub(super) fn backup_due_after(&self) -> Instant {
        let minutes = self.config.server.backup.interval.get().unwrap_or(0);
        Instant::now() + Duration::from_secs(u64::from(minutes) * 60)
    }

    /// Ticks until the next autosave round.
    pub(crate) fn ticks_until_autosave(&self) -> i64 {
        self.ticks_until_autosave
    }

    /// When the next automatic backup is due (`backup.interval`); `None` without.
    pub(crate) fn next_backup_in(&self) -> Option<Duration> {
        self.config
            .server
            .backup
            .interval
            .get()
            .map(|_| self.next_backup.saturating_duration_since(Instant::now()))
    }

    /// Whether a backup runs.
    pub(crate) fn backup_running(&self) -> bool {
        self.backup.as_ref().is_some_and(|b| !b.is_finished())
    }

    /// Saves everything and archives the world on a background thread once the saves are
    /// written (`backup.*`), after `SERVER_BACKUP_START`; whether it started. A `label` names the
    /// archive and keeps it out of the `backup.keep` rotation.
    pub(crate) fn start_backup(&mut self, label: Option<String>) -> bool {
        if self.backup_running() {
            log::warn!("Skipping a backup: the previous one is still running");
            return false;
        }
        if !crate::operator::events::backup_start(&self.global) {
            log::info!("A plugin cancelled the backup");
            return false;
        }
        self.global.operator.backups.started();
        let rules = &self.config.server.backup;
        let settings = BackupSettings {
            directory: self.dir.join(&rules.directory),
            keep: rules.keep,
            compression_level: rules.compression_level,
        };
        let level_name = self.config.properties.level_name.clone();
        let mut sources: Vec<PathBuf> = Vec::new();
        for world in self.global.dimensions.worlds() {
            let dir = match self.global.dimensions.folder(world) {
                Some(folder) => self.dir.join(folder),
                None => self.layout.world_dir(
                    &self.dir,
                    &level_name,
                    self.global.dimensions.name_or_overworld(world),
                ),
            };
            // A world Paper created lies inside the default world's folder.
            if !sources.iter().any(|s| dir.starts_with(s)) {
                sources.push(dir);
            }
        }
        let (saved, wait) = mpsc::channel::<()>();
        self.save_everything(
            false,
            false,
            Some(Box::new(move || {
                let _ = saved.send(());
            })),
        );
        let writer = self.global.level.writer().clone();
        let global = Arc::clone(&self.global);
        let thread = std::thread::Builder::new()
            .name("Backup".to_owned())
            .spawn(move || {
                // A crashed world drops the sender; the backup is made anyway.
                let _ = wait.recv();
                writer.flush();
                log::info!("Backing up level '{level_name}'");
                let started = Instant::now();
                let archive = soulshale_storage::backup::create_backup(
                    &level_name,
                    label.as_deref(),
                    &sources,
                    &settings,
                )
                .map_err(|e| e.to_string());
                match &archive {
                    Ok(path) => log::info!(
                        "Backup saved to {} ({:.1}s)",
                        path.display(),
                        started.elapsed().as_secs_f64()
                    ),
                    Err(e) => log::error!("Backup of level '{level_name}' failed: {e}"),
                }
                crate::operator::backup_finished(&global, archive, started.elapsed());
            });
        match thread {
            Ok(thread) => self.backup = Some(thread),
            Err(e) => {
                log::error!("Cannot start the backup thread: {e}");
                crate::operator::backup_finished(&self.global, Err(e.to_string()), Duration::ZERO);
                return false;
            }
        }
        true
    }
}
