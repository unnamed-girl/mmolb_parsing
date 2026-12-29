use std::fmt::Display;

use serde::{Deserialize, Serialize};
use serde_with::serde_as;

use crate::enums::{BenchSlot, Day, DurabilityType, Slot};
use crate::feed_event::PlayerGreaterAugment;
use crate::parsed_event::{EmojiPlayer, EmojiTeam, GrowAttributeChange, Item};
use crate::{
    enums::{Attribute, FeedEventType, ModificationType},
    feed_event::{
        EmojilessItem, FeedDelivery, FeedEvent, FeedEventDoorPrize, FeedEventParseError,
        FeedEventParty, FeedFallingStarOutcome, Grow, PositionSwap, PurifiedOutcome,
    },
    game_time::{Breakpoints, Timestamp},
    utils::extra_fields_deserialize,
};

pub use crate::nom_parsing::parse_player_feed_event::parse_player_feed_event;

#[serde_as]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayerFeed {
    pub feed: Vec<FeedEvent>,

    #[serde(flatten, deserialize_with = "extra_fields_deserialize")]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum ParsedPlayerFeedEventText<S> {
    ParseError {
        error: FeedEventParseError,
        text: S,
    },
    Delivery {
        delivery: FeedDelivery<S>,
    },
    Shipment {
        delivery: FeedDelivery<S>,
    },
    SpecialDelivery {
        delivery: FeedDelivery<S>,
    },
    DoorPrize {
        prize: FeedEventDoorPrize<S>,
    },
    AttributeChanges {
        player_name: S,
        amount: i16,
        attribute: Attribute,
    },
    AttributeEquals {
        player_name: S,
        changing_attribute: Attribute,
        value_attribute: Attribute,
    },

    TakeTheMound {
        to_mound_player: S,
        to_lineup_player: S,
    },
    TakeThePlate {
        to_plate_player: S,
        from_lineup_player: S,
    },
    SwapPlaces {
        player_one: S,
        player_two: S,
    },

    Enchantment {
        player_name: S,
        item: EmojilessItem,
        amount: u8,
        attribute: Attribute,
        enchant_two: Option<(u8, Attribute)>,
        compensatory: bool,
    },

    FallingStarOutcome {
        player_name: S,
        outcome: FeedFallingStarOutcome,
    },
    Recomposed {
        previous: S,
        new: S,
    },
    Released {
        team: S,
    },
    // This type of retirement has a replacement player
    OldRetirement {
        previous: S,
        new: Option<S>,
    },
    Modification {
        player_name: S,
        lost_modification: Option<ModificationType>,
        modification: ModificationType,
    },
    SeasonalDurabilityLoss {
        player_name: S,
        // None means this event was from before durability types were split,
        // or if the Prolific boon is reintroduced post-s11 it may indicate that
        // the player resisted the durability loss (check `durability_lost`)
        durability_type: Option<DurabilityType>,
        // None means that the Prolific boon resisted the durability loss
        durability_lost: Option<u32>,
        season: u32,
    },
    CorruptedByWither {
        player_name: S,
    },
    Purified {
        player_name: S,
        outcome: PurifiedOutcome,
    },
    Party {
        party: FeedEventParty<S>,
    },
    PlayerContained {
        contained_player_name: S,
        container_player_name: S,
    },
    PlayerGrewInEfflorescence {
        player_name: S,
        growths: [GrowAttributeChange; 2],
    },
    PlayerEffloresce {
        player_name: S,
    },
    PlayerPositionsSwapped {
        swap: PositionSwap<S>,
    },
    PlayerGrow {
        grow: Grow<S>,
    },
    PlayerRenamed {
        previous_name: S,
        new_name: S,
    },
    GreaterAugment {
        player_name: S,
        greater_augment: PlayerGreaterAugment,
    },
    // This is for players who incorrectly received a GreaterAugment and then later
    // had it retracted
    RetractedGreaterAugment {
        player_name: S,
        greater_augment: PlayerGreaterAugment,
    },
    // This is the counterpoint of RetractedGreaterAugment. It's the players who were
    // supposed to have received the original GreaterAugment but didn't get it until
    // later
    RetroactiveGreaterAugment {
        player_name: S,
        greater_augment: PlayerGreaterAugment,
    },
    PlayerRelegated {
        player_name: S,
    },
    PlayerMoved {
        team_emoji: S,
        player_name: S,
    },
    Restyle {
        old_name: S,
        new_name: S,
    },
    // This only happens for s10-and-later augments
    Augment {
        player_name: S,
        attribute: Attribute,
        amount: u32,
        a_previous_augment_faded: bool,
    },
    BoonRecombobulated {
        player_name: S,
        old_mod: ModificationType,
        new_mod: ModificationType,
    },
    PlayersSwapped {
        players: [S; 2],
        slot: Slot,
    },
    ConsumptionContestDelivery {
        delivery: FeedDelivery<S>,
    },
    ConsumptionContestToTeam {
        /// `None` indicates no tie. `Some` indicates a tie with the score being
        /// the contained value.
        ///
        /// As of this writing the score is always equal to earned_coins, but
        /// I've been through too many economy rebalances to assume that will
        /// always be the case.
        tied: Option<u32 /* score */>,
        team: EmojiTeam<S>,
        earned_coins: Option<u32>,
        item: Option<Item<S>>,
        // TODO Delete this commented-out field if it's not necessary
        // discarded: Option<Item<S>>,
    },
    PlayerReflected {
        new_name: S,
        old_name: S,
        replacement_name: S,
    },
    ElectionAppliedLevelUps {
        player_name: S,
        num_level_ups: u32,
    },
    LesserBoon {
        player_name: S,
        boon_emoji: S,
        boon: ModificationType,
    },
    ResumedHolidayProcessingReplacement {
        replaced_player_name: S,
        replacement_player_name: S,
    },
    GainedModificationFromGreaterAugment {
        player_name: S,
        modification: ModificationType,
        augment_name: S,
    },
    PlayersBecameFriends {
        player_names: [S; 2],
    },
    PlayerTrained {
        player_name: S,
        bench_slot: BenchSlot,
    },
    NewRetirement {
        player_name: S,
    },
    SweetRelief {
        player_names: [S; 2],
    },
    DefensiveShift {
        player_names: [S; 2],
    },
    GoingHome {
        player_names: [S; 2],
    },
    CloseCall {
        player_names: [S; 2],
    },
    PlayerRebornWithNewPurpose {
        player_name: S,
        new_purpose: [Attribute; 3],
    },
    PlayerRebornWithLesserDurability {
        player_name: S,
        durability: i32,
    },
    PlayerWonHomeRunChallenge {
        player_name: S,
    },
    PlayerEclipsed {
        player: EmojiPlayer<S>,
    },
}

