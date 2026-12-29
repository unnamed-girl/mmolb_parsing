use super::shared::{
    augment_event, augmented_roster_group, bulk_immunized, emoji, emoji_team_eof,
    emoji_team_eof_maybe_no_space, feed_event_consumption_contest_specific, feed_event_contained,
    feed_event_delivery_discarded, feed_event_door_prize, feed_event_equipped_door_prize,
    feed_event_party, feed_event_wither, named_greater_swap, parse_until_period_eof,
    player_eclipsed, player_positions_swapped, player_reborn_with_lesser_durability,
    player_reborn_with_new_purpose, player_reflected, player_retired, player_trained,
    players_election_swapped, purified, restyle, team_election_purified, training,
    verify_player_name, verify_team_name, Error, IResult,
};
use crate::enums::{PositionType, Slot};
use crate::feed_event::{AttributeChange, GreaterAugment};
use crate::nom_parsing::parse::end_game_tokens_to_team_s18;
use crate::nom_parsing::shared::{
    active_slot, falling_star, feed_event_effloresce, feed_event_efflorescence_growth, grow,
    parse_until_exclamation_point_eof, player_moved, player_relegated,
};
use crate::nom_parsing::shared::{
    election_applied_level_ups, feed_event_resumed_processing, player_greater_augment_mod,
    players_became_friends,
};
use crate::parsed_event::{EmojiPlayer, EmojiTeam};
use crate::{
    enums::{FeedEventType, ModificationType},
    feed_event::{FeedEvent, FeedEventParseError},
    game_time::{Breakpoints, Timestamp},
    nom_parsing::shared::{
        emojiless_item, feed_delivery, parse_terminated, sentence_eof, try_from_word,
    },
    team_feed::ParsedTeamFeedEventText,
};
use nom::bytes::complete::take_while;
use nom::combinator::{eof, verify};
use nom::multi::{many1, separated_list1};
use nom::{
    branch::alt,
    bytes::complete::tag,
    character::complete::{i16, u32, u8},
    combinator::{cond, fail, opt},
    error::context,
    sequence::{delimited, preceded, separated_pair, terminated},
    Finish, Parser,
};

trait TeamFeedEventParser<'output>:
    Parser<&'output str, Output = ParsedTeamFeedEventText<&'output str>, Error = Error<'output>>
{
}
impl<
        'output,
        T: Parser<
            &'output str,
            Output = ParsedTeamFeedEventText<&'output str>,
            Error = Error<'output>,
        >,
    > TeamFeedEventParser<'output> for T
{
}

pub fn parse_team_feed_event(event: &FeedEvent) -> ParsedTeamFeedEventText<&str> {
    let event_type = match &event.event_type {
        Ok(event_type) => event_type,
        Err(e) => {
            let error = FeedEventParseError::EventTypeNotRecognized(e.clone());
            return ParsedTeamFeedEventText::ParseError {
                error,
                text: &event.text,
            };
        }
    };

    let result = match event_type {
        FeedEventType::Game => game(event).parse(&event.text),
        FeedEventType::Augment => augment(event).parse(&event.text),
        FeedEventType::Release => release(event).parse(&event.text),
        FeedEventType::Season => season(event).parse(event.text.as_str()),
        FeedEventType::Lottery => lottery().parse(event.text.as_str()),
        FeedEventType::Maintenance => maintenance().parse(event.text.as_str()),
        FeedEventType::Roster => roster().parse(event.text.as_str()),
        FeedEventType::Election => election().parse(event.text.as_str()),
        FeedEventType::Boon => boon().parse(event.text.as_str()),
        FeedEventType::Retirement => retirement().parse(event.text.as_str()),
        FeedEventType::Rebirth => rebirth().parse(event.text.as_str()),
        FeedEventType::Modification => modification().parse(event.text.as_str()),
    };
    match result.finish() {
        Ok(("", output)) => output,
        Ok((leftover, _)) => {
            tracing::error!(
                "{event_type} feed event parsed had leftover: {leftover} from {}",
                &event.text
            );
            let error = FeedEventParseError::FailedParsingText {
                event_type: *event_type,
                text: event.text.clone(),
            };
            ParsedTeamFeedEventText::ParseError {
                error,
                text: &event.text,
            }
        }
        Err(e) => {
            let error = FeedEventParseError::FailedParsingText {
                event_type: *event_type,
                text: event.text.clone(),
            };
            tracing::error!("Parse error: {e:?}");
            ParsedTeamFeedEventText::ParseError {
                error,
                text: &event.text,
            }
        }
    }
}

