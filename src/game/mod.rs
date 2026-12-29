use std::marker::PhantomData;

use serde::de::value::{
    BorrowedStrDeserializer, MapAccessDeserializer, StrDeserializer, StringDeserializer,
    UnitDeserializer,
};
use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize};
use serde_with::serde_as;

use crate::enums::{Handedness, PitchType};
use crate::utils::{
    extra_fields_deserialize, maybe_recognized_from_str, maybe_recognized_to_string,
    MaybeRecognizedHelper, MaybeRecognizedResult, ZeroOrF64,
};

pub(crate) mod event;
pub(crate) mod game;
pub(crate) mod weather;

use crate::player::Modification;
pub use event::Event;
pub use game::Game;
pub use weather::Weather;

#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "S: Deserialize<'de>, MaybePlayer<S>: Deserialize<'de>"))]
pub struct EventBatter<S> {
    pub id: S,
    pub pa: S,
    pub avg: ZeroOrF64,
    pub bats: Handedness,
    pub name: MaybePlayer<S>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporary_modifications: Option<Vec<Modification<S>>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

impl EventBatter<String> {
    // Warning: this clones extra_fields
    pub fn map_as_str(&self) -> EventBatter<&str> {
        EventBatter {
            id: self.id.as_str(),
            pa: self.pa.as_str(),
            avg: self.avg,
            bats: self.bats,
            name: self.name.map_as_str(),
            temporary_modifications: self
                .temporary_modifications
                .as_ref()
                .map(|mods| mods.iter().map(|m| m.map_as_str()).collect()),
            extra_fields: self.extra_fields.clone(),
        }
    }
}

#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "S: Deserialize<'de>, MaybePlayer<S>: Deserialize<'de>"))]
pub struct EventPitcher<S> {
    pub id: S,
    pub pitches: u16,
    pub era: ZeroOrF64,
    pub throws: Handedness,
    pub name: MaybePlayer<S>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporary_modifications: Option<Vec<Modification<S>>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

impl EventPitcher<String> {
    // Warning: this clones extra_fields
    pub fn map_as_str(&self) -> EventPitcher<&str> {
        EventPitcher {
            id: self.id.as_str(),
            pitches: self.pitches,
            era: self.era,
            throws: self.throws,
            name: self.name.map_as_str(),
            temporary_modifications: self
                .temporary_modifications
                .as_ref()
                .map(|mods| mods.iter().map(|m| m.map_as_str()).collect()),
            extra_fields: self.extra_fields.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum EventPitcherVersions<S> {
    New(EventPitcher<S>),
    Old(MaybePlayer<S>),
}

impl EventPitcherVersions<String> {
    pub fn map_as_str(&self) -> EventPitcherVersions<&str> {
        match self {
            EventPitcherVersions::New(pitcher) => EventPitcherVersions::New(pitcher.map_as_str()),
            EventPitcherVersions::Old(pitcher) => EventPitcherVersions::Old(pitcher.map_as_str()),
        }
    }
}

impl<S> EventPitcherVersions<S> {
    pub fn name(self) -> MaybePlayer<S> {
        match self {
            EventPitcherVersions::Old(p) => p,
            EventPitcherVersions::New(p) => p.name,
        }
    }

    pub fn id(self) -> Option<S> {
        match self {
            EventPitcherVersions::New(p) => Some(p.id),
            EventPitcherVersions::Old(_) => None,
        }
    }
}

impl<'de, S> Deserialize<'de> for EventPitcherVersions<S>
where
    S: Deserialize<'de>,
    MaybePlayer<S>: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct Helper<S>(PhantomData<S>);

        impl<'de, S> Visitor<'de> for Helper<S>
        where
            S: Deserialize<'de>,
            MaybePlayer<S>: Deserialize<'de>,
        {
            type Value = EventPitcherVersions<S>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(formatter, "an event pitcher")
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventPitcherVersions::Old(MaybePlayer::deserialize(
                    UnitDeserializer::new(),
                )?))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventPitcherVersions::Old(MaybePlayer::deserialize(
                    StringDeserializer::new(v),
                )?))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventPitcherVersions::Old(MaybePlayer::deserialize(
                    StrDeserializer::new(v),
                )?))
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventPitcherVersions::Old(MaybePlayer::deserialize(
                    BorrowedStrDeserializer::new(v),
                )?))
            }

            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let event_pitcher = EventPitcher::deserialize(MapAccessDeserializer::new(map))?;
                Ok(EventPitcherVersions::New(event_pitcher))
            }
        }

        deserializer.deserialize_any(Helper(PhantomData))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum EventBatterVersions<S> {
    New(EventBatter<S>),
    Old(MaybePlayer<S>),
}

