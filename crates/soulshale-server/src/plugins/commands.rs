//! `soulshale.commands` for plugins (ABI 2): console commands and command trees of players.

use soulshale_abi::v2::commands::{CommandResult, Sender, sender};
use soulshale_abi::v2::{Uuid, WorldHandle};
use soulshale_plugin_host::v2::{Caller, CommandsGlobal, CommandsWrite, Error, Result};

use super::{LevelView, PluginWorld, Services};
use crate::commands::plugin_run::{self, Refused};

impl CommandsGlobal for Services {
    fn run_console(&self, caller: &Caller<'_>, line: &str) -> Result<()> {
        let global = self.global.upgrade().ok_or_else(Error::wrong_phase)?;
        let handle = global.handle.get().ok_or_else(Error::wrong_phase)?;
        log::debug!("[{}] runs the console command: {line}", caller.id());
        handle.console(line.to_owned());
        Ok(())
    }

    fn update(&self, _caller: &Caller<'_>, player: Uuid) -> Result<()> {
        let global = self.global.upgrade().ok_or_else(Error::wrong_phase)?;
        let player = player.to_u128();
        if global
            .players
            .connection(crate::player_list::Uuid(player))
            .is_none()
        {
            return Err(Error::not_found("the player is offline"));
        }
        crate::commands::permissions_changed(&global, player);
        Ok(())
    }
}

impl CommandsWrite for PluginWorld<'_> {
    fn run(&mut self, _world: WorldHandle, from: &Sender, line: &str) -> Result<CommandResult> {
        let who = match from.kind {
            sender::CONSOLE => plugin_run::Sender::Console,
            sender::PLAYER => plugin_run::Sender::Player(from.entity.to_u128()),
            sender::ENTITY => plugin_run::Sender::Entity(from.entity.to_u128()),
            sender::COMMAND_BLOCK => plugin_run::Sender::Block(soulshale_base::Vec3::new(
                from.pos.x, from.pos.y, from.pos.z,
            )),
            _ => return Err(Error::invalid("unknown sender kind")),
        };
        match plugin_run::run(self.0, self.1, who, line) {
            Ok(o) => Ok(CommandResult {
                known: u32::from(o.known),
                parsed: u32::from(o.parsed),
                successes: o.successes,
                result: o.result,
            }),
            Err(Refused::NoSender) => Err(Error::not_found("the sender is not in the world")),
            Err(Refused::TooDeep) => Err(Error::new(
                soulshale_abi::v2::status::ERROR,
                "commands run from commands nest too deep",
            )),
        }
    }
}

/// Read-only views run no commands (`WRONG_OWNER`).
impl CommandsWrite for LevelView<'_> {}
