//! Event records of worlds, chunks and Bedrock forms.

use crate::v2::prelude::*;

decl! {
    types {}
    consts {}
    structs {
        /// `CHUNK_LOAD` and `CHUNK_UNLOAD`.
        pub struct ChunkEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// Chunk X.
            pub x: i32,
            /// Chunk Z.
            pub z: i32,
            /// Whether it was generated now (loading).
            pub generated: Bool,
        }
        /// `WORLD_SAVE`.
        pub struct WorldEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
        }
        /// `WEATHER_CHANGE`.
        pub struct WeatherChangeEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The new weather ([`worlds::weather`]).
            pub to: u32,
            /// The old weather.
            pub from: u32,
        }
        /// `TIME_SKIP`.
        pub struct TimeSkipEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The ticks skipped; changeable.
            pub ticks: i64,
        }
        /// `PORTAL_CREATE`.
        pub struct PortalCreateEvent {
            /// Header; cancellable.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The portal's lowest corner.
            pub pos: BlockPos,
            /// The entity whose travel created it ([`Uuid::NIL`] when fire lit it).
            pub entity: Uuid,
        }
        /// `WORLD_LOAD` and `WORLD_UNLOAD`.
        pub struct WorldLoadEvent {
            /// Header; cancellable for unloading: it stays loaded.
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// Its dimension key.
            pub dimension: Str,
            /// Its folder.
            pub folder: Str,
            /// Whether its chunks are saved (unloading).
            pub save: Bool,
        }
        /// `WORLD_OVERLOAD`.
        pub struct OverloadEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The world.
            pub world: WorldHandle,
            /// The new level (0: no load shed).
            pub level: u32,
            /// The old level.
            pub previous: u32,
            /// The smoothed tick time in milliseconds.
            pub mspt: f64,
            /// What the level sheds.
            pub sheds: Str,
        }
        /// `BEDROCK_FORM_RESPONSE`.
        pub struct FormResponseEvent {
            /// Header (not cancellable).
            pub header: EventHeader,
            /// The player (its Java UUID).
            pub player: Uuid,
            /// The form's id from `bedrock.send_form`.
            pub form: u32,
            /// Whether the player closed the form without an answer (`data` is empty).
            pub closed: Bool,
            /// The client's answer as JSON text, as the Bedrock form protocol defines it.
            pub data: Str,
        }
    }
}
