use std::collections::HashMap;

use crate::utils::{ExpectNone, MaybeRecognizedHelper, SometimesMissingHelper};
use crate::{
    enums::{Day, GameStat, LeagueScale, SeasonStatus, Slot},
    game::{Event, PitcherEntry, Weather},
    utils::{extra_fields_deserialize, AddedLaterResult, MaybeRecognizedResult},
};

use serde::{Deserialize, Serialize};
use serde_with::serde_as;

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Game {
    #[serde(rename = "AwaySP")]
    pub away_sp: String,
    pub away_team_abbreviation: String,
    pub away_team_color: String,
    pub away_team_emoji: String,
    #[serde(rename = "AwayTeamID")]
    pub away_team_id: String,
    pub away_team_name: String,

    #[serde(rename = "HomeSP")]
    pub home_sp: String,
    pub home_team_abbreviation: String,
    pub home_team_color: String,
    pub home_team_emoji: String,
    #[serde(rename = "HomeTeamID")]
    pub home_team_id: String,
    pub home_team_name: String,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub hype_active: AddedLaterResult<bool>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub half_inning_errors: AddedLaterResult<u8>,

    pub season: u32,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub day: MaybeRecognizedResult<Day>,
    pub state: String,

    pub weather: Weather,
    #[serde(rename = "Realm")]
    pub realm_id: String,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub ballpark_name: AddedLaterResult<String>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub ballpark_relics: AddedLaterResult<Vec<String>>,

    /// TeamID -> PlayerID -> Stat -> Value
    #[serde_as(as = "HashMap<_, HashMap<_, HashMap<MaybeRecognizedHelper<_>, _>>>")]
    pub stats: HashMap<String, HashMap<String, HashMap<MaybeRecognizedResult<GameStat>, i32>>>,

    /// TeamID -> Stat -> Value. Added in s16
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<HashMap<_, HashMap<MaybeRecognizedHelper<_>, _>>>")]
    pub team_stats:
        AddedLaterResult<HashMap<String, HashMap<MaybeRecognizedResult<GameStat>, i32>>>,

    /// PitcherEntries were not retroactively added to old games
    ///
    /// TeamID -> PitcherEntry for that team.
    #[serde(
        rename = "PitcherEntry",
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub pitcher_entries: AddedLaterResult<HashMap<String, PitcherEntry>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// TODO
    pub(crate) current_pitcher_state: AddedLaterResult<serde_json::Value>,

    /// PitchersUsed was not retroactively added to old games
    ///
    /// TeamID -> List of pitchers for that team.
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub pitchers_used: AddedLaterResult<HashMap<String, Vec<String>>>,

    #[serde_as(as = "Vec<MaybeRecognizedHelper<_>>")]
    pub away_lineup: Vec<MaybeRecognizedResult<Slot>>,
    #[serde_as(as = "Vec<MaybeRecognizedHelper<_>>")]
    pub home_lineup: Vec<MaybeRecognizedResult<Slot>>,
    #[serde(rename = "DayID")]
    pub day_id: String,
    #[serde(rename = "SeasonID")]
    pub season_id: String,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub season_status: MaybeRecognizedResult<SeasonStatus>,
    #[serde(rename = "League")]
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub league_scale: MaybeRecognizedResult<LeagueScale>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<ExpectNone<_>>")]
    pub(super) hype_end_index: AddedLaterResult<Option<serde_json::Value>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub aurora_photos: AddedLaterResult<Vec<AuroraPhoto>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// ids
    pub ejected_players: AddedLaterResult<Vec<String>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub geomagnetic_pending: AddedLaterResult<bool>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// Team id => bench
    pub original_bench: AddedLaterResult<HashMap<String, Bench>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// Team id => slot => player id
    pub original_rosters: AddedLaterResult<HashMap<String, HashMap<Slot, String>>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// TODO
    pub(super) pending_save: AddedLaterResult<HashMap<String, serde_json::Value>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// TODO
    pub(super) hold_candidates: AddedLaterResult<HashMap<String, Vec<serde_json::Value>>>,

    pub event_log: Vec<Event>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<HashMap<_, MaybeRecognizedHelper<_>>>")]
    pub temp_flood_pitcher_restore: AddedLaterResult<HashMap<String, MaybeRecognizedResult<Slot>>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub uses_ballpark_effects: AddedLaterResult<bool>,

    // Looking at the structure of this, I suspect it changes over the course of
    // a game, and I don't want to restrict parsing in any way that might cause
    // an otherwise-valid game to fail to deserialize. So I'm just going to put
    // it into a generic JSON value container for now.
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub solar_eclipse_contest: AddedLaterResult<serde_json::Value>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub solar_eclipse_event: AddedLaterResult<serde_json::Value>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub solar_eclipse_return_state: AddedLaterResult<serde_json::Value>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub solar_eclipse_triggered: AddedLaterResult<serde_json::Value>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub solar_eclipse_winner: AddedLaterResult<serde_json::Value>,

    // This refers to the s18 corruption, which adds a temporary mod
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// id -> boolean
    pub corrupted_players: AddedLaterResult<HashMap<String, bool>>,

    // Added s18
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    /// team id -> human-friendly runs display -> runs object
    pub token_earnings: AddedLaterResult<HashMap<String, HashMap<String, serde_json::Value>>>,  // TODO
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "Result::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub judgment_law: AddedLaterResult<String>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuroraPhoto {
    pub luck: f64,
    /// id
    pub player: String,
    pub slot: Slot,
    pub team: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Bench {
    /// ids
    pub batters: Vec<String>,
    /// ids
    pub pitchers: Vec<String>,
}
