//! `soulshale.scoreboard`: the main scoreboard: objectives, scores and teams.

use super::prelude::*;

decl! {
    types {}
    consts {
        /// Scoreboard display slots, Vanilla's `DisplaySlot` ids; the team sidebars follow as
        /// `SIDEBAR_TEAM_BLACK + colour index`.
        pub mod display_slot: u32 {
            /// The player list.
            LIST = 0,
            /// The sidebar.
            SIDEBAR = 1,
            /// Below the name.
            BELOW_NAME = 2,
            /// The sidebar of members of black teams (+ colour index up to 15, white).
            SIDEBAR_TEAM_BLACK = 3,
        }
        /// Team options ([`team_set`](Scoreboard::team_set)), as `/team modify` names them.
        pub mod team_option: u32 {
            /// `displayName` (a text).
            DISPLAY_NAME = 0,
            /// `color` (a colour name or `reset`).
            COLOR = 1,
            /// `prefix` (a text).
            PREFIX = 2,
            /// `suffix` (a text).
            SUFFIX = 3,
            /// `friendlyFire` (`true`/`false`).
            FRIENDLY_FIRE = 4,
            /// `seeFriendlyInvisibles` (`true`/`false`).
            SEE_FRIENDLY_INVISIBLES = 5,
            /// `nametagVisibility` (its Vanilla value).
            NAMETAG_VISIBILITY = 6,
            /// `deathMessageVisibility` (its Vanilla value).
            DEATH_MESSAGE_VISIBILITY = 7,
            /// `collisionRule` (its Vanilla value).
            COLLISION_RULE = 8,
        }
    }
    structs {
        /// A team of the main scoreboard (`team`): its options as `/team modify` takes them.
        pub struct TeamInfo {
            /// Size of this record in bytes.
            pub size: u32,
            /// Its name.
            pub name: Str,
            /// The display name as JSON text.
            pub display_name: Str,
            /// The prefix as JSON text.
            pub prefix: Str,
            /// The suffix as JSON text.
            pub suffix: Str,
            /// The colour name, or `reset`.
            pub color: Str,
            /// Friendly fire.
            pub friendly_fire: Bool,
            /// Members see invisible members.
            pub see_friendly_invisibles: Bool,
            /// `nametagVisibility`.
            pub nametag_visibility: Str,
            /// `deathMessageVisibility`.
            pub death_message_visibility: Str,
            /// `collisionRule`.
            pub collision_rule: Str,
            /// The members in join order (names, or entity UUIDs as text).
            pub members: Items<Str>,
        }
    }
}

interface! {
    /// Objectives, scores and teams of the main scoreboard. A holder is a player name or an
    /// entity UUID as text. From any thread.
    pub interface Scoreboard = "soulshale.scoreboard" (2, 0), export soulshale_scoreboard {
        /// Adds an objective: name, criterion (e.g. `dummy`), display name.
        /// [`status::INVALID_ARGUMENT`] when it exists.
        fn objective_add(plugin: PluginId, name: Str, criterion: Str, display: Text) [global];
        /// Removes an objective.
        fn objective_remove(plugin: PluginId, name: Str) [global];
        /// Shows an objective in a display slot ([`display_slot`]); an empty name clears it.
        fn objective_display(plugin: PluginId, slot: u32, name: Str) [global];
        /// A score of a holder in an objective; [`status::NOT_FOUND`] when it has none.
        fn score(plugin: PluginId, objective: Str, holder: Str) -> i32 [global];
        /// Sets a score.
        fn score_set(plugin: PluginId, objective: Str, holder: Str, value: i32) [global];
        /// Resets a holder's score in an objective (empty: in all).
        fn score_reset(plugin: PluginId, objective: Str, holder: Str) [global];
        /// Adds a team.
        fn team_add(plugin: PluginId, name: Str) [global];
        /// Removes a team.
        fn team_remove(plugin: PluginId, name: Str) [global];
        /// Puts a holder into a team (leaving its old one).
        fn team_join(plugin: PluginId, team: Str, holder: Str) [global];
        /// Takes a holder out of its team.
        fn team_leave(plugin: PluginId, holder: Str) [global];
        /// Changes a team option ([`team_option`]): texts as JSON text or plain, the others
        /// in their `/team modify` form.
        fn team_set(plugin: PluginId, team: Str, option: u32, value: Str) [global];
        /// The team of a holder; [`status::NOT_FOUND`] for none.
        fn team_of(plugin: PluginId, holder: Str) -> Str [global];
        /// The teams' names in creation order.
        fn teams(plugin: PluginId) -> Each<Str> [global];
        /// A team (one element); [`status::NOT_FOUND`] for an unknown team.
        fn team(plugin: PluginId, name: Str) -> Each<TeamInfo> [global];
    }
}

unit!(Scoreboard);