fn game(event: &FeedEvent) -> impl TeamFeedEventParser<'_> {
    context(
        "Game Feed Event",
        alt((
            alt((
                game_result(),
                feed_event_door_prize.map(|prize| ParsedTeamFeedEventText::DoorPrize { prize }),
                feed_event_delivery_discarded
                    .map(|item| ParsedTeamFeedEventText::DeliveryDiscarded { item }),
                feed_event_equipped_door_prize
                    .map(|prize| ParsedTeamFeedEventText::DoorPrize { prize }),
                feed_delivery("Delivery")
                    .map(|delivery| ParsedTeamFeedEventText::Delivery { delivery }),
                feed_delivery("Shipment")
                    .map(|delivery| ParsedTeamFeedEventText::Shipment { delivery }),
                feed_delivery("Special Delivery")
                    .map(|delivery| ParsedTeamFeedEventText::SpecialDelivery { delivery }),
                feed_delivery("the Consumption Contest").map(|delivery| {
                    ParsedTeamFeedEventText::ConsumptionContestToPlayer { delivery }
                }),
                photo_contest(),
                falling_star(event).map(|(player_name, outcome)| {
                    ParsedTeamFeedEventText::FallingStarOutcome {
                        player_name,
                        outcome,
                    }
                }),
                feed_event_party.map(|party| ParsedTeamFeedEventText::Party { party }),
                prosperous(),
                old_retirement(true),
                feed_event_wither
                    .map(|player_name| ParsedTeamFeedEventText::CorruptedByWither { player_name }),
                feed_event_contained.map(|(contained_player_name, container_player_name)| {
                    ParsedTeamFeedEventText::PlayerContained {
                        contained_player_name,
                        container_player_name,
                    }
                }),
                feed_event_efflorescence_growth.map(|(player_name, growths)| {
                    ParsedTeamFeedEventText::PlayerGrewInEfflorescence {
                        player_name,
                        growths,
                    }
                }),
                feed_event_effloresce
                    .map(|player_name| ParsedTeamFeedEventText::PlayerEffloresce { player_name }),
                claimed_lineal_belt(event.season),
                lost_lineal_belt,
                feed_event_consumption_contest_specific.map(|(tied, team, earned_coins, item)| {
                    ParsedTeamFeedEventText::ConsumptionContestToTeam {
                        tied,
                        team,
                        earned_coins,
                        item,
                    }
                }),
                simulacrum_payout.map(|(team, earned_coins)| {
                    ParsedTeamFeedEventText::SimulacrumPayout { team, earned_coins }
                }),
            )),
            alt((
                gilded_umpires_payout.map(|(team, earned_coins)| {
                    ParsedTeamFeedEventText::GildedUmpiresPayout { team, earned_coins }
                }),
                end_game_earnings("🪙")
                    .map(|(team, tokens)| ParsedTeamFeedEventText::EndGameIncome { team, tokens }),
                players_became_friends.map(|player_names| {
                    ParsedTeamFeedEventText::PlayersBecameFriends { player_names }
                }),
                end_game_earnings("🏵️")
                    .map(|(team, pollen)| ParsedTeamFeedEventText::EndGamePollen { team, pollen }),
                separated_list1(tag(" "), end_game_tokens_to_team_s18)
                    .map(ParsedTeamFeedEventText::SourcedEndGameIncome),
                fail(),
            )),
        )),
    )
}

fn augment(event: &FeedEvent) -> impl TeamFeedEventParser<'_> {
    context(
        "Augment Feed Event",
        alt((
            attribute_gain(),
            modification_augment(),
            enchantment_s1a(),
            enchantment_s1b(),
            enchantment_s2(),
            enchantment_compensatory(),
            multiple_attribute_equal(event),
            recompose(event),
            take_the_mound(),
            take_the_plate(),
            swap_places(),
            purified.map(|(player_name, outcome)| ParsedTeamFeedEventText::Purified {
                player_name,
                outcome,
            }),
            player_positions_swapped
                .map(|swap| ParsedTeamFeedEventText::PlayerPositionsSwapped { swap }),
            grow.map(|grow| ParsedTeamFeedEventText::PlayerGrow { grow }),
            restyle.map(|(old_name, new_name)| ParsedTeamFeedEventText::Restyle {
                old_name,
                new_name,
            }),
            augment_event.map(
                |(player_name, amount, attribute, a_previous_augment_faded)| {
                    ParsedTeamFeedEventText::Augment {
                        player_name,
                        amount,
                        attribute,
                        a_previous_augment_faded,
                    }
                },
            ),
            fail(),
        )),
    )
}