impl EventBatterVersions<String> {
    pub fn map_as_str(&self) -> EventBatterVersions<&str> {
        match self {
            EventBatterVersions::New(batter) => EventBatterVersions::New(batter.map_as_str()),
            EventBatterVersions::Old(batter) => {
                crate::game::EventBatterVersions::Old(batter.map_as_str())
            }
        }
    }
}

impl<S> EventBatterVersions<S> {
    pub fn name(self) -> MaybePlayer<S> {
        match self {
            EventBatterVersions::Old(p) => p,
            EventBatterVersions::New(p) => p.name,
        }
    }

    pub fn id(self) -> Option<S> {
        match self {
            EventBatterVersions::New(batter) => Some(batter.id),
            EventBatterVersions::Old(_) => None,
        }
    }
}

impl<'de, S> Deserialize<'de> for EventBatterVersions<S>
where
    S: Deserialize<'de>,
    MaybePlayer<S>: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct Helper<S>(PhantomData<S>);

        impl<'de, S> Visitor<'de> for Helper<S>
        where
            S: Deserialize<'de>,
            MaybePlayer<S>: Deserialize<'de>,
        {
            type Value = EventBatterVersions<S>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(formatter, "an event pitcher")
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventBatterVersions::Old(MaybePlayer::deserialize(
                    UnitDeserializer::new(),
                )?))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventBatterVersions::Old(MaybePlayer::deserialize(
                    StringDeserializer::new(v),
                )?))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventBatterVersions::Old(MaybePlayer::deserialize(
                    StrDeserializer::new(v),
                )?))
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EventBatterVersions::Old(MaybePlayer::deserialize(
                    BorrowedStrDeserializer::new(v),
                )?))
            }

            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let event_batter = EventBatter::deserialize(MapAccessDeserializer::new(map))?;
                Ok(EventBatterVersions::New(event_batter))
            }
        }

        deserializer.deserialize_any(Helper(PhantomData))
    }
}

/// mmolb currently has three possible values for the batter and on_deck fields:
/// - The name of a batter (used when there is a batter)
/// - An empty string (used when there is no batter during the game)
/// - null (used before the game)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaybePlayer<S> {
    Player(S),
    EmptyString,
    Null,
}
impl<T: Serialize> Serialize for MaybePlayer<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            MaybePlayer::Player(player) => player.serialize(serializer),
            MaybePlayer::EmptyString => "".serialize(serializer),
            MaybePlayer::Null => None::<T>.serialize(serializer),
        }
    }
}
impl<'de, S: Deserialize<'de>> Deserialize<'de> for MaybePlayer<S> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct Helper<S>(PhantomData<S>);
        impl<'de, S: Deserialize<'de>> Visitor<'de> for Helper<S> {
            type Value = MaybePlayer<S>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(formatter, "a player's name, an empty string or null")
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                if v.is_empty() {
                    Ok(MaybePlayer::EmptyString)
                } else {
                    Ok(MaybePlayer::Player(S::deserialize(
                        StringDeserializer::new(v),
                    )?))
                }
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                if v.is_empty() {
                    Ok(MaybePlayer::EmptyString)
                } else {
                    Ok(MaybePlayer::Player(S::deserialize(StrDeserializer::new(
                        v,
                    ))?))
                }
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                if v.is_empty() {
                    Ok(MaybePlayer::EmptyString)
                } else {
                    Ok(MaybePlayer::Player(S::deserialize(
                        BorrowedStrDeserializer::new(v),
                    )?))
                }
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(MaybePlayer::Null)
            }
        }

        deserializer.deserialize_any(Helper(PhantomData))
    }
}

