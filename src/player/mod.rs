use crate::enums::{
    AttributeCategory, EquipmentEffectPhase, ImplicitEquipmentEffectSource, PitchCategory,
    PitchType, Slot,
};
use crate::utils::PitchTypeFromAcronym;
use crate::utils::PositionOrSlotHelper;
use crate::utils::{
    extra_fields_deserialize, MaybeRecognizedHelper, SometimesMissingHelper, TimestampHelper,
};
use crate::{
    enums::{
        Attribute, Day, EquipmentEffectType, EquipmentRarity, EquipmentSlot, GameStat, Handedness,
        ItemName, ItemPrefix, ItemSuffix, Position, PositionType, SeasonStatus, SpecialItemType,
    },
    feed_event::FeedEvent,
    utils::{
        AddedLaterResult, MaybeRecognizedResult, PitchTypeAcronymHelper, RemovedLaterResult,
        StarHelper,
    },
    EmptyArrayOr,
};
use chrono::{DateTime, Utc};
use itertools::Either;
pub use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use std::collections::HashMap;
use strum::{Display, EnumIter, EnumString, IntoStaticStr};
use uuid::Uuid;

// Needed for skip_serializing_if
fn is_false(b: &bool) -> bool {
    !*b
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Player {
    // Cashews id
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    _id: Option<String>,

    // Removed in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "RemovedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub augments: RemovedLaterResult<u8>,
    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub applied_level_ups: AddedLaterResult<Vec<AppliedLevelUp>>,
    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub pending_level_ups: AddedLaterResult<Vec<PendingLevelUp>>,
    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub scheduled_level_ups: AddedLaterResult<Vec<ScheduledLevelUp>>, // TODO type

    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub last_season_level_grant_day: AddedLaterResult<u32>,

    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub augment_history: AddedLaterResult<Vec<AppliedAugment>>,

    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub base_attribute_bonuses: AddedLaterResult<Vec<AttributeBonus>>,

    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub food_buffs: AddedLaterResult<Vec<FoodBuff>>,

    // Added in s11 (I think)
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub priority: AddedLaterResult<f64>,

    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub bats: MaybeRecognizedResult<Handedness>,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub birthday: MaybeRecognizedResult<Day>,
    pub birthseason: u16,

    // Removed in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "RemovedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub durability: RemovedLaterResult<f64>,
    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub lesser_durability: AddedLaterResult<u32>,
    // Added in s11
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub greater_durability: AddedLaterResult<u32>,

    /// Not present on old, deleted players
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub equipment: AddedLaterResult<PlayerEquipmentMap>,

    /// Not present on old, deleted players. No longer present on s4 players
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub feed: AddedLaterResult<Vec<FeedEvent>>,
    pub first_name: String,
    pub last_name: String,
    pub home: String,

    pub greater_boon: BoonCollection,
    // In s11 there is both a greater_boon (singular) and greater_boons (plural)
    // field. I have elected not to try to merge them in deserialization, and
    // to leave that up to user code.
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub greater_boons: AddedLaterResult<Vec<Modification<String>>>,
    pub lesser_boon: BoonCollection,
    // See comment on `greater_boons`
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub lesser_boons: AddedLaterResult<Vec<Modification<String>>>,
    pub modifications: Vec<Modification<String>>,

    pub likes: String,
    pub dislikes: String,

    pub number: u8,

    // As a result of the s13 elections, some player versions were created
    // with Slots for positions
    #[serde_as(as = "MaybeRecognizedHelper<PositionOrSlotHelper>")]
    pub position: MaybeRecognizedResult<Either<Position, Slot>>,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub position_type: MaybeRecognizedResult<PositionType>,

    #[serde_as(as = "EmptyArrayOr<HashMap<_, HashMap<MaybeRecognizedHelper<_>, _>>>")]
    pub season_stats:
        EmptyArrayOr<HashMap<String, HashMap<MaybeRecognizedResult<SeasonStatus>, String>>>,
    #[serde_as(as = "HashMap<_, HashMap<MaybeRecognizedHelper<_>, _>>")]
    pub stats: HashMap<String, HashMap<MaybeRecognizedResult<GameStat>, i32>>,

    #[serde(rename = "TeamID")]
    pub team_id: Option<String>,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub throws: MaybeRecognizedResult<Handedness>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<Talk>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub attribute_stars:
        AddedLaterResult<HashMap<AttributeCategory, HashMap<Attribute, ComplexTalkStars>>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub base_attributes: AddedLaterResult<BaseAttributes>,

    // Added in s11, but isn't on all players. I think it's always `true` if
    // it's present
    #[serde(default, skip_serializing_if = "is_false")]
    pub legacy: bool,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err",
        rename = "XP"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub xp: AddedLaterResult<u32>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub level: AddedLaterResult<u32>,
    /// E.g. "IV"
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub suffix: AddedLaterResult<Option<String>>,
    /// This is less precise than BaseAttributes.pitch_selection
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub pitch_selection: AddedLaterResult<Vec<f64>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Vec<MaybeRecognizedHelper<PitchTypeAcronymHelper>>>")]
    pub pitch_types: AddedLaterResult<Vec<MaybeRecognizedResult<PitchType>>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(
        as = "SometimesMissingHelper<HashMap<MaybeRecognizedHelper<PitchTypeAcronymHelper>, _>>"
    )]
    pub pitch_type_bonuses: AddedLaterResult<HashMap<MaybeRecognizedResult<PitchType>, f64>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<HashMap<MaybeRecognizedHelper<_>, _>>")]
    pub pitch_category_bonuses:
        AddedLaterResult<HashMap<MaybeRecognizedResult<PitchCategory>, f64>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_recomp: Option<bool>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub friends: AddedLaterResult<Vec<String>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[serde_as]
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, IntoStaticStr, Display)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum LevelUpChoice {
    Attribute {
        id: Uuid,
        label: String,
        amount: f64,
        attribute: Attribute,
    },
    LesserBoon {
        id: Uuid,
        boon: Modification<String>,
        name: String,
        label: String,
        description: String,
    },
    GreaterBoon {
        id: Uuid,
        boon: Modification<String>,
        name: String,
        label: String,
        description: String,
    },
    PitchLearn {
        id: Uuid,
        label: String,
        #[serde_as(as = "PitchTypeFromAcronym")]
        pitch_type: PitchType,
    },
    PitchCategoryBonus {
        id: Uuid,
        label: String,
        category: PitchCategory,
        bonus: f64,
    },
    PitchReplace {
        id: Uuid,
        label: String,
        #[serde_as(as = "PitchTypeFromAcronym")]
        old_pitch: PitchType,
        #[serde_as(as = "PitchTypeFromAcronym")]
        new_pitch: PitchType,
    },
    PitchTypeBonus {
        id: Uuid,
        label: String,
        #[serde_as(as = "PitchTypeFromAcronym")]
        pitch_type: PitchType,
        bonus: f64,
    },
    PitchForget {
        id: Uuid,
        label: String,
        #[serde_as(as = "PitchTypeFromAcronym")]
        old_pitch: PitchType,
    },
}