fn game_result<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, away_team) = parse_terminated(" vs. ")
            .and_then(emoji_team_eof_maybe_no_space)
            .parse(input)?;
        let (input, home_team) = parse_terminated(" - FINAL ")
            .and_then(emoji_team_eof)
            .parse(input)?;
        let (input, away_score) = u8.parse(input)?;
        let (input, _) = tag("-").parse(input)?;
        let (input, home_score) = u8.parse(input)?;

        Ok((
            input,
            ParsedTeamFeedEventText::GameResult {
                home_team,
                away_team,
                home_score,
                away_score,
            },
        ))
    }
}

fn photo_contest<'output>() -> impl TeamFeedEventParser<'output> {
    alt((photo_contest_without_name(), photo_contest_with_name()))
}

fn photo_contest_without_name<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, _) = tag("Earned ").parse(input)?;
        let (input, earned_coins) = u32.parse(input)?;
        let (input, _) = tag(" 🪙 in the Photo Contest.").parse(input)?;

        Ok((
            input,
            ParsedTeamFeedEventText::PhotoContest {
                player: None,
                earned_coins,
            },
        ))
    }
}

fn photo_contest_with_name<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, emoji) = emoji.parse(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, name) = parse_terminated(" won ").parse(input)?;
        let (input, earned_coins) = u32.parse(input)?;
        let (input, _) = tag(" 🪙 in a Photo Contest.").parse(input)?;

        let player = Some(EmojiPlayer { emoji, name });
        Ok((
            input,
            ParsedTeamFeedEventText::PhotoContest {
                player,
                earned_coins,
            },
        ))
    }
}

fn prosperous<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, team_emoji_str) = parse_terminated(" are Prosperous! They ").parse(input)?;
        let (_, team) = emoji_team_eof.parse(team_emoji_str)?;
        let (input, _) = alt((tag("earned "), tag("earn "))).parse(input)?;
        let (input, income) = u32.parse(input)?;
        let (input, _) = tag(" 🪙.").parse(input)?;

        Ok((input, ParsedTeamFeedEventText::Prosperous { team, income }))
    }
}

fn release<'output>(_event: &'output FeedEvent) -> impl TeamFeedEventParser<'output> {
    context(
        "Release Feed Event",
        alt((
            preceded(tag("Released by the "), sentence_eof(verify_team_name))
                .map(|team| ParsedTeamFeedEventText::Released { team }),
        )),
    )
}

fn season<'output>(_event: &'output FeedEvent) -> impl TeamFeedEventParser<'output> {
    context("Season Feed Event", alt((old_retirement(false),)))
}

fn lottery<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Lottery Feed Event",
        alt((donated_to_lottery(), won_lottery())),
    )
}

fn donated_to_lottery<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, _) = tag("The ")(input)?;
        let (input, team_name) = parse_terminated(" donated ")(input)?;
        let (input, amount) = u32.parse(input)?;
        let (input, _) = tag(" 🪙 to the ")(input)?;
        let (input, league_name) = parse_terminated(" Lottery.")(input)?;

        Ok((
            input,
            ParsedTeamFeedEventText::DonatedToLottery {
                team_name,
                amount,
                league_name,
            },
        ))
    }
}

fn won_lottery<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        let (input, _) = tag("Won ")(input)?;
        let (input, amount) = u32.parse(input)?;
        let (input, _) = tag(" 🪙 from the ")(input)?;
        let (input, league_name) = parse_terminated(" Lottery!")(input)?;

        Ok((
            input,
            ParsedTeamFeedEventText::WonLottery {
                amount,
                league_name,
            },
        ))
    }
}

fn maintenance<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Maintenance Feed Event",
        alt((
            tag("The team's name was reset in accordance with site policy.")
                .map(|_| ParsedTeamFeedEventText::NameChanged),
        )),
    )
}

fn roster<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Roster Feed Event",
        alt((
            player_moved.map(
                |(team_emoji, player_name)| ParsedTeamFeedEventText::PlayerMoved {
                    team_emoji,
                    player_name,
                },
            ),
            player_relegated
                .map(|player_name| ParsedTeamFeedEventText::PlayerRelegated { player_name }),
        )),
    )
}