impl<S> MaybePlayer<S> {
    pub fn player(self) -> Option<S> {
        match self {
            MaybePlayer::Player(player) => Some(player),
            MaybePlayer::EmptyString => None,
            MaybePlayer::Null => None,
        }
    }
}
impl MaybePlayer<String> {
    pub fn map_as_str(&self) -> MaybePlayer<&str> {
        match self {
            MaybePlayer::Player(player) => MaybePlayer::Player(player.as_str()),
            MaybePlayer::EmptyString => MaybePlayer::EmptyString,
            MaybePlayer::Null => MaybePlayer::Null,
        }
    }
}
impl<S: From<&'static str>> MaybePlayer<S> {
    pub fn unparse(self) -> Option<S> {
        match self {
            MaybePlayer::Player(player) => Some(player),
            MaybePlayer::EmptyString => Some(S::from("")),
            MaybePlayer::Null => None,
        }
    }
}

impl<S: PartialEq<&'static str>> From<Option<S>> for MaybePlayer<S> {
    fn from(value: Option<S>) -> Self {
        match value {
            Some(player) => {
                if player == "" {
                    MaybePlayer::EmptyString
                } else {
                    MaybePlayer::Player(player)
                }
            }
            None => MaybePlayer::Null,
        }
    }
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pitch {
    pub speed: f32,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub pitch_type: MaybeRecognizedResult<PitchType>,
    pub zone: u8,
}
impl Pitch {
    pub fn new(pitch_info: String, zone: u8) -> Self {
        let mut iter = pitch_info.split(" MPH ");
        let pitch_speed = iter.next().unwrap().parse().unwrap();
        let pitch_type = maybe_recognized_from_str(iter.next().unwrap());
        Self {
            speed: pitch_speed,
            pitch_type,
            zone,
        }
    }
    pub fn unparse(self) -> (String, u8) {
        let speed = format!("{:.1}", self.speed);
        // let speed = speed.strip_suffix(".0").unwrap_or(speed.as_str());
        let pitch_info = format!(
            "{speed} MPH {}",
            maybe_recognized_to_string(&self.pitch_type)
        );
        (pitch_info, self.zone)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PitcherEntry {
    #[serde(rename = "bf", deserialize_with = "bf_de")]
    pub batters_faced: u8,
    pub id: String,
}

fn bf_de<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let r = u8::deserialize(deserializer);
    if let Ok(n) = r {
        if n > 0 {
            tracing::warn!("Thought batters_faced is always 0")
        }
    }
    r
}

#[cfg(test)]
mod test {
    use std::path::Path;

    use tracing_test::traced_test;

    use crate::{
        utils::{assert_round_trip, no_tracing_errs},
        Game,
    };

    #[test]
    fn game_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let no_tracing_errs = no_tracing_errs();
        assert_round_trip::<Game>(Path::new("test_data/s2_d240_game.json"))?;

        drop(no_tracing_errs);
        Ok(())
    }

    #[test]
    #[traced_test]
    fn extra_fields() -> Result<(), Box<dyn std::error::Error>> {
        assert_round_trip::<Game>(Path::new("test_data/game_extra_fields.json"))?;

        assert!(!logs_contain("not recognized"));

        logs_assert(|lines: &[&str]| {
            match lines
                .iter()
                .filter(|line| line.contains("extra fields"))
                .count()
            {
                2 => Ok(()),
                n => Err(format!("Expected two extra fields, but found {}", n)),
            }
        });
        Ok(())
    }
}