#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
    EnumString,
    IntoStaticStr,
    Display,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
)]
#[serde(rename_all = "snake_case")]
pub enum AttributeBonusSource {
    GenerationPitching,
    GenerationBattingBaserunning,
    GenerationDefense,
    GenerationLuck,
    LevelUp,
    LegacyAttributeMigration,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AttributeBonus {
    pub amount: f64,
    pub source: AttributeBonusSource,
    pub attribute: Attribute,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FoodBuff {
    pub name: String,
    pub emoji: String,
    pub attribute: Attribute,
    #[serde_as(as = "TimestampHelper")]
    pub applied_at: DateTime<Utc>,
    pub instance_id: Uuid,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppliedAugment {
    pub amount: f64,
    pub attribute: Attribute,
    #[serde_as(as = "TimestampHelper")]
    pub timestamp: DateTime<Utc>,
    pub augment_name: String,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppliedLevelUp {
    pub id: Uuid,
    pub level: u32,
    pub choice: LevelUpChoice,
    #[serde_as(as = "TimestampHelper")]
    pub applied_at: DateTime<Utc>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScheduledLevelUp {
    // Often, but not always, a UUID
    pub id: String,
    pub level: u32,
    pub choice: LevelUpChoice,
    #[serde_as(as = "Option<TimestampHelper>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde_as(as = "Option<TimestampHelper>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied_at: Option<DateTime<Utc>>,
    #[serde_as(as = "Option<TimestampHelper>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_at: Option<DateTime<Utc>>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PendingLevelUp {
    // Often, but not always, a UUID
    pub id: String,
    pub level: u32,
    #[serde_as(as = "Option<TimestampHelper>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earned_at: Option<DateTime<Utc>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<LevelUpChoice>>,
}

/// A player's equipment field can be described by `HashMap<Result<EquipmentSlot, NotRecognized>, Option<PlayerEquipment>>`
///
/// This wrapper is accessed more like `HashMap<Result<EquipmentSlot, NotRecognized>, PlayerEquipment>`, and can be accessed through
/// an `EquipmentSlot` on its own as well as an `&Result<EquipmentSlot, MaybeRecognized>`.
///
/// ```
/// use std::collections::HashMap;
/// use mmolb_parsing::player::{PlayerEquipmentMap, PlayerEquipment};
/// use mmolb_parsing::enums::EquipmentSlot;
/// use mmolb_parsing::NotRecognized;
///  
/// let map = PlayerEquipmentMap::default();
/// map.get(EquipmentSlot::Head);
/// map.get(&Ok(EquipmentSlot::Head));
/// map.get(&Err(NotRecognized(serde_json::Value::String("New Slot".to_string()))));
///
/// let a: HashMap<Result<EquipmentSlot, NotRecognized>, PlayerEquipment> = map.clone().into();
/// let b: HashMap<Result<EquipmentSlot, NotRecognized>, Option<PlayerEquipment>> = map.clone().into();
/// ```
#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "PascalCase")]
pub struct PlayerEquipmentMap {
    #[serde(flatten)]
    #[serde_as(as = "HashMap<MaybeRecognizedHelper<_>, _>")]
    pub inner: HashMap<MaybeRecognizedResult<EquipmentSlot>, Option<PlayerEquipment>>,
}

impl PlayerEquipmentMap {
    pub fn get<T>(&self, index: T) -> Option<&PlayerEquipment>
    where
        Self: _GetHelper<T, Output = PlayerEquipment>,
    {
        self._get(index)
    }
    pub fn get_mut<T>(&mut self, index: T) -> Option<&mut PlayerEquipment>
    where
        Self: _GetHelper<T, Output = PlayerEquipment>,
    {
        self._get_mut(index)
    }
}

impl From<PlayerEquipmentMap> for HashMap<MaybeRecognizedResult<EquipmentSlot>, PlayerEquipment> {
    fn from(val: PlayerEquipmentMap) -> Self {
        val.inner
            .into_iter()
            .flat_map(|(slot, equipment)| equipment.map(|e| (slot, e)))
            .collect()
    }
}

impl From<PlayerEquipmentMap>
    for HashMap<MaybeRecognizedResult<EquipmentSlot>, Option<PlayerEquipment>>
{
    fn from(val: PlayerEquipmentMap) -> Self {
        val.inner
    }
}

impl From<PlayerEquipmentMap> for Vec<PlayerEquipment> {
    fn from(val: PlayerEquipmentMap) -> Self {
        val.inner.into_values().flatten().collect()
    }
}

pub trait _GetHelper<Index> {
    type Output;
    fn _get(&self, index: Index) -> Option<&Self::Output>;
    fn _get_mut(&mut self, index: Index) -> Option<&mut Self::Output>;
}

impl _GetHelper<EquipmentSlot> for PlayerEquipmentMap {
    type Output = PlayerEquipment;
    fn _get(&self, index: EquipmentSlot) -> Option<&Self::Output> {
        self.inner.get(&Ok(index)).and_then(Option::as_ref)
    }
    fn _get_mut(&mut self, index: EquipmentSlot) -> Option<&mut Self::Output> {
        self.inner.get_mut(&Ok(index)).and_then(Option::as_mut)
    }
}

impl _GetHelper<&MaybeRecognizedResult<EquipmentSlot>> for PlayerEquipmentMap {
    type Output = PlayerEquipment;

    fn _get(&self, index: &MaybeRecognizedResult<EquipmentSlot>) -> Option<&Self::Output> {
        self.inner.get(index).and_then(Option::as_ref)
    }
    fn _get_mut(
        &mut self,
        index: &MaybeRecognizedResult<EquipmentSlot>,
    ) -> Option<&mut Self::Output> {
        self.inner.get_mut(index).and_then(Option::as_mut)
    }
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct PlayerEquipment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde_as(as = "Option<Vec<MaybeRecognizedHelper<_>>>")]
    pub effects: Option<Vec<MaybeRecognizedResult<EquipmentEffect>>>,
    // Used for corrupted modifiers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde_as(as = "Option<_>")]
    pub implicit: Option<ImplicitEquipmentEffect>,
    pub emoji: String,
    /// Removed in the current version of the API
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "RemovedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<MaybeRecognizedHelper<_>>")]
    pub slot: RemovedLaterResult<MaybeRecognizedResult<EquipmentSlot>>,
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub name: MaybeRecognizedResult<ItemName>,

    #[serde(rename = "Type")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special_type: Option<SpecialItemType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rare_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<u8>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub durability: AddedLaterResult<u32>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub prefix_position_type: AddedLaterResult<PositionType>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub specialized: AddedLaterResult<bool>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub corrupted: AddedLaterResult<bool>,

    /// Only exists on deleted player's equipment. Was replaced with the "prefixes" field once multi-prefix items
    /// were added.
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "RemovedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Option<MaybeRecognizedHelper<_>>>")]
    pub prefix: RemovedLaterResult<Option<MaybeRecognizedResult<ItemPrefix>>>,