fn election<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Election Feed Event",
        alt((
            callup,
            greater_augment,
            players_election_swapped
                .map(|(players, slot)| ParsedTeamFeedEventText::PlayersSwapped { players, slot }),
            team_election_purified.map(|(team, num_players_purified)| {
                ParsedTeamFeedEventText::PlayersPurified {
                    team,
                    num_players_purified,
                }
            }),
            election_applied_level_ups.map(|(player_name, num_level_ups)| {
                ParsedTeamFeedEventText::ElectionAppliedLevelUps {
                    player_name,
                    num_level_ups,
                }
            }),
            bulk_immunized.map(
                |(team, num_players)| ParsedTeamFeedEventText::BulkImmunized { team, num_players },
            ),
            player_reflected.map(|(new_name, old_name, replacement_name)| {
                ParsedTeamFeedEventText::PlayerReflected {
                    new_name,
                    old_name,
                    replacement_name,
                }
            }),
            golden_player_emerged.map(|(position_type, player_name, player_level)| {
                ParsedTeamFeedEventText::GoldenPlayerEmerged {
                    position_type,
                    player_name,
                    player_level,
                }
            }),
            golden_player_replacement_failed.map(|(position_type, team)| {
                ParsedTeamFeedEventText::GoldenPlayerReplacementFailed {
                    position_type,
                    team,
                }
            }),
            feed_event_resumed_processing.map(|(replaced_player_name, replacement_player_name)| {
                ParsedTeamFeedEventText::ResumedHolidayProcessingReplacement {
                    replaced_player_name,
                    replacement_player_name,
                }
            }),
            player_greater_augment_mod.map(|(player_name, modification, augment_name)| {
                ParsedTeamFeedEventText::GainedModificationFromGreaterAugment {
                    player_name,
                    modification,
                    augment_name,
                }
            }),
            player_trained.map(|(player_name, bench_slot)| {
                ParsedTeamFeedEventText::PlayerTrained {
                    player_name,
                    bench_slot,
                }
            }),
            manager_replaced,
            named_greater_swap("Sweet Relief")
                .map(|player_names| ParsedTeamFeedEventText::SweetRelief { player_names }),
            named_greater_swap("Defensive Shift")
                .map(|player_names| ParsedTeamFeedEventText::DefensiveShift { player_names }),
            named_greater_swap("Going Home")
                .map(|player_names| ParsedTeamFeedEventText::GoingHome { player_names }),
            named_greater_swap("Close Call")
                .map(|player_names| ParsedTeamFeedEventText::CloseCall { player_names }),
        )),
    )
}

fn callup_terminus_with_slot(input: &str) -> IResult<'_, &str, (&str, Slot)> {
    let (input, team_name_with_space) = parse_terminated(" in the ").parse(input)?;
    let (input, slot) = active_slot.parse(input)?;
    let (input, _) = tag(" slot.").parse(input)?;

    Ok((input, (team_name_with_space, slot)))
}

fn callup(input: &str) -> IResult<'_, &str, ParsedTeamFeedEventText<&str>> {
    // First, look ahead for an easier-to-parse version of the team name
    // `input` is intentionally second here, and yes that is weird
    // Oh and to add to the weird, I'm including the leading space so it can
    // be more conveniently used as a tag in the next step
    let (rest, input) = parse_terminated(" joined the").parse(input)?;
    // TODO How to make sure this matches the `slot` from later?
    let (rest, (lesser_team_name_with_space, _terminus_slot)) = alt((
        // Order matters here
        callup_terminus_with_slot
            .map(|(team_name_with_space, slot)| (team_name_with_space, Some(slot))),
        parse_until_period_eof.map(|team_name_with_space| (team_name_with_space, None)),
    ))
    .parse(rest)?;
    let lesser_team_name = &lesser_team_name_with_space[1..];

    let (input, lesser_team_emoji) = parse_terminated(lesser_team_name_with_space).parse(input)?;
    let (input, _) = tag(" ").parse(input)?;
    let (input, lesser_league_slot) = active_slot.parse(input)?;
    let (input, _) = tag(" ").parse(input)?;
    let (input, promoted_player_name) =
        parse_terminated(" was called up to replace ").parse(input)?;
    let (input, (greater_team_emoji_name, greater_league_slot)) = alt((
        parse_terminated(" C ").map(|n| (n, Slot::Catcher)),
        parse_terminated(" 1B ").map(|n| (n, Slot::FirstBaseman)),
        parse_terminated(" 2B ").map(|n| (n, Slot::SecondBaseman)),
        parse_terminated(" 3B ").map(|n| (n, Slot::ThirdBaseman)),
        parse_terminated(" SS ").map(|n| (n, Slot::ShortStop)),
        parse_terminated(" LF ").map(|n| (n, Slot::LeftField)),
        parse_terminated(" CF ").map(|n| (n, Slot::CenterField)),
        parse_terminated(" RF ").map(|n| (n, Slot::RightField)),
        parse_terminated(" SP1 ").map(|n| (n, Slot::StartingPitcher(1))),
        parse_terminated(" SP2 ").map(|n| (n, Slot::StartingPitcher(2))),
        parse_terminated(" SP3 ").map(|n| (n, Slot::StartingPitcher(3))),
        parse_terminated(" SP4 ").map(|n| (n, Slot::StartingPitcher(4))),
        parse_terminated(" SP5 ").map(|n| (n, Slot::StartingPitcher(5))),
        parse_terminated(" RP1 ").map(|n| (n, Slot::ReliefPitcher(1))),
        parse_terminated(" RP2 ").map(|n| (n, Slot::ReliefPitcher(2))),
        parse_terminated(" RP3 ").map(|n| (n, Slot::ReliefPitcher(3))),
        parse_terminated(" CL ").map(|n| (n, Slot::Closer)),
        parse_terminated(" DH ").map(|n| (n, Slot::DesignatedHitter)),
    ))
    .parse(input)?;
    let (_, greater_league_team) = emoji_team_eof.parse(greater_team_emoji_name)?;

    // At this point, `input` should only contain "{player_name}. {player_name}".
    // That's hard to parse, but luckily we can just do character counting math
    // (and then verify the result)
    // It's safe to treat the string as a byte sequence here, since the name
    // should be the same number of bytes in both instances
    let name_length = input.len() / 2 - 1;
    let demoted_player_name = &input[..name_length];

    // Now that we (think we) know the name, actually parse it to make sure
    // everything is as we expect
    let (input, _) = tag(demoted_player_name).parse(input)?;
    let (input, _) = tag(". ").parse(input)?;
    let (input, _) = tag(demoted_player_name).parse(input)?;
    let (_, _) = eof.parse(input)?;

    // The weird way we did parsing means that `rest` is the right thing to return here
    Ok((
        rest,
        ParsedTeamFeedEventText::Callup {
            lesser_league_team: EmojiTeam {
                emoji: lesser_team_emoji,
                name: lesser_team_name,
            },
            greater_league_team,
            lesser_league_slot,
            greater_league_slot,
            promoted_player_name,
            demoted_player_name,
        },
    ))
}

