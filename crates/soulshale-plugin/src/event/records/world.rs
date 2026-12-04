//! Generated from the ABI's definition of the events by `tests/generated.rs`: do not edit.

#![allow(clippy::doc_markdown, reason = "the documentation is the definition's")]
#![allow(clippy::elidable_lifetime_names, reason = "generated uniformly for records with and without borrowed fields")]

use soulshale_abi::v2 as abi;

use crate::event::Event;

///  `CHUNK_LOAD` and `CHUNK_UNLOAD`.
///
/// The record of [`ChunkLoad`](super::super::ChunkLoad), [`ChunkUnload`](super::super::ChunkUnload).
#[derive(Debug)]
pub struct ChunkEvent<'a> {
    raw: &'a mut abi::events::ChunkEvent,
}

impl<'a> Event<'a> for ChunkEvent<'a> {
    type Raw = abi::events::ChunkEvent;

    fn wrap(raw: &'a mut abi::events::ChunkEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> ChunkEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::ChunkEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  Chunk X.
    pub fn x(&self) -> i32 {
        self.raw.x
    }

    ///  Chunk Z.
    pub fn z(&self) -> i32 {
        self.raw.z
    }

    ///  Whether it was generated now (loading).
    pub fn generated(&self) -> bool {
        self.raw.generated != 0
    }
}

///  `WORLD_SAVE`.
///
/// The record of [`WorldSave`](super::super::WorldSave).
#[derive(Debug)]
pub struct WorldEvent<'a> {
    raw: &'a mut abi::events::WorldEvent,
}

impl<'a> Event<'a> for WorldEvent<'a> {
    type Raw = abi::events::WorldEvent;

    fn wrap(raw: &'a mut abi::events::WorldEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> WorldEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::WorldEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }
}

///  `WEATHER_CHANGE`.
///
/// The record of [`WeatherChange`](super::super::WeatherChange).
#[derive(Debug)]
pub struct WeatherChangeEvent<'a> {
    raw: &'a mut abi::events::WeatherChangeEvent,
}

impl<'a> Event<'a> for WeatherChangeEvent<'a> {
    type Raw = abi::events::WeatherChangeEvent;

    fn wrap(raw: &'a mut abi::events::WeatherChangeEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> WeatherChangeEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::WeatherChangeEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The new weather (`worlds::weather`).
    pub fn to(&self) -> u32 {
        self.raw.to
    }

    ///  The old weather.
    pub fn from(&self) -> u32 {
        self.raw.from
    }
}

///  `TIME_SKIP`.
///
/// The record of [`TimeSkip`](super::super::TimeSkip).
#[derive(Debug)]
pub struct TimeSkipEvent<'a> {
    raw: &'a mut abi::events::TimeSkipEvent,
}

impl<'a> Event<'a> for TimeSkipEvent<'a> {
    type Raw = abi::events::TimeSkipEvent;

    fn wrap(raw: &'a mut abi::events::TimeSkipEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> TimeSkipEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::TimeSkipEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The ticks skipped; changeable.
    pub fn ticks(&self) -> i64 {
        self.raw.ticks
    }

    /// Changes `ticks`.
    pub fn set_ticks(&mut self, value: i64) {
        self.raw.ticks = value;
    }
}

///  `PORTAL_CREATE`.
///
/// The record of [`PortalCreate`](super::super::PortalCreate).
#[derive(Debug)]
pub struct PortalCreateEvent<'a> {
    raw: &'a mut abi::events::PortalCreateEvent,
}

impl<'a> Event<'a> for PortalCreateEvent<'a> {
    type Raw = abi::events::PortalCreateEvent;

    fn wrap(raw: &'a mut abi::events::PortalCreateEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> PortalCreateEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::PortalCreateEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The portal's lowest corner.
    pub fn pos(&self) -> abi::BlockPos {
        self.raw.pos
    }

    ///  The entity whose travel created it (`Uuid::NIL` when fire lit it).
    pub fn entity(&self) -> abi::Uuid {
        self.raw.entity
    }
}

///  `WORLD_LOAD` and `WORLD_UNLOAD`.
///
/// The record of [`WorldLoad`](super::super::WorldLoad), [`WorldUnload`](super::super::WorldUnload).
#[derive(Debug)]
pub struct WorldLoadEvent<'a> {
    raw: &'a mut abi::events::WorldLoadEvent,
}