    /// Only exists on deleted player's equipment. Was replaced with the "suffixes" field once multi-suffix items
    /// were added.
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "RemovedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Option<MaybeRecognizedHelper<_>>>")]
    pub suffix: RemovedLaterResult<Option<MaybeRecognizedResult<ItemSuffix>>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Vec<MaybeRecognizedHelper<_>>>")]
    pub suffixes: AddedLaterResult<Vec<MaybeRecognizedResult<ItemSuffix>>>,
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Vec<MaybeRecognizedHelper<_>>>")]
    pub prefixes: AddedLaterResult<Vec<MaybeRecognizedResult<ItemPrefix>>>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<MaybeRecognizedHelper<_>>")]
    pub rarity: AddedLaterResult<MaybeRecognizedResult<EquipmentRarity>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct EquipmentEffect {
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub attribute: MaybeRecognizedResult<Attribute>,
    #[serde(rename = "Type")]
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub effect_type: MaybeRecognizedResult<EquipmentEffectType>,
    pub value: f64,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub tier: AddedLaterResult<u32>,

    // Only exists when effect_type is ZoneConditionalMultiplier
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde_as(as = "Option<MaybeRecognizedHelper<_>>")]
    pub phase: Option<MaybeRecognizedResult<EquipmentEffectPhase>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ImplicitEquipmentEffect {
    #[serde_as(as = "MaybeRecognizedHelper<_>")]
    pub source: MaybeRecognizedResult<ImplicitEquipmentEffectSource>,

    #[serde_as(as = "Vec<MaybeRecognizedHelper<_>>")]
    pub effects: Vec<MaybeRecognizedResult<EquipmentEffect>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Modification<S> {
    pub emoji: S,
    pub name: S,
    pub description: S,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

impl<S: AsRef<str>> Modification<S> {
    // WARNING: This clones extra_fields
    pub fn map_as_str(&self) -> Modification<&str> {
        Modification {
            emoji: self.emoji.as_ref(),
            name: self.emoji.as_ref(),
            description: self.emoji.as_ref(),
            extra_fields: self.extra_fields.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Talk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batting: Option<TalkCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitching: Option<TalkCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense: Option<TalkCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baserunning: Option<TalkCategory>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TalkCategory {
    pub quote: String,

    // Reflection players' talk entries have a null day
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<Option<MaybeRecognizedHelper<_>>>")]
    pub day: AddedLaterResult<Option<MaybeRecognizedResult<Day>>>,

    // Reflection players' talk entries have a null season
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub season: AddedLaterResult<Option<u8>>,
    pub stars: HashMap<Attribute, TalkStars>,

    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<HashMap<_, _>>")]
    pub attributes: AddedLaterResult<HashMap<Attribute, f64>>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum TalkStars {
    Complex(ComplexTalkStars),
    Intermediate {
        display: String,
        regular: u8,
        shiny: u8,
        stars: u8,
        total: f64,
    },
    Simple(#[serde_as(as = "StarHelper")] u8),
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComplexTalkStars {
    #[serde(
        default = "SometimesMissingHelper::default_result",
        skip_serializing_if = "AddedLaterResult::is_err"
    )]
    #[serde_as(as = "SometimesMissingHelper<_>")]
    pub attribute: AddedLaterResult<Attribute>,
    pub display: String,
    pub regular: u8,
    pub shiny: u8,
    pub stars: u8,
    pub total: f64,
    pub base_display: String,
    pub base_regular: u8,
    pub base_shiny: u8,
    pub base_stars: u8,
    pub base_total: f64,
}

/// In season 10, Lesser and Greater boons moved from Option<Modification> to Option<Vec<Modification>>
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(untagged)]
pub enum BoonCollection {
    /// Null
    #[default]
    None,
    Single(Modification<String>),
    Many(Vec<Modification<String>>),
}

impl BoonCollection {
    pub fn iter(&'_ self) -> BoonCollectionRefIterator<'_> {
        match self {
            BoonCollection::None => BoonCollectionRefIterator::None(std::iter::empty()),
            BoonCollection::Single(modification) => {
                BoonCollectionRefIterator::Single(std::iter::once(modification))
            }
            BoonCollection::Many(modifications) => {
                BoonCollectionRefIterator::Many(modifications.iter())
            }
        }
    }

    pub fn iter_mut(&'_ mut self) -> BoonCollectionMutIterator<'_> {
        match self {
            BoonCollection::None => BoonCollectionMutIterator::None(std::iter::empty()),
            BoonCollection::Single(modification) => {
                BoonCollectionMutIterator::Single(std::iter::once(modification))
            }
            BoonCollection::Many(modifications) => {
                BoonCollectionMutIterator::Many(modifications.iter_mut())
            }
        }
    }

    pub fn len(&self) -> usize {
        match self {
            BoonCollection::None => 0,
            BoonCollection::Single(_modification) => 1,
            BoonCollection::Many(modifications) => modifications.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            BoonCollection::None => true,
            BoonCollection::Single(..) => false,
            BoonCollection::Many(modifications) => modifications.is_empty(),
        }
    }
}

pub enum BoonCollectionIterator {
    None(std::iter::Empty<Modification<String>>),
    Single(std::iter::Once<Modification<String>>),
    Many(std::vec::IntoIter<Modification<String>>),
}

impl Iterator for BoonCollectionIterator {
    type Item = Modification<String>;
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            BoonCollectionIterator::None(empty) => empty.next(),
            BoonCollectionIterator::Single(once) => once.next(),
            BoonCollectionIterator::Many(many) => many.next(),
        }
    }
}

pub enum BoonCollectionRefIterator<'a> {
    None(std::iter::Empty<&'a Modification<String>>),
    Single(std::iter::Once<&'a Modification<String>>),
    Many(core::slice::Iter<'a, Modification<String>>),
}

impl<'a> Iterator for BoonCollectionRefIterator<'a> {
    type Item = &'a Modification<String>;
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            BoonCollectionRefIterator::None(empty) => empty.next(),
            BoonCollectionRefIterator::Single(once) => once.next(),
            BoonCollectionRefIterator::Many(many) => many.next(),
        }
    }
}

pub enum BoonCollectionMutIterator<'a> {
    None(std::iter::Empty<&'a mut Modification<String>>),
    Single(std::iter::Once<&'a mut Modification<String>>),
    Many(core::slice::IterMut<'a, Modification<String>>),
}

impl<'a> Iterator for BoonCollectionMutIterator<'a> {
    type Item = &'a mut Modification<String>;
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            BoonCollectionMutIterator::None(empty) => empty.next(),
            BoonCollectionMutIterator::Single(once) => once.next(),
            BoonCollectionMutIterator::Many(many) => many.next(),
        }
    }
}

impl IntoIterator for BoonCollection {
    type Item = Modification<String>;
    type IntoIter = BoonCollectionIterator;
    fn into_iter(self) -> Self::IntoIter {
        match self {
            BoonCollection::None => BoonCollectionIterator::None(std::iter::empty()),
            BoonCollection::Single(modification) => {
                BoonCollectionIterator::Single(std::iter::once(modification))
            }
            BoonCollection::Many(modifications) => {
                BoonCollectionIterator::Many(modifications.into_iter())
            }
        }
    }
}

impl<'a> IntoIterator for &'a BoonCollection {
    type Item = &'a Modification<String>;
    type IntoIter = BoonCollectionRefIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut BoonCollection {
    type Item = &'a mut Modification<String>;
    type IntoIter = BoonCollectionMutIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct BaseAttributes {
    #[serde(flatten)]
    pub attributes: HashMap<Attribute, f64>,
    #[serde_as(as = "Vec<MaybeRecognizedHelper<PitchTypeAcronymHelper>>")]
    pub pitch_types: Vec<MaybeRecognizedResult<PitchType>>,
    pub pitch_selection: Vec<f64>,
}

#[cfg(test)]
mod test {
    use crate::{
        player::Player,
        utils::{assert_round_trip, no_tracing_errs},
    };
    use std::path::Path;

    #[test]
    fn player_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let no_tracing_errs = no_tracing_errs();

        assert_round_trip::<Player>(Path::new("test_data/player.json"))?;

        drop(no_tracing_errs);
        Ok(())
    }
}