fn greater_augment(input: &str) -> IResult<'_, &str, ParsedTeamFeedEventText<&str>> {
    // I wouldn't trust a single word to delimit generic team names, but I'm willing
    // to do it on this event that should only appear for greater league teams.
    let (input, team_emoji_name_str) = parse_terminated(" selected ").parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name_str)?;

    let (input, greater_augment) = alt((
        tag("Start Small, improving their Starting Pitchers.").map(|_| GreaterAugment::StartSmall),
        tag("Headliners, improving the three Batters at the top of their Lineup.")
            .map(|_| GreaterAugment::Headliners),
        tag("Reinforced Plating, granting their Players +10 to all Defense Attributes.")
            .map(|_| GreaterAugment::Plating),
        tag("TODO Insert the lucky delivery text here").map(|_| GreaterAugment::LuckyDelivery),
        tag("Restore Backup: Roster to call up Corrupted Bench Players.")
            .map(|_| GreaterAugment::RestoreBackupRoster),
        tag("Restore Backup: Pitching to swap Corrupted Bench Pitchers into the rotation.")
            .map(|_| GreaterAugment::RestoreBackupPitching),
        tag("Restore Backup: Batting to swap Corrupted Bench Batters into the lineup.")
            .map(|_| GreaterAugment::RestoreBackupBatting),
        tag("Restore Backup: Null Batter to Reflect their strongest Batter.")
            .map(|_| GreaterAugment::RestoreBackupNullBatter),
        training.map(GreaterAugment::Training),
        augmented_roster_group("Infield").map(GreaterAugment::AugmentedInfield),
        augmented_roster_group("Relief").map(GreaterAugment::AugmentedRelief),
        augmented_roster_group("Start").map(GreaterAugment::AugmentedStart),
        augmented_roster_group("Outfield").map(GreaterAugment::AugmentedOutfield),
    ))
    .parse(input)?;

    Ok((
        input,
        ParsedTeamFeedEventText::GreaterAugment {
            team,
            greater_augment,
        },
    ))
}

fn attribute_gain<'output>() -> impl TeamFeedEventParser<'output> {
    many1(
        (
            preceded(opt(tag(" ")), parse_terminated(" gained +")),
            i16,
            delimited(tag(" "), try_from_word, tag(".")),
        )
            .map(|(player_name, amount, attribute)| AttributeChange {
                player_name,
                amount,
                attribute,
            }),
    )
    .map(|changes| ParsedTeamFeedEventText::AttributeChanges { changes })
}

