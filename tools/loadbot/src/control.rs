//! Control lines of the bots (`say` on stdin: chat, commands, block actions) and the
//! `--log-chat` output.

use soulshale_protocol::codec::write_str;
use soulshale_protocol::ids;
use soulshale_protocol::packets::play::serverbound::{
    ContainerClick, ContainerClose, ContainerInput, DigAction, Hand, HashedStack,
    PlayerActionPacket, SetCarriedItem, UseItemOn,
};
use soulshale_protocol::types::BlockPos;

use crate::bot::{BotResult, Conn, body, chat_body, next};

/// The text of a `say` line for the bot `bot`: all of it, the rest after `@<bot> `, or `None`
/// when it is addressed to another bot.
pub(crate) fn addressed<'a>(bot: &str, text: &'a str) -> Option<&'a str> {
    match text.strip_prefix('@') {
        Some(rest) => {
            let (name, text) = rest.split_once(' ')?;
            (name == bot).then_some(text)
        }
        None => Some(text),
    }
}

/// One `--log-chat` line on stdout.
pub(crate) fn log_text(bot: &str, kind: &str, json: &str, name: Option<&str>) {
    let mut line = serde_json::json!({ "bot": bot, "kind": kind });
    let parse = |s: &str| serde_json::from_str(s).unwrap_or(serde_json::Value::Null);
    line["json"] = parse(json);
    if let Some(name) = name {
        line["name"] = parse(name);
    }
    println!("{line}");
}

/// Sends one `say` text: a block action (`!dig`, `!use`, `!slot`), a click into the menu
/// `screen` opened last (`!click <slot> [button]`, `!close`), a command or chat.
pub(crate) fn say(conn: &mut Conn, text: &str, sequence: &mut i32, screen: i32) -> BotResult<()> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let num = |i: usize| words.get(i).and_then(|w| w.parse::<i32>().ok());
    let pos = || {
        Some(BlockPos {
            x: num(1)?,
            y: num(2)?,
            z: num(3)?,
        })
    };
    match words.first().copied() {
        Some("!dig") => {
            if let Some(pos) = pos() {
                conn.queue(&PlayerActionPacket {
                    action: DigAction::StartDestroyBlock,
                    pos,
                    direction: 1,
                    sequence: next(sequence),
                })?;
            }
        }
        Some("!use") => {
            if let Some(pos) = pos() {
                conn.queue(&UseItemOn {
                    hand: Hand::MainHand,
                    pos,
                    face: num(4).unwrap_or(1),
                    cursor_x: 0.5,
                    cursor_y: 1.0,
                    cursor_z: 0.5,
                    inside: false,
                    world_border_hit: false,
                    sequence: next(sequence),
                })?;
            }
        }
        Some("!slot") => {
            if let Some(slot) = num(1).and_then(|n| i16::try_from(n).ok()) {
                conn.queue(&SetCarriedItem { slot })?;
            }
        }
        Some("!click") => {
            if let Some(slot) = num(1).and_then(|n| i16::try_from(n).ok()) {
                // State id 0: the server resends the menu, the click counts all the same.
                conn.queue(&ContainerClick {
                    container_id: screen,
                    state_id: 0,
                    slot,
                    button: num(2).and_then(|n| i8::try_from(n).ok()).unwrap_or(0),
                    input: ContainerInput::Pickup,
                    changed: Vec::new(),
                    carried: HashedStack { item: None },
                })?;
            }
        }
        Some("!close") => conn.queue(&ContainerClose {
            container_id: screen,
        })?,
        _ => match text.strip_prefix('/') {
            Some(command) => {
                let mut b = body(ids::play::serverbound::CHAT_COMMAND);
                write_str(&mut b, command);
                conn.queue_body(&b)?;
            }
            None => conn.queue_body(&chat_body(text))?,
        },
    }
    Ok(())
}
