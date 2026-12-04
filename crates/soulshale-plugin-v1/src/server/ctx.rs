//! [`Ctx`]: the context of one call.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

#[allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "the context uses most of the server module's imports"
)]
use super::*;

/// The context of one call: what its owner may touch. It cannot be kept beyond the call.
#[derive(Debug)]
pub struct Ctx<'a> {
    pub(super) raw: *mut abi::Context,
    /// The call is an entity task's retired callback ([`Server::schedule_entity`]).
    pub(super) retiring: bool,
    _call: PhantomData<&'a mut ()>,
}

impl Ctx<'_> {
    pub(crate) fn new(raw: *mut abi::Context) -> Self {
        Ctx {
            raw,
            retiring: false,
            _call: PhantomData,
        }
    }

    /// Thread-safe server access.
    ///
    /// # Panics
    ///
    /// Never after `load`: contexts only exist in calls from the host.
    #[allow(
        clippy::expect_used,
        reason = "contexts are only handed to the plugin in host calls after `load` (documented)"
    )]
    pub fn server(&self) -> Server {
        Server::get().expect("contexts only exist after load")
    }

    pub(super) fn api(&self) -> &'static abi::HostApi {
        self.server().api()
    }

    /// The world this context owns; `None` for global and background contexts and in handlers
    /// that run where blocks cannot be touched (chat, commands, damage).
    pub fn world(&self) -> Option<World> {
        let mut world = 0;
        // SAFETY: valid host function and context of this call.
        let s = unsafe { (self.api().owner_world)(self.raw, &mut world) };
        (s == status::OK).then_some(World(world))
    }

    /// The block state at a position, e.g. `minecraft:oak_log[axis=y]`.
    pub fn block(&mut self, world: World, pos: BlockPos) -> Result<String, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call and buffer.
        read_string(|out| unsafe { (api.block_get)(raw, world.0, pos.to_abi(), out) })
            .map_err(|s| Error::check(s).err().unwrap_or(Error::InvalidArgument))
    }

    /// Sets a block state (with Vanilla's neighbour updates), e.g. `minecraft:stone`.
    pub fn set_block(&mut self, world: World, pos: BlockPos, state: &str) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().block_set)(self.raw, world.0, pos.to_abi(), abi::Str::new(state))
        })
    }

    /// The numeric block state id at a position ([`Server::block_state_id`]); the fast path
    /// for code that reads many blocks.
    pub fn block_id(&mut self, world: World, pos: BlockPos) -> Result<u32, Error> {
        let mut out = 0;
        // SAFETY: valid host function, context of this call and output.
        Error::check(unsafe {
            (self.api().block_get_id)(self.raw, world.0, pos.to_abi(), &mut out)
        })?;
        Ok(out)
    }

    /// Sets a block state by numeric id.
    pub fn set_block_id(
        &mut self,
        world: World,
        pos: BlockPos,
        state: u32,
        mode: SetMode,
    ) -> Result<(), Error> {
        // SAFETY: valid host function and context of this call.
        Error::check(unsafe {
            (self.api().block_set_id)(self.raw, world.0, pos.to_abi(), state, mode.to_abi())
        })
    }

    /// The block state ids of a box in one call ([`BlockBox`] order); [`NO_BLOCK`] outside
    /// loaded chunks. At most [`abi::limits::MAX_BOX_VOLUME`] blocks.
    pub fn blocks(&mut self, world: World, area: BlockBox) -> Result<Vec<u32>, Error> {
        let mut out = vec![NO_BLOCK; area.volume()];
        self.blocks_into(world, area, &mut out)?;
        Ok(out)
    }

    /// [`Ctx::blocks`] into a buffer of at least the box's volume.
    pub fn blocks_into(
        &mut self,
        world: World,
        area: BlockBox,
        out: &mut [u32],
    ) -> Result<(), Error> {
        let area = area.to_abi();
        // SAFETY: valid host function, context of this call, box and buffer of `out.len()`.
        Error::check(unsafe {
            (self.api().blocks_get)(self.raw, world.0, &area, out.as_mut_ptr(), out.len())
        })
    }

    /// Sets the block states of a box in one call from `states` ([`BlockBox`] order, exactly
    /// its volume); [`NO_BLOCK`] entries and unloaded positions stay unchanged. Returns how
    /// many blocks changed. Unknown ids fail before any block changes.
    pub fn set_blocks(
        &mut self,
        world: World,
        area: BlockBox,
        states: &[u32],
        mode: SetMode,
    ) -> Result<usize, Error> {
        let area = area.to_abi();
        let mut changed = 0;
        // SAFETY: valid host function, context of this call, box, states and output.
        Error::check(unsafe {
            (self.api().blocks_set)(
                self.raw,
                world.0,
                &area,
                states.as_ptr(),
                states.len(),
                mode.to_abi(),
                &mut changed,
            )
        })?;
        Ok(changed)
    }

    /// The position of a player of the owned world.
    pub fn player_position(&mut self, player: Uuid) -> Result<Vec3, Error> {
        let mut out = abi::Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        // SAFETY: valid host function, context of this call and output.
        Error::check(unsafe { (self.api().player_position)(self.raw, player.to_abi(), &mut out) })?;
        Ok(Vec3::from_abi(out))
    }

    /// A persistent data value of an entity (or player) of the owned world; `None` when it
    /// has none under `key`. Keys are `namespace:path`; a key without a namespace uses the
    /// plugin's id. Values are saved with the entity (`BukkitValues`, as Paper does). Since
    /// ABI 1.4.
    pub fn entity_data(
        &mut self,
        world: World,
        entity: Uuid,
        key: &str,
    ) -> Result<Option<DataValue>, Error> {
        let (api, raw) = (self.api(), self.raw);
        let mut kind = 0;
        // SAFETY: valid host function, context of this call, key, output and sink.
        let bytes = collect_with(|sink| unsafe {
            (api.entity_data_get)(
                raw,
                world.0,
                entity.to_abi(),
                abi::Str::new(key),
                &mut kind,
                sink,
            )
        });
        match bytes {
            Ok(bytes) => Ok(Some(
                DataValue::decode(kind, &bytes).ok_or(Error::InvalidArgument)?,
            )),
            Err(Error::NotFound) if self.has_entity(world, entity) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Whether the entity is in the owned world (it answers an empty key list).
    pub(super) fn has_entity(&mut self, world: World, entity: Uuid) -> bool {
        self.entity_data_keys(world, entity).is_ok()
    }

    /// Sets a persistent data value of an entity (or player) of the owned world (at most
    /// 64 KiB, at most 256 keys per entity). Since ABI 1.4.
    pub fn set_entity_data(
        &mut self,
        world: World,
        entity: Uuid,
        key: &str,
        value: &DataValue,
    ) -> Result<(), Error> {
        let (kind, bytes) = value.encode();
        // SAFETY: valid host function, context of this call, key and bytes.
        Error::check(unsafe {
            (self.api().entity_data_set)(
                self.raw,
                world.0,
                entity.to_abi(),
                abi::Str::new(key),
                kind,
                abi::Bytes::new(&bytes),
            )
        })
    }

    /// Removes a persistent data value of an entity of the owned world. Since ABI 1.4.
    pub fn remove_entity_data(
        &mut self,
        world: World,
        entity: Uuid,
        key: &str,
    ) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and key.
        Error::check(unsafe {
            (self.api().entity_data_remove)(self.raw, world.0, entity.to_abi(), abi::Str::new(key))
        })
    }

    /// The persistent data keys of an entity of the owned world (all plugins' keys, with
    /// their namespaces). Since ABI 1.4.
    pub fn entity_data_keys(&mut self, world: World, entity: Uuid) -> Result<Vec<String>, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call and sink.
        let bytes = collect_with(|sink| unsafe {
            (api.entity_data_keys)(raw, world.0, entity.to_abi(), sink)
        })?;
        let text = String::from_utf8(bytes).map_err(|_| Error::InvalidArgument)?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    // ---- ABI 1.5 ----

    /// Fires a plugin event to the handlers registered with
    /// [`Registrar::on_plugin_event`](crate::Registrar::on_plugin_event); they get this
    /// context, so they may touch its world. Returns whether a handler cancelled it. Since
    /// ABI 1.5.
    pub fn fire_event(&mut self, name: &str, data: &[u8]) -> Result<bool, Error> {
        self.server().fire_event_in(self.raw, name, data)
    }

    /// A property ([`abi::player_prop`]) of a player of the owned world. Since ABI 1.5.
    pub fn player_prop(&mut self, world: World, player: Uuid, prop: u32) -> Result<f64, Error> {
        let mut out = 0.0;
        // SAFETY: valid host function, context of this call and output.
        Error::check(unsafe {
            (self.api().player_get)(self.raw, world.0, player.to_abi(), prop, &mut out)
        })?;
        Ok(out)
    }

    /// Changes a property ([`abi::player_prop`]) of a player of the owned world, e.g.
    /// `abi::player_prop::FOOD` to 20. Since ABI 1.5.
    pub fn set_player_prop(
        &mut self,
        world: World,
        player: Uuid,
        prop: u32,
        value: f64,
    ) -> Result<(), Error> {
        // SAFETY: valid host function and context of this call.
        Error::check(unsafe {
            (self.api().player_set)(self.raw, world.0, player.to_abi(), prop, value)
        })
    }

    /// A player's game mode. Since ABI 1.5.
    pub fn game_mode(&mut self, world: World, player: Uuid) -> Result<GameMode, Error> {
        self.player_prop(world, player, abi::player_prop::GAME_MODE)
            .map(|m| GameMode::from_abi(m as u32))
    }

    /// Sets a player's game mode as `/gamemode` does (game mode change handlers may refuse
    /// it). Since ABI 1.5.
    pub fn set_game_mode(
        &mut self,
        world: World,
        player: Uuid,
        mode: GameMode,
    ) -> Result<(), Error> {
        self.set_player_prop(
            world,
            player,
            abi::player_prop::GAME_MODE,
            f64::from(mode.to_abi()),
        )
    }

    /// Where an entity (or player) of the owned world is. Since ABI 1.5.
    pub fn location(&mut self, world: World, entity: Uuid) -> Result<Location, Error> {
        let mut out = Location {
            world,
            pos: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            yaw: 0.0,
            pitch: 0.0,
        }
        .to_abi();
        // SAFETY: valid host function, context of this call and output.
        Error::check(unsafe {
            (self.api().entity_location)(self.raw, world.0, entity.to_abi(), &mut out)
        })?;
        Ok(Location::from_abi(out))
    }

    /// The type of an entity of the owned world, e.g. `minecraft:zombie`. Since ABI 1.5.
    pub fn entity_type(&mut self, world: World, entity: Uuid) -> Result<String, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call and buffer.
        read_string(|out| unsafe { (api.entity_type)(raw, world.0, entity.to_abi(), out) })
            .map_err(|s| Error::check(s).err().unwrap_or(Error::InvalidArgument))
    }

    /// Teleports an entity of the owned world; players may go to another world. Since
    /// ABI 1.5.
    pub fn teleport(&mut self, world: World, entity: Uuid, to: Location) -> Result<(), Error> {
        let to = to.to_abi();
        // SAFETY: valid host function, context of this call and record.
        Error::check(unsafe {
            (self.api().entity_teleport)(self.raw, world.0, entity.to_abi(), &to)
        })
    }

    /// Sets an entity's motion in blocks per tick. Since ABI 1.5.
    pub fn set_velocity(
        &mut self,
        world: World,
        entity: Uuid,
        velocity: Vec3,
    ) -> Result<(), Error> {
        // SAFETY: valid host function and context of this call.
        Error::check(unsafe {
            (self.api().entity_set_velocity)(self.raw, world.0, entity.to_abi(), velocity.to_abi())
        })
    }

    /// Spawns an entity as `/summon` does, with optional SNBT data (`""` for none). Since
    /// ABI 1.5.
    pub fn spawn_entity(
        &mut self,
        world: World,
        kind: &str,
        pos: Vec3,
        nbt: &str,
    ) -> Result<Uuid, Error> {
        let mut out = abi::Uuid::NIL;
        // SAFETY: valid host function, context of this call, strings and output.
        Error::check(unsafe {
            (self.api().entity_spawn)(
                self.raw,
                world.0,
                abi::Str::new(kind),
                pos.to_abi(),
                abi::Str::new(nbt),
                &mut out,
            )
        })?;
        Ok(Uuid::from_abi(out))
    }

    /// Removes an entity (not a player) of the owned world. Since ABI 1.5.
    pub fn remove_entity(&mut self, world: World, entity: Uuid) -> Result<(), Error> {
        // SAFETY: valid host function and context of this call.
        Error::check(unsafe { (self.api().entity_remove)(self.raw, world.0, entity.to_abi()) })
    }

    /// The entities of the owned world within `radius` (at most 1024) of `center`, nearest
    /// first, optionally of one type. Since ABI 1.5.
    pub fn entities_near(
        &mut self,
        world: World,
        center: Vec3,
        radius: f64,
        kind: Option<&str>,
    ) -> Result<Vec<Uuid>, Error> {
        let mut buf = vec![abi::Uuid::NIL; 64];
        loop {
            let mut count = 0;
            // SAFETY: valid host function, context of this call, string and a buffer of
            // `buf.len()` entries.
            Error::check(unsafe {
                (self.api().entities_near)(
                    self.raw,
                    world.0,
                    center.to_abi(),
                    radius,
                    abi::Str::new(kind.unwrap_or("")),
                    buf.as_mut_ptr(),
                    buf.len(),
                    &mut count,
                )
            })?;
            if count <= buf.len() {
                return Ok(buf.iter().take(count).map(|u| Uuid::from_abi(*u)).collect());
            }
            buf.resize(count, abi::Uuid::NIL);
        }
    }

    pub(super) fn snbt(
        &mut self,
        f: impl FnOnce(*const abi::ByteSink) -> Status,
    ) -> Result<String, Error> {
        String::from_utf8(collect_with(f)?).map_err(|_| Error::InvalidArgument)
    }

    /// An entity's data as `/data get entity` shows it, as SNBT. Since ABI 1.5.
    pub fn entity_nbt(&mut self, world: World, entity: Uuid) -> Result<String, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call and sink.
        self.snbt(|sink| unsafe { (api.entity_nbt)(raw, world.0, entity.to_abi(), sink) })
    }

    /// Merges SNBT into an entity's data as `/data merge entity` (not players), e.g.
    /// `{Glowing:1b,CustomName:"Bob"}`. Since ABI 1.5.
    pub fn merge_entity_nbt(&mut self, world: World, entity: Uuid, nbt: &str) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().entity_nbt_merge)(self.raw, world.0, entity.to_abi(), abi::Str::new(nbt))
        })
    }

    /// Gives a living entity an effect. Since ABI 1.5.
    pub fn add_effect(&mut self, world: World, entity: Uuid, effect: &Effect) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().entity_effect_add)(
                self.raw,
                world.0,
                entity.to_abi(),
                abi::Str::new(&effect.effect),
                effect.duration,
                effect.amplifier,
                effect.flags(),
            )
        })
    }

    /// Removes an effect (`None`: all) from a living entity. Since ABI 1.5.
    pub fn remove_effect(
        &mut self,
        world: World,
        entity: Uuid,
        effect: Option<&str>,
    ) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().entity_effect_remove)(
                self.raw,
                world.0,
                entity.to_abi(),
                abi::Str::new(effect.unwrap_or("")),
            )
        })
    }

    /// Gives a player an item as `/give` does; the item as SNBT, e.g.
    /// `{id:"minecraft:diamond",count:3}`. Since ABI 1.5.
    pub fn give_item(&mut self, world: World, player: Uuid, item: &str) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().player_give)(self.raw, world.0, player.to_abi(), abi::Str::new(item))
        })
    }

    /// The item in a slot of an entity as SNBT (`{}` for none); slots are named as `/item`
    /// names them (`container.0`, `weapon.mainhand`, `armor.head`, `enderchest.3`). Since
    /// ABI 1.5.
    pub fn item(&mut self, world: World, entity: Uuid, slot: &str) -> Result<String, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call, string and sink.
        self.snbt(|sink| unsafe {
            (api.entity_item_get)(raw, world.0, entity.to_abi(), abi::Str::new(slot), sink)
        })
    }

    /// Puts an item (SNBT, `{}` for none) into a slot of an entity. Since ABI 1.5.
    pub fn set_item(
        &mut self,
        world: World,
        entity: Uuid,
        slot: &str,
        item: &str,
    ) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and strings.
        Error::check(unsafe {
            (self.api().entity_item_set)(
                self.raw,
                world.0,
                entity.to_abi(),
                abi::Str::new(slot),
                abi::Str::new(item),
            )
        })
    }

    /// The block entity at a position as SNBT (signs, chests, spawners, ...). Since ABI 1.5.
    pub fn block_entity_nbt(&mut self, world: World, pos: BlockPos) -> Result<String, Error> {
        let (api, raw) = (self.api(), self.raw);
        // SAFETY: valid host function, context of this call and sink.
        self.snbt(|sink| unsafe { (api.block_entity_nbt)(raw, world.0, pos.to_abi(), sink) })
    }

    /// Merges SNBT into a block entity as `/data merge block`. Since ABI 1.5.
    pub fn merge_block_entity_nbt(
        &mut self,
        world: World,
        pos: BlockPos,
        nbt: &str,
    ) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and string.
        Error::check(unsafe {
            (self.api().block_entity_merge)(self.raw, world.0, pos.to_abi(), abi::Str::new(nbt))
        })
    }

    /// Grants or revokes a player's advancement criterion (`None`: the whole advancement),
    /// as `/advancement ... only`. Since ABI 1.5.
    pub fn set_advancement(
        &mut self,
        world: World,
        player: Uuid,
        advancement: &str,
        criterion: Option<&str>,
        grant: bool,
    ) -> Result<(), Error> {
        // SAFETY: valid host function, context of this call and strings.
        Error::check(unsafe {
            (self.api().advancement_set)(
                self.raw,
                world.0,
                player.to_abi(),
                abi::Str::new(advancement),
                abi::Str::new(criterion.unwrap_or("")),
                u32::from(grant),
            )
        })
    }

    /// Whether a player has completed an advancement. Since ABI 1.5.
    pub fn advancement_done(
        &mut self,
        world: World,
        player: Uuid,
        advancement: &str,
    ) -> Result<bool, Error> {
        let mut out = 0;
        // SAFETY: valid host function, context of this call, string and output.
        Error::check(unsafe {
            (self.api().advancement_done)(
                self.raw,
                world.0,
                player.to_abi(),
                abi::Str::new(advancement),
                &mut out,
            )
        })?;
        Ok(out != 0)
    }
}