fn multiple_attribute_equal(event: &FeedEvent) -> impl TeamFeedEventParser<'_> {
    |input| {
        if event.after(Breakpoints::Season3) {
            (
                delimited(tag("Batters' "), try_from_word, tag(" was set to their ")),
                terminated(try_from_word, tag(". Lineup:")),
                separated_list1(
                    tag(","),
                    (
                        delimited(tag(" "), u8, tag(". ")),
                        terminated(try_from_word, tag(" ")),
                        take_while(|c| c != ',').and_then(verify_player_name),
                    )
                        .map(|(_, slot, name)| (Some(slot), name)),
                ),
            )
                .map(|(changing_attribute, value_attribute, players)| {
                    ParsedTeamFeedEventText::MassAttributeEquals {
                        players,
                        changing_attribute,
                        value_attribute,
                    }
                })
                .parse(input)
        } else {
            let f = |input| {
                if event.after(Breakpoints::S1AttributeEqualChange) {
                    (
                        parse_terminated("'s "),
                        try_from_word,
                        delimited(
                            tag(" became equal to their current base "),
                            try_from_word,
                            tag("."),
                        ),
                    )
                        .parse(input)
                } else {
                    (
                        parse_terminated("'s "),
                        try_from_word,
                        delimited(tag(" became equal to their base "), try_from_word, tag(".")),
                    )
                        .parse(input)
                }
            };

            verify(
                separated_list1(tag(" "), f).map(|players| {
                    let (_, changing_attribute, value_attribute) =
                        players.first().expect("separated_list1 is never empty");
                    (*changing_attribute, *value_attribute, players)
                }),
                |(changing_attribute, value_attribute, players)| {
                    players.iter().all(|(_, changing, value)| {
                        changing == changing_attribute && value == value_attribute
                    })
                },
            )
            .map(|(changing_attribute, value_attribute, players)| {
                ParsedTeamFeedEventText::MassAttributeEquals {
                    players: players
                        .into_iter()
                        .map(|(player, _, _)| (None, player))
                        .collect(),
                    changing_attribute,
                    value_attribute,
                }
            })
            .parse(input)
        }
    }
}

fn recompose<'output>(event: &'output FeedEvent) -> impl TeamFeedEventParser<'output> {
    |input: &'output str| {
        if event.timestamp > Timestamp::Season3RecomposeChange.timestamp() {
            (
                parse_terminated(" was Recomposed into "),
                sentence_eof(verify_player_name),
            )
                .map(|(original, new)| ParsedTeamFeedEventText::Recomposed {
                    previous: original,
                    new,
                })
                .parse(input)
        } else {
            (
                parse_terminated(" was Recomposed using "),
                sentence_eof(verify_player_name),
            )
                .map(|(original, new)| ParsedTeamFeedEventText::Recomposed {
                    previous: original,
                    new,
                })
                .parse(input)
        }
    }
}

fn enchantment_s1a<'output>() -> impl TeamFeedEventParser<'output> {
    (
        parse_terminated("'s "),
        emojiless_item,
        preceded(tag(" was enchanted with +"), u8),
        delimited(tag(" to "), try_from_word, tag(".")),
    )
        .map(
            |(team_name, item, amount, attribute)| ParsedTeamFeedEventText::Enchantment {
                team_name,
                item,
                amount,
                attribute,
                enchant_two: None,
                compensatory: false,
            },
        )
}

fn enchantment_s1b<'output>() -> impl TeamFeedEventParser<'output> {
    (
        preceded(
            tag("The Item Enchantment was a success! "),
            parse_terminated("'s "),
        ),
        emojiless_item,
        delimited(tag(" gained a +"), u8, tag(" ")),
        terminated(try_from_word, tag(" bonus.")),
    )
        .map(
            |(team_name, item, amount, attribute)| ParsedTeamFeedEventText::Enchantment {
                team_name,
                item,
                amount,
                attribute,
                enchant_two: None,
                compensatory: false,
            },
        )
}

fn enchantment_s2<'output>() -> impl TeamFeedEventParser<'output> {
    (
        preceded(
            tag("The Item Enchantment was a success! "),
            parse_terminated("'s "),
        ),
        emojiless_item,
        preceded(
            (tag(" was enchanted with "), opt(tag("a ")), tag("+")),
            separated_pair(u8, tag(" "), try_from_word),
        ),
        delimited(
            tag(" and +"),
            separated_pair(u8, tag(" "), try_from_word),
            tag("."),
        ),
    )
        .map(|(team_name, item, (amount, attribute), enchant_two)| {
            ParsedTeamFeedEventText::Enchantment {
                team_name,
                item,
                amount,
                attribute,
                enchant_two: Some(enchant_two),
                compensatory: false,
            }
        })
}