impl<S: Display> ParsedPlayerFeedEventText<S> {
    pub fn unparse(&self, event: &FeedEvent) -> String {
        match self {
            ParsedPlayerFeedEventText::ParseError { error: _, text } => text.to_string(),
            ParsedPlayerFeedEventText::Delivery { delivery } => delivery.unparse(event, "Delivery"),
            ParsedPlayerFeedEventText::SpecialDelivery { delivery } => delivery.unparse(event, "Special Delivery"),
            ParsedPlayerFeedEventText::Shipment { delivery } => delivery.unparse(event, "Shipment"),
            ParsedPlayerFeedEventText::DoorPrize { prize } => prize.to_string(),
            ParsedPlayerFeedEventText::FallingStarOutcome { player_name, outcome } => {
                outcome.unparse(event, player_name)
            }
            ParsedPlayerFeedEventText::AttributeChanges { player_name, amount, attribute } => format!("{player_name} gained +{amount} {attribute}."),
            ParsedPlayerFeedEventText::AttributeEquals { player_name, changing_attribute, value_attribute } => {
                        if Breakpoints::Season3.after(event.season as u32, event.day.as_ref().copied().ok(), None) {
                            format!("{}'s {} was set to their {}.", player_name, changing_attribute, value_attribute)
                        } else if Breakpoints::S1AttributeEqualChange.after(event.season as u32, event.day.as_ref().copied().ok(), None) {
                            format!("{}'s {} became equal to their current base {}.", player_name, changing_attribute, value_attribute)
                        } else {
                            format!("{}'s {} was set to their {}.", player_name, changing_attribute, value_attribute)
                        }
                    },
            ParsedPlayerFeedEventText::Recomposed { previous, new } => {
                        if event.timestamp > Timestamp::Season3RecomposeChange.timestamp() {
                            format!("{previous} was Recomposed into {new}.")
                        } else {
                            format!("{previous} was Recomposed using {new}.")
                        }
                    },
            ParsedPlayerFeedEventText::TakeTheMound { to_mound_player, to_lineup_player } => format!("{to_mound_player} was moved to the mound. {to_lineup_player} was sent to the lineup."),
            ParsedPlayerFeedEventText::TakeThePlate { to_plate_player, from_lineup_player } => format!("{to_plate_player} was sent to the plate. {from_lineup_player} was pulled from the lineup."),
            ParsedPlayerFeedEventText::SwapPlaces { player_one, player_two } => format!("{player_one} swapped places with {player_two}."),
            ParsedPlayerFeedEventText::Enchantment { player_name, item, amount, attribute, enchant_two, compensatory } => {
                        if event.before(Breakpoints::Season1EnchantmentChange) {
                            if enchant_two.is_some() {
                                tracing::error!("Season 1 enchantment had two enchants");
                            }
                            if *compensatory {
                                tracing::error!("Season 1 enchantment was compensatory")
                            }
                            format!("{player_name}'s {item} was enchanted with +{amount} to {attribute}.")
                        } else if event.before(Breakpoints::season(2)) {
                            if enchant_two.is_some() {
                                tracing::error!("Season 1 enchantment had two enchants");
                            }
                            if *compensatory {
                                tracing::error!("Season 1 enchantment was compensatory")
                            }
                            format!("The Item Enchantment was a success! {player_name}'s {item} gained a +{amount} {attribute} bonus.")
                        } else {
                            let enchant_type = compensatory.then_some("Compensatory").unwrap_or("Item");
                            match enchant_two {
                                Some((amount_two, attribute_two)) => format!("The {enchant_type} Enchantment was a success! {player_name}'s {item} was enchanted with +{amount} {attribute} and +{amount_two} {attribute_two}."),
                                None =>  format!("The {enchant_type} Enchantment was a success! {player_name}'s {item} gained a +{amount} {attribute} bonus.")
                            }
                        }
                    },
            ParsedPlayerFeedEventText::Released { team } => format!("Released by the {team}."),
            ParsedPlayerFeedEventText::Modification { player_name, lost_modification, modification } => {
                match lost_modification {
                    Some(lost_modification) => format!("{player_name} lost the {lost_modification} Modification. {player_name} gained the {modification} Modification."),
                    None => format!("{player_name} gained the {modification} Modification.")
                }
            },
            ParsedPlayerFeedEventText::OldRetirement { previous, new } => {
                let new = new.as_ref().map(|new| format!(" {new} was called up to take their place.")).unwrap_or_default();
                let emoji = (matches!(event.event_type, Ok(FeedEventType::Game))).then_some("😇 ").unwrap_or_default();
                format!("{emoji}{previous} retired from MMOLB!{new}")
            }
            ParsedPlayerFeedEventText::SeasonalDurabilityLoss { player_name, durability_type, durability_lost, season } => {
                let durability_str = match durability_type {
                    None if durability_lost.is_none() => "Durability",
                    None => "durability",
                    Some(DurabilityType::Lesser) if event.season < 13 => "LesserDurability in the Lesser League",
                    Some(DurabilityType::Lesser) => "Lesser Durability in the Lesser League",
                    Some(DurabilityType::Greater) if event.season < 13 => "GreaterDurability in the Greater League",
                    Some(DurabilityType::Greater) => "Greater Durability in the Greater League",
                };
                let durability_why = if event.season < 14 && event.day == Ok(Day::Preseason) {
                    "for playing in Season"
                } else {
                    "for being on the roster in Season"
                };
                if let Some(durability_lost) = durability_lost {
                    format!("{player_name} lost {durability_lost} {durability_str} {durability_why} {season}.")
                } else {
                    format!("{player_name}'s Prolific Greater Boon resisted {durability_str} loss for Season {season}.")
                }
            }
            ParsedPlayerFeedEventText::CorruptedByWither { player_name } => {
                format!("{player_name} was Corrupted by the 🥀 Wither.")
            }
            ParsedPlayerFeedEventText::Purified { player_name, outcome } => {
                outcome.unparse(player_name)
            }
            ParsedPlayerFeedEventText::Party { party } => {
                format!("{party}")
            }
            ParsedPlayerFeedEventText::PlayerContained { contained_player_name, container_player_name } => {
                // TODO Dedup with player feed
                format!(
                    "{contained_player_name} was contained by {container_player_name} during the \
                    🥀 Wither.",
                )
            }
            ParsedPlayerFeedEventText::PlayerGrewInEfflorescence { player_name, growths: [grow_1, grow_2] } => {
                format!("{player_name} grew in the 🌹 Efflorescence: {grow_1}, {grow_2}.")
            }
            ParsedPlayerFeedEventText::PlayerEffloresce { player_name} => {
                format!("{player_name} is Efflorescing and sheds their Corruption!")
            }
            ParsedPlayerFeedEventText::PlayerPositionsSwapped { swap } => {
                format!("{swap}")
            }
            ParsedPlayerFeedEventText::PlayerGrow { grow } => {
                format!("{grow}")
            }
            ParsedPlayerFeedEventText::PlayerRenamed { previous_name, new_name } => {
                format!("{previous_name} was renamed to {new_name}.")
            }
            ParsedPlayerFeedEventText::GreaterAugment { player_name, greater_augment } => {
                match greater_augment {
                    PlayerGreaterAugment::Headliners { attribute } => format!("{player_name} gained +75 {attribute}."),
                    PlayerGreaterAugment::StartSmall { attribute } => format!("{player_name} gained +50 {attribute}."),
                    PlayerGreaterAugment::Plating => format!("{player_name} gained +10 to all Defense Attributes."),
                    PlayerGreaterAugment::LuckyDelivery => format!("{player_name} gained +10 to all Defense Attributes."),
                }
            }
            ParsedPlayerFeedEventText::RetractedGreaterAugment { player_name, greater_augment } => {
                match greater_augment {
                    PlayerGreaterAugment::Headliners { attribute } => format!("{player_name} lost 0.75 from {attribute}."),
                    PlayerGreaterAugment::StartSmall { attribute } => format!("{player_name} lost 0.5 from {attribute}."),
                    PlayerGreaterAugment::Plating => format!("{player_name} lost 0.1 from all Defense Attributes."),
                    PlayerGreaterAugment::LuckyDelivery => format!("{player_name} lost 0.1 from all Defense Attributes."),
                }
            }
            ParsedPlayerFeedEventText::RetroactiveGreaterAugment { player_name, greater_augment } => {
                match greater_augment {
                    PlayerGreaterAugment::Headliners { attribute } => format!("{player_name} gained +0.75 to {attribute}."),
                    PlayerGreaterAugment::StartSmall { attribute } => format!("{player_name} gained +0.5 to {attribute}."),
                    PlayerGreaterAugment::Plating => format!("{player_name} gained +0.1 to all Defense Attributes."),
                    PlayerGreaterAugment::LuckyDelivery => format!("{player_name} gained +0.1 to all Defense Attributes."),
                }
            }
            ParsedPlayerFeedEventText::PlayerRelegated { player_name } => {
                format!("🧳 {player_name} was relegated to the Even Lesser League.")
            },
            ParsedPlayerFeedEventText::PlayerMoved { team_emoji, player_name } => {
                format!("{team_emoji} {player_name} was moved to the Bench.")
            },
            ParsedPlayerFeedEventText::Restyle { old_name, new_name } => {
                format!("{old_name} visited the Restylist Salon and emerged as {new_name} with fresh tastes.")
            }
            ParsedPlayerFeedEventText::Augment { player_name, amount, attribute, a_previous_augment_faded} => {
                let faded = if *a_previous_augment_faded { " A previous augment faded away." } else { "" };
                format!("{player_name} was Augmented with +{amount} {attribute}.{faded}")
            }
            ParsedPlayerFeedEventText::BoonRecombobulated { player_name, old_mod, new_mod} => {
                format!("{player_name} used the Boon Recombobulator. {old_mod} was swapped for {new_mod}.")
            }
            ParsedPlayerFeedEventText::PlayersSwapped { players: [player_one, player_two], slot } => {
                format!("{player_one} swapped with {player_two} in {slot}.")
            },
            ParsedPlayerFeedEventText::ConsumptionContestDelivery { delivery } => delivery.unparse(event, "the Consumption Contest"),
            ParsedPlayerFeedEventText::ConsumptionContestToTeam { team, earned_coins, item, tied } => {
                let and_item = item.as_ref().map_or_else(
                    String::new,
                    |i| format!(" and a {}", i),
                );

                if let Some(earned_coins) = earned_coins {
                    if let Some(score) = tied {
                        format!("{team} tied the Consumption Contest with {score} and received 🪙 {earned_coins}{and_item}.")
                    } else {
                        format!("{team} received 🪙 {earned_coins}{and_item} from a Consumption Contest.")
                    }
                } else if let Some(item) = item {
                    format!("{team} win a {item} from the Consumption Contest.")
                } else {
                    panic!("ConsumptionContestToTeam needs either earned coins or an item");
                }
            },
            ParsedPlayerFeedEventText::PlayerReflected { new_name, old_name, replacement_name } => {
                format!("{new_name} was Reflected from {old_name} to replace {replacement_name}.")
            },
            ParsedPlayerFeedEventText::ElectionAppliedLevelUps { player_name, num_level_ups } => {
                format!("{player_name} applied {num_level_ups} pending level up(s).")
            },
            ParsedPlayerFeedEventText::LesserBoon { player_name, boon_emoji, boon } => {
                format!("{player_name} was granted the {boon_emoji} {boon} Lesser Boon.")
            },
            ParsedPlayerFeedEventText::ResumedHolidayProcessingReplacement { replaced_player_name, replacement_player_name } => {
                format!("Resumed Holiday processing: {replaced_player_name} was replaced by {replacement_player_name}.")
            },
            ParsedPlayerFeedEventText::GainedModificationFromGreaterAugment { player_name, modification, augment_name } => {
                format!("{player_name} gained {modification} via {augment_name}.")
            },
            ParsedPlayerFeedEventText::PlayersBecameFriends { player_names: [player1, player2] } => {
                format!("{player1} became Friends with {player2}.")
            },
            ParsedPlayerFeedEventText::PlayerTrained { player_name, bench_slot } => {
                format!("{player_name} was rerolled and trained to Level 30 for {}.", match bench_slot {
                    BenchSlot::Batter(n) => format!("Bench Batter #{n}"),
                    BenchSlot::Pitcher(n) => format!("Bench Pitcher #{n}"),
                })
            },
            ParsedPlayerFeedEventText::NewRetirement { player_name } => {
                format!("{player_name} retired from MMOLB!")
            },
            ParsedPlayerFeedEventText::SweetRelief { player_names: [player1, player2] } => {
                format!("{player1} swapped with {player2} via Sweet Relief.")
            },
            ParsedPlayerFeedEventText::DefensiveShift { player_names: [player1, player2] } => {
                format!("{player1} swapped with {player2} via Defensive Shift.")
            },
            ParsedPlayerFeedEventText::GoingHome { player_names: [player1, player2] } => {
                format!("{player1} swapped with {player2} via Going Home.")
            },
            ParsedPlayerFeedEventText::CloseCall { player_names: [player1, player2] } => {
                format!("{player1} swapped with {player2} via Close Call.")
            },
            ParsedPlayerFeedEventText::PlayerRebornWithNewPurpose { player_name, new_purpose } => {
                let [attr1, attr2, attr3] = new_purpose;
                format!("{player_name} died and was Reborn with a new purpose: {attr1}, {attr2}, and {attr3}.")
            }
            ParsedPlayerFeedEventText::PlayerRebornWithLesserDurability { player_name, durability } => {
                format!("{player_name} was Reborn with {durability} Lesser Durability.")
            }
            ParsedPlayerFeedEventText::PlayerWonHomeRunChallenge { player_name } => {
                format!("{player_name} was infused with celestial energy for winning the Home Run Challenge!")
            }
            ParsedPlayerFeedEventText::PlayerEclipsed { player } => {
                format!("{player} was ⚫ Eclipsed!")
            }
        }
    }
}