impl<'a> Event<'a> for WorldLoadEvent<'a> {
    type Raw = abi::events::WorldLoadEvent;

    fn wrap(raw: &'a mut abi::events::WorldLoadEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> WorldLoadEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::WorldLoadEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  Its dimension key.
    pub fn dimension(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.dimension) }
    }

    ///  Its folder.
    pub fn folder(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.folder) }
    }

    ///  Whether its chunks are saved (unloading).
    pub fn save(&self) -> bool {
        self.raw.save != 0
    }
}

///  `WORLD_OVERLOAD`.
///
/// The record of [`WorldOverload`](super::super::WorldOverload).
#[derive(Debug)]
pub struct OverloadEvent<'a> {
    raw: &'a mut abi::events::OverloadEvent,
}

impl<'a> Event<'a> for OverloadEvent<'a> {
    type Raw = abi::events::OverloadEvent;

    fn wrap(raw: &'a mut abi::events::OverloadEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> OverloadEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::OverloadEvent {
        self.raw
    }

    ///  The world.
    pub fn world(&self) -> abi::WorldHandle {
        self.raw.world
    }

    ///  The new level (0: no load shed).
    pub fn level(&self) -> u32 {
        self.raw.level
    }

    ///  The old level.
    pub fn previous(&self) -> u32 {
        self.raw.previous
    }

    ///  The smoothed tick time in milliseconds.
    pub fn mspt(&self) -> f64 {
        self.raw.mspt
    }

    ///  What the level sheds.
    pub fn sheds(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.sheds) }
    }
}

///  `BEDROCK_FORM_RESPONSE`.
///
/// The record of [`BedrockFormResponse`](super::super::BedrockFormResponse).
#[derive(Debug)]
pub struct FormResponseEvent<'a> {
    raw: &'a mut abi::events::FormResponseEvent,
}

impl<'a> Event<'a> for FormResponseEvent<'a> {
    type Raw = abi::events::FormResponseEvent;

    fn wrap(raw: &'a mut abi::events::FormResponseEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> FormResponseEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::FormResponseEvent {
        self.raw
    }

    ///  The player (its Java UUID).
    pub fn player(&self) -> abi::Uuid {
        self.raw.player
    }

    ///  The form's id from `bedrock.send_form`.
    pub fn form(&self) -> u32 {
        self.raw.form
    }

    ///  Whether the player closed the form without an answer (`data` is empty).
    pub fn closed(&self) -> bool {
        self.raw.closed != 0
    }

    ///  The client's answer as JSON text, as the Bedrock form protocol defines it.
    pub fn data(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.data) }
    }
}

///  An event of a kind from `kind_of`, fired by a plugin with `fire`.
///
/// The record of plugin events ([`Custom`](super::super::Custom)).
#[derive(Debug)]
pub struct CustomEvent<'a> {
    raw: &'a mut abi::events::CustomEvent,
}

impl<'a> Event<'a> for CustomEvent<'a> {
    type Raw = abi::events::CustomEvent;

    fn wrap(raw: &'a mut abi::events::CustomEvent) -> Self {
        Self { raw }
    }

    fn header(&self) -> &abi::EventHeader {
        &self.raw.header
    }

    fn header_mut(&mut self) -> &mut abi::EventHeader {
        &mut self.raw.header
    }
}

impl<'a> CustomEvent<'a> {
    /// The record as the ABI passes it.
    pub fn raw(&self) -> &abi::events::CustomEvent {
        self.raw
    }

    ///  The name the kind was registered with.
    pub fn name(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.name) }
    }

    ///  The id of the plugin that fired it.
    pub fn source(&self) -> &'a str {
        // SAFETY: the host's strings are valid during the handler.
        unsafe { crate::text::str(self.raw.source) }
    }

    ///  The payload, in a format the plugins agree on.
    pub fn data(&self) -> &'a [u8] {
        let b = self.raw.data;
        if b.len == 0 || b.ptr.is_null() {
            return &[];
        }
        // SAFETY: the host's bytes are valid during the handler.
        unsafe { std::slice::from_raw_parts(b.ptr, b.len) }
    }
}