fn enchantment_compensatory<'output>() -> impl TeamFeedEventParser<'output> {
    (
        preceded(
            tag("The Compensatory Enchantment was a success! "),
            parse_terminated("'s "),
        ),
        emojiless_item,
        alt((
            (
                preceded(
                    (tag(" was enchanted with "), opt(tag("a ")), tag("+")),
                    separated_pair(u8, tag(" "), try_from_word),
                ),
                delimited(
                    tag(" and +"),
                    separated_pair(u8, tag(" "), try_from_word),
                    tag("."),
                ),
            )
                .map(|((amount, attribute), second)| (amount, attribute, Some(second))),
            (delimited(
                tag(" gained a +"),
                separated_pair(u8, tag(" "), try_from_word),
                tag(" bonus."),
            )
            .map(|(amount, attribute)| (amount, attribute, None))),
        )),
    )
        .map(|(team_name, item, (amount, attribute, enchant_two))| {
            ParsedTeamFeedEventText::Enchantment {
                team_name,
                item,
                amount,
                attribute,
                enchant_two,
                compensatory: true,
            }
        })
}

fn take_the_mound<'output>() -> impl TeamFeedEventParser<'output> {
    (
        parse_terminated(" was moved to the mound. "),
        parse_terminated(" was sent to the lineup."),
    )
        .map(
            |(to_mound_team, to_lineup_team)| ParsedTeamFeedEventText::TakeTheMound {
                to_mound_team,
                to_lineup_team,
            },
        )
}

fn take_the_plate<'output>() -> impl TeamFeedEventParser<'output> {
    (
        parse_terminated(" was sent to the plate. "),
        parse_terminated(" was pulled from the lineup."),
    )
        .map(
            |(to_plate_team, from_lineup_team)| ParsedTeamFeedEventText::TakeThePlate {
                to_plate_team,
                from_lineup_team,
            },
        )
}

fn swap_places<'output>() -> impl TeamFeedEventParser<'output> {
    sentence_eof((
        parse_terminated(" swapped places with "),
        verify_player_name,
    ))
    .map(|(team_one, team_two)| ParsedTeamFeedEventText::SwapPlaces { team_one, team_two })
}

fn modification_augment<'output>() -> impl TeamFeedEventParser<'output> {
    |input| {
        if let Ok((input, team_name)) = (parse_terminated(" lost the ")).parse(input) {
            let (_, team_name) = verify_team_name(team_name)?;
            let (input, lost_modification) = parse_terminated(" Modification. ")
                .map(ModificationType::new)
                .parse(input)?;
            let (input, _) = (tag(team_name), tag(" gained the ")).parse(input)?;
            let (input, modification) = parse_terminated(" Modification.")
                .map(ModificationType::new)
                .parse(input)?;
            Ok((
                input,
                ParsedTeamFeedEventText::Modification {
                    team_name,
                    modification,
                    lost_modification: Some(lost_modification),
                },
            ))
        } else {
            let (input, (team_name, modification)) = (
                parse_terminated(" gained the "),
                parse_terminated(" Modification.").map(ModificationType::new),
            )
                .parse(input)?;

            Ok((
                input,
                ParsedTeamFeedEventText::Modification {
                    team_name,
                    modification,
                    lost_modification: None,
                },
            ))
        }
    }
}

fn old_retirement<'output>(emoji: bool) -> impl TeamFeedEventParser<'output> {
    (
        preceded(
            cond(emoji, tag("😇 ")),
            parse_terminated(" retired from MMOLB!").and_then(verify_player_name),
        ),
        opt(preceded(
            tag(" "),
            parse_terminated(" was called up to take their place.").and_then(verify_player_name),
        )),
    )
        .map(|(original, new)| ParsedTeamFeedEventText::OldRetirement {
            previous: original,
            new,
        })
}

fn claimed_lineal_belt(
    season: u8,
) -> impl Fn(&str) -> IResult<'_, &str, ParsedTeamFeedEventText<&str>> {
    move |input| {
        let (input, team_emoji_name) = if season < 10 {
            parse_terminated(" claimed the Lineal Belt from ").parse(input)?
        } else {
            parse_terminated(" claimed the ➰ Lineal Belt from ").parse(input)?
        };
        let (_, team) = emoji_team_eof.parse(team_emoji_name)?;

        let (input, old_belt_holder_team_emoji_name) =
            parse_until_exclamation_point_eof.parse(input)?;
        let (_, old_belt_holder_team) = emoji_team_eof.parse(old_belt_holder_team_emoji_name)?;

        Ok((
            input,
            ParsedTeamFeedEventText::ClaimedLinealBelt {
                team,
                old_belt_holder_team,
            },
        ))
    }
}

fn lost_lineal_belt(input: &str) -> IResult<'_, &str, ParsedTeamFeedEventText<&str>> {
    let (input, team_emoji_name) = alt((
        parse_terminated(" lost the Lineal Belt to "),
        // Emoji was added later
        parse_terminated(" lost the ➰ Lineal Belt to "),
    ))
    .parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name)?;

    let (input, new_belt_holder_team_emoji_name) = parse_until_period_eof.parse(input)?;
    let (_, new_belt_holder_team) = emoji_team_eof.parse(new_belt_holder_team_emoji_name)?;

    Ok((
        input,
        ParsedTeamFeedEventText::LostLinealBelt {
            team,
            new_belt_holder_team,
        },
    ))
}

