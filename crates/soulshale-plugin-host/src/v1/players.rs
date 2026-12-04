//! The ABI 1 functions of online players: messages, titles, sounds, particles, transfers, saved data, statistics, advancements and Bedrock forms.

#[allow(
    clippy::wildcard_imports,
    reason = "the helpers and imports of the ABI 1 adapter"
)]
use super::*;

pub(super) unsafe extern "C" fn online_players(
    id: abi::PluginId,
    out: *mut abi::Uuid,
    cap: usize,
    count: *mut usize,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut players = Vec::new();
        if let Err(e) = PlayersGlobal::online(server, caller, &mut |p| players.push(*p)) {
            return e.code;
        }
        if !out.is_null() {
            for (i, player) in players.iter().take(cap).enumerate() {
                // SAFETY: the buffer has `cap` entries.
                unsafe { out.add(i).write(*player) };
            }
        }
        write(count, players.len())
    })
}

pub(super) unsafe extern "C" fn player_name(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::name(server, caller, player) {
            Ok(name) => write_str(out, &name),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn player_world(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::info(server, caller, player) {
            Ok(info) => write(out, info.world.index),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn player_send_message(
    id: abi::PluginId,
    player: abi::Uuid,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(PlayersGlobal::send_message(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

pub(super) unsafe extern "C" fn player_kick(
    id: abi::PluginId,
    player: abi::Uuid,
    reason: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(reason, format) {
        Some(text) => v2_done(PlayersGlobal::kick(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

pub(super) unsafe extern "C" fn player_set_tab_list(
    id: abi::PluginId,
    player: abi::Uuid,
    header: abi::Str,
    footer: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        let (Some(header), Some(footer)) = (text(header, format), text(footer, format)) else {
            return status::INVALID_ARGUMENT;
        };
        v2_done(PlayersGlobal::set_tab_list(
            server, caller, player, header, footer,
        ))
    })
}

pub(super) unsafe extern "C" fn player_send_action_bar(
    id: abi::PluginId,
    player: abi::Uuid,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(PlayersGlobal::send_action_bar(server, caller, player, text)),
        None => status::INVALID_ARGUMENT,
    })
}

pub(super) unsafe extern "C" fn player_send_title(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::TitleSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        if (spec.size as usize) < size_of::<abi::TitleSpec>() {
            return status::INVALID_ARGUMENT;
        }
        let title = abi::v2::players::TitleSpec {
            size: abi::size_of::<abi::v2::players::TitleSpec>(),
            title: v2_text(spec.title, spec.format),
            subtitle: v2_text(spec.subtitle, spec.format),
            fade_in_ticks: spec.fade_in,
            stay_ticks: spec.stay,
            fade_out_ticks: spec.fade_out,
        };
        v2_done(PlayersGlobal::send_title(server, caller, player, &title))
    })
}

pub(super) unsafe extern "C" fn broadcast_message(
    id: abi::PluginId,
    message: abi::Str,
    format: u32,
) -> Status {
    on_server_v2(id, |server, caller| match text(message, format) {
        Some(text) => v2_done(ServerGlobal::broadcast(server, caller, text)),
        None => status::INVALID_ARGUMENT,
    })
}

pub(super) unsafe extern "C" fn player_info(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::PlayerInfo,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::info(server, caller, player) {
            Ok(info) => write(
                out,
                abi::PlayerInfo {
                    size: abi::size_of::<abi::PlayerInfo>(),
                    world: info.world.index,
                    game_mode: info.game_mode,
                    op_level: info.op_level,
                    ping: info.ping,
                },
            ),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn player_address(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut address = String::new();
        let found = PlayersGlobal::client(server, caller, player, &mut |c| {
            // SAFETY: the server's strings are valid during the call.
            unsafe { str(c.address) }.clone_into(&mut address);
        });
        match found {
            Ok(()) => write_str(out, &address),
            Err(e) => e.code,
        }
    })
}

/// `bedrock_player` (ABI 1.22): what the Bedrock frontend knows about a player, as JSON.
pub(super) unsafe extern "C" fn bedrock_player(
    id: abi::PluginId,
    player: abi::Uuid,
    out: *mut abi::StrBuf,
) -> Status {
    on_server_v2(id, |server, caller| {
        let mut json = String::new();
        let found = BedrockGlobal::player(server, caller, player, &mut |b| {
            // SAFETY: the server's strings are valid during the call.
            let s = |s: abi::Str| unsafe { str(s) };
            json = serde_json::json!({
                "xuid": s(b.xuid), "username": s(b.username), "javaName": s(b.java_name),
                "version": s(b.version), "language": s(b.language), "deviceOs": b.device_os,
                "uiProfile": b.ui_profile, "inputMode": b.input_mode,
                "deviceModel": s(b.device_model),
            })
            .to_string();
        });
        match found {
            Ok(()) => write_str(out, &json),
            Err(e) => e.code,
        }
    })
}

/// `player_data_load` (ABI 1.23): a player's saved data, upgraded, as NBT.
pub(super) unsafe extern "C" fn player_data_load(
    id: abi::PluginId,
    player: abi::Uuid,
    sink: *const abi::ByteSink,
) -> Status {
    on_server_v2(id, |server, caller| {
        match PlayersGlobal::saved_data(server, caller, player) {
            Ok(nbt) => write_sink(sink, &nbt),
            Err(e) => e.code,
        }
    })
}

/// `player_data_save` (ABI 1.23): merges NBT into an offline player's saved data.
pub(super) unsafe extern "C" fn player_data_save(
    id: abi::PluginId,
    player: abi::Uuid,
    nbt: abi::Bytes,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes bytes valid for the call.
        match unsafe { bytes(nbt) } {
            Some(nbt) => v2_done(PlayersGlobal::save_data(server, caller, player, nbt)),
            None => status::INVALID_ARGUMENT,
        }
    })
}

/// `bedrock_send_form` (ABI 1.22): sends a form's JSON to a Bedrock player.
pub(super) unsafe extern "C" fn bedrock_send_form(
    id: abi::PluginId,
    player: abi::Uuid,
    json: abi::Str,
    form: *mut u32,
) -> Status {
    on_server_v2(id, |server, caller| {
        if json.len > abi::limits::MAX_FORM_JSON as usize {
            return status::INVALID_ARGUMENT;
        }
        let json = match arg(json) {
            Ok(j) => j,
            Err(s) => return s,
        };
        match BedrockGlobal::send_form(server, caller, player, json) {
            Ok(sent) => write(form, sent),
            Err(e) => e.code,
        }
    })
}

pub(super) unsafe extern "C" fn player_play_sound(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::SoundSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let sound = abi::v2::players::SoundSpec {
            size: abi::size_of::<abi::v2::players::SoundSpec>(),
            sound: spec.sound,
            source: spec.source,
            pos: spec.pos,
            volume: spec.volume,
            pitch: spec.pitch,
            seed: spec.seed,
        };
        v2_done(PlayersGlobal::play_sound(server, caller, player, &sound))
    })
}

pub(super) unsafe extern "C" fn player_stop_sound(
    id: abi::PluginId,
    player: abi::Uuid,
    sound: abi::Str,
    source: u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(sound) {
        Ok(sound) => v2_done(PlayersGlobal::stop_sound(
            server, caller, player, sound, source,
        )),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn player_spawn_particle(
    id: abi::PluginId,
    player: abi::Uuid,
    spec: *const abi::ParticleSpec,
) -> Status {
    on_server_v2(id, |server, caller| {
        // SAFETY: the plugin passes a valid record or null.
        let Some(spec) = (unsafe { spec.as_ref() }) else {
            return status::INVALID_ARGUMENT;
        };
        let particles = abi::v2::players::ParticleSpec {
            size: abi::size_of::<abi::v2::players::ParticleSpec>(),
            particle: spec.particle,
            pos: spec.pos,
            delta: spec.delta,
            speed: spec.speed,
            count: spec.count,
            force: spec.force,
        };
        v2_done(PlayersGlobal::spawn_particle(
            server, caller, player, &particles,
        ))
    })
}

pub(super) unsafe extern "C" fn player_transfer(
    id: abi::PluginId,
    player: abi::Uuid,
    host: abi::Str,
    port: u32,
) -> Status {
    on_server_v2(id, |server, caller| match arg(host) {
        Ok(host) => v2_done(PlayersGlobal::transfer(server, caller, player, host, port)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn player_statistic(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    name: abi::Str,
    out: *mut i32,
) -> Status {
    on_world(raw, world, |w| match arg(name) {
        Ok(name) => match PlayersRead::statistic(&*w, player, name) {
            Ok(v) => write(out, v),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn player_set_statistic(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    name: abi::Str,
    value: i32,
) -> Status {
    on_world(raw, world, |w| match arg(name) {
        Ok(name) => v2_done(PlayersWrite::set_statistic(w, player, name, value)),
        Err(s) => s,
    })
}

pub(super) unsafe extern "C" fn advancement_set(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    advancement: abi::Str,
    criterion: abi::Str,
    grant: u32,
) -> Status {
    on_world(raw, world, |w| {
        let (Ok(advancement), Ok(criterion)) = (name_arg(advancement), arg(criterion)) else {
            return status::INVALID_ARGUMENT;
        };
        v2_done(PlayersWrite::set_advancement(
            w,
            player,
            advancement,
            criterion,
            grant != 0,
        ))
    })
}

pub(super) unsafe extern "C" fn advancement_done(
    raw: *mut abi::Context,
    world: u32,
    player: abi::Uuid,
    advancement: abi::Str,
    out: *mut u32,
) -> Status {
    on_world(raw, world, |w| match name_arg(advancement) {
        Ok(advancement) => match PlayersRead::advancement_done(&*w, player, advancement) {
            Ok(done) => write(out, u32::from(done)),
            Err(e) => e.code,
        },
        Err(s) => s,
    })
}