pub(super) fn simulacrum_payout(input: &str) -> IResult<'_, &str, (EmojiTeam<&str>, u32)> {
    let (input, team_emoji_name) = parse_terminated(" earned ").parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name)?;

    let (input, num_level_ups) = u32.parse(input)?;
    let (input, _) = tag(" 🪙 from Simulacrum.").parse(input)?;
    Ok((input, (team, num_level_ups)))
}

pub(super) fn gilded_umpires_payout(input: &str) -> IResult<'_, &str, (EmojiTeam<&str>, u32)> {
    let (input, team_emoji_name) = parse_terminated(" earned ").parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name)?;

    let (input, num_level_ups) = u32.parse(input)?;
    let (input, _) = tag(" 🪙 from the Gilded Umpires.").parse(input)?;
    Ok((input, (team, num_level_ups)))
}

pub(super) fn golden_player_replacement_failed(
    input: &str,
) -> IResult<'_, &str, (PositionType, EmojiTeam<&str>)> {
    let (input, team_emoji_name) =
        parse_terminated(" failed to generate a replacement for Golden ").parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name)?;
    let (input, position_type) = parse_position_type.parse(input)?;
    let (input, _) = tag(".").parse(input)?;
    Ok((input, (position_type, team)))
}

pub(super) fn manager_replaced(input: &str) -> IResult<'_, &str, ParsedTeamFeedEventText<&str>> {
    let (input, team_emoji_name) = parse_terminated(" Manager ").parse(input)?;
    let (_, team) = emoji_team_eof.parse(team_emoji_name)?;
    let (input, outgoing_manager_name) =
        parse_terminated(" was fired and replaced by ").parse(input)?;
    let (input, replacement_manager_name) = parse_until_period_eof.parse(input)?;

    Ok((
        input,
        ParsedTeamFeedEventText::ManagerReplaced {
            team,
            outgoing_manager_name,
            replacement_manager_name,
        },
    ))
}

pub(super) fn end_game_earnings(
    earnings_emoji: &str,
) -> impl Parser<&str, Output = (EmojiTeam<&str>, u32), Error = Error<'_>> {
    move |input| {
        let (input, team_emoji_name) = parse_terminated(" earned ").parse(input)?;
        let (_, team) = emoji_team_eof.parse(team_emoji_name)?;
        let (input, earned_tokens) = u32.parse(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, _) = tag(earnings_emoji).parse(input)?;
        let (input, _) = tag(".").parse(input)?;
        Ok((input, (team, earned_tokens)))
    }
}

pub(super) fn parse_position_type(input: &str) -> IResult<'_, &str, PositionType> {
    alt((
        tag("Pitcher").map(|_| PositionType::Pitcher),
        tag("Batter").map(|_| PositionType::Batter),
    ))
    .parse(input)
}

pub(super) fn golden_player_emerged(input: &str) -> IResult<'_, &str, (PositionType, &str, u32)> {
    let (input, player_name) = parse_terminated(" emerged as a Level ").parse(input)?;
    let (input, player_level) = u32.parse(input)?;
    let (input, _) = tag(" Golden ").parse(input)?;
    let (input, position_type) = parse_position_type.parse(input)?;
    let (input, _) = tag(".").parse(input)?;
    Ok((input, (position_type, player_name, player_level)))
}

fn boon<'output>() -> impl TeamFeedEventParser<'output> {
    context("Boon Feed Event", alt((fail(),)))
}

fn retirement<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Retirement Feed Event",
        alt((
            player_retired
                .map(|player_name| ParsedTeamFeedEventText::NewRetirement { player_name }),
            fail(),
        )),
    )
}

fn rebirth<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Rebirth Feed Event",
        alt((
            player_reborn_with_new_purpose.map(|(player_name, new_purpose)| {
                ParsedTeamFeedEventText::PlayerRebornWithNewPurpose {
                    player_name,
                    new_purpose,
                }
            }),
            player_reborn_with_lesser_durability.map(|(player_name, durability)| {
                ParsedTeamFeedEventText::PlayerRebornWithLesserDurability {
                    player_name,
                    durability,
                }
            }),
            fail(),
        )),
    )
}

fn modification<'output>() -> impl TeamFeedEventParser<'output> {
    context(
        "Modification Feed Event",
        alt((
            player_eclipsed.map(|player| ParsedTeamFeedEventText::PlayerEclipsed { player }),
            fail(),
        )),
    )
}
