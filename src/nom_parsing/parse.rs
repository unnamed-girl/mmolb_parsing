use super::{
    shared::{
        all_consuming_sentence_and, base_steal_sentence, bold, destination, emoji_team_eof,
        exclamation, fair_ball_type_verb_name, fielders_eof, fly_ball_type_verb_name,
        now_batting_stats, ordinal_suffix, out, parse_and, parse_terminated, placed_player_eof,
        score_update, scores_and_advances, scores_sentence, sentence, sentence_eof,
    },
    ParsingContext,
};
use crate::nom_parsing::shared::{
    assassination, double_trouble, efflorescences, either_team_emoji, failed_ejection_tail,
    parse_until_exclamation_point_eof, parse_until_period_eof, side_team, swept_away,
    temporary_corruption, verify_player_name, verify_team_name, wither, wither_eruption, Error,
    IResult,
};
use crate::parsed_event::{
    AugmentedWeather, BasicPitcherSwap, ContainResult, EndGameIncomeSource, LeagueEndGameIncome,
    PartyDurabilityLoss, PlacedPlayer, TeamEndGameIncome, WitherResult,
};
use crate::{enums::Place, nom_parsing::shared::try_all_consuming_splits_char};
use crate::{enums::PollenCount, nom_parsing::shared::try_all_consuming_splits_str};
use crate::{
    enums::{EventType, GameOverMessage, HomeAway, MoundVisitType, NowBattingStats},
    game::Event,
    game_time::Breakpoints,
    nom_parsing::shared::{
        aurora, cheer, delivery, ejection, team_emoji, try_from_word, try_from_words_m_n, MyParser,
    },
    parsed_event::{
        EmojiTeam, FallingStarOutcome, FieldingAttempt, GameEventParseError, KnownBug,
        StartOfInningPitcher,
    },
    ParsedEventMessage,
};
use crate::{
    enums::{FoodName, TopBottom},
    nom_parsing::shared::{
        door_prizes, either_team_emoji_player_eof, emoji, emoji_food, hit_by_pitch_text, item,
        strike_out_text, successful_ejection_tail,
    },
    parsed_event::{EmojiPlayer, WeatherConsumptionEvents},
};
use nom::bytes::take_while;
use nom::combinator::map_res;
use nom::{
    branch::alt,
    bytes::complete::{tag, take_until},
    character::complete::{digit1, u16, u8},
    combinator::{all_consuming, cut, fail, opt, rest, value, verify},
    error::{context, ParseError},
    multi::{many0, many1, separated_list1},
    sequence::{delimited, preceded, separated_pair, terminated},
    Finish, Parser,
};
use nom::{bytes::complete::take_till, character::complete::u32, error::ErrorKind};
use nom::{character::complete::space0, sequence::pair};
use phf::phf_map;
use std::str::FromStr;

const OVERRIDES: phf::Map<&'static str, phf::Map<u16, ParsedEventMessage<&'static str>>> =
    phf_map!();

pub fn parse_event<'parse, 'output: 'parse>(
    event: &'output Event,
    parsing_context: &ParsingContext<'parse>,
) -> ParsedEventMessage<&'output str> {
    if let Some(game_overrides) = OVERRIDES.get(parsing_context.game_id) {
        let event_index = parsing_context.event_index.unwrap_or_else(|| {
            parsing_context
                .event_log
                .iter()
                .enumerate()
                .find(|(_, e)| e.message == event.message)
                .map(|(i, _)| i as u16)
                .expect("Overrides to be correct")
        });

        if let Some(event) = game_overrides.get(&event_index) {
            return event.clone();
        }
    }

    let event_type = match &event.event {
        Ok(event_type) => event_type,
        Err(event_type) => {
            tracing::error!("Event type {event_type} not recognized: {}", event.message);
            let error = GameEventParseError::EventTypeNotRecognized(event_type.clone());
            return ParsedEventMessage::ParseError {
                error,
                message: &event.message,
            };
        }
    };

    match event_type {
        EventType::PitchingMatchup => pitching_matchup(parsing_context).parse(&event.message),
        EventType::MoundVisit => mound_visit(event, parsing_context).parse(&event.message),
        EventType::GameOver => game_over().parse(&event.message),
        EventType::Field => field(parsing_context).parse(&event.message),
        EventType::HomeLineup => lineup(HomeAway::Home).parse(&event.message),
        EventType::Recordkeeping => record_keeping().parse(&event.message),
        EventType::LiveNow => live_now(parsing_context).parse(&event.message),
        EventType::InningStart => inning_start(event, parsing_context).parse(&event.message),
        EventType::Pitch => pitch(parsing_context).parse(&event.message),
        EventType::AwayLineup => lineup(HomeAway::Away).parse(&event.message),
        EventType::InningEnd => inning_end().parse(&event.message),
        EventType::PlayBall => play_ball().parse(&event.message),
        EventType::NowBatting => now_batting().parse(&event.message),
        EventType::WeatherDelivery => weather_delivery(parsing_context).parse(&event.message),
        EventType::FallingStar => falling_star().parse(&event.message),
        EventType::Weather => weather().parse(&event.message),
        EventType::HrcLiveNow
        | EventType::HrcPitchingMatchup
        | EventType::HrcBattingMatchup
        | EventType::HrcPlayBall
        | EventType::HrcChange => fail().parse(event.message.as_str()),
        EventType::WeatherShipment => weather_shipment(parsing_context).parse(&event.message),
        EventType::WeatherSpecialDelivery => {
            special_delivery(parsing_context).parse(&event.message)
        }
        EventType::WeatherProsperity => weather_prosperity(parsing_context).parse(&event.message),
        EventType::Balk => balk(parsing_context).parse(&event.message),
        EventType::PhotoContest => photo_contest(parsing_context).parse(event.message.as_str()),
        EventType::Party => party().parse(event.message.as_str()),
        EventType::WeatherReflection => weather_reflection(parsing_context).parse(&event.message),
        EventType::WeatherWither => weather_wither(parsing_context).parse(&event.message),
        EventType::LinealBeltTransfer => lineal_belt(parsing_context).parse(event.message.as_str()),
        EventType::WeatherConsumption => {
            weather_consumption(parsing_context).parse(event.message.as_str())
        }
        EventType::WeatherSimulacrum => weather_simulacrum().parse(event.message.as_str()),
        EventType::WeatherNoisy => weather_noisy().parse(event.message.as_str()),
        EventType::EndGameTokens => end_game_tokens().parse(&event.message),
        EventType::WeatherPollen => weather_pollen().parse(&event.message),
        EventType::WeatherSolarEclipseCountdown => {
            weather_solar_eclipse_countdown().parse(&event.message)
        }
        EventType::WeatherSolarEclipse => {
            weather_solar_eclipse(parsing_context).parse(&event.message)
        }
        EventType::WeatherJudgment => weather_judgment().parse(&event.message),
    }
    .finish()
    .map(|(_, o)| o)
    .unwrap_or_else(move |e| {
        let error = GameEventParseError::FailedParsingMessage {
            event_type: *event_type,
            message: event.message.clone(),
        };
        tracing::error!("Parse error: {e}");
        ParsedEventMessage::ParseError {
            error,
            message: &event.message,
        }
    })
}
fn photo_contest<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let team = |team: EmojiTeam<&'parse str>| {
        (
            terminated(team.parser(), alt((tag(" earned "), tag(" earn ")))),
            terminated(u32, tag(" 🪙.")),
        )
    };
    let player = |emoji: &'parse str| {
        (
            terminated(tag(emoji), tag(" ")),
            parse_terminated(" - "),
            u16,
        )
    };

    context(
        "Photo Contest",
        all_consuming(verify(
            (
                alt((
                    separated_pair(
                        team(parsing_context.away_emoji_team),
                        tag(" "),
                        team(parsing_context.home_emoji_team),
                    ),
                    separated_pair(
                        team(parsing_context.home_emoji_team),
                        tag(" "),
                        team(parsing_context.away_emoji_team),
                    ),
                )),
                preceded(
                    tag("<br>Top scoring Photos:<br>"),
                    alt((
                        separated_pair(
                            player(parsing_context.home_emoji_team.emoji),
                            tag(" "),
                            player(parsing_context.away_emoji_team.emoji),
                        ),
                        separated_pair(
                            player(parsing_context.away_emoji_team.emoji),
                            tag(" "),
                            player(parsing_context.home_emoji_team.emoji),
                        ),
                    )),
                ),
            ),
            |(
                ((winning_team, _), (losing_team, _)),
                ((winning_emoji, _, _), (losing_emoji, _, _)),
            )| {
                winning_team.emoji == *winning_emoji && losing_team.emoji == *losing_emoji
            },
        )),
    )
    .map(
        |(
            ((winning_team, winning_tokens), (losing_team, losing_tokens)),
            ((_, winning_player, winning_score), (_, losing_player, losing_score)),
        )| ParsedEventMessage::PhotoContest {
            winning_team,
            winning_tokens,
            winning_player,
            winning_score,
            losing_team,
            losing_tokens,
            losing_player,
            losing_score,
        },
    )
}

fn party_full_durability_loss<'parse, 'output: 'parse>(
) -> impl MyParser<'output, PartyDurabilityLoss<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag(". Both players lose ").parse(input)?;
        let (input, loss) = u8.parse(input)?;
        let (input, _) = tag(" Durability.").parse(input)?;

        Ok((input, PartyDurabilityLoss::Both(loss)))
    }
}

fn party_one_protected_durability_loss<'parse, 'output: 'parse>(
) -> impl MyParser<'output, PartyDurabilityLoss<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag(". ").parse(input)?;
        let (input, unprotected_player_name) = parse_terminated(" loses ")
            .and_then(verify_player_name)
            .parse(input)?;
        let (input, durability_loss) = u8.parse(input)?;
        let (input, _) = tag(" Durability, but ").parse(input)?;
        let (input, protected_player_name) =
            parse_terminated("'s Prolific Greater Boon protects them from harm.")
                .and_then(verify_player_name)
                .parse(input)?;

        Ok((
            input,
            PartyDurabilityLoss::OneProtected {
                protected_player_name,
                unprotected_player_name,
                durability_loss,
            },
        ))
    }
}

fn party_durability_loss<'parse, 'output: 'parse>(
) -> impl MyParser<'output, PartyDurabilityLoss<&'output str>> + 'parse {
    |input| {
        alt((
            party_full_durability_loss(),
            party_one_protected_durability_loss(),
        ))
        .parse(input)
    }
}

fn party<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    alt((party_for_attributes(), party_for_friends()))
}

fn party_for_attributes<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context("Party", |input: &'output str| {
        let outer_input = input;
        let (input, _) = tag("<strong>🥳 ").parse(input)?;
        try_all_consuming_splits_str(
            " and ",
            |pitcher_name_1| verify_player_name(pitcher_name_1),
            |pitcher_name_1, input| {
                let (input, batter_name_1) = parse_terminated(" are Partying!</strong> ")
                    .and_then(verify_player_name)
                    .parse(input)?;

                let (input, pitcher_name_2) = parse_terminated(" gained +")
                    .and_then(verify_player_name)
                    .parse(input)?;
                let (input, pitcher_amount_gained) = terminated(u8, tag(" ")).parse(input)?;
                let (input, pitcher_attribute) =
                    terminated(try_from_word, tag(". ")).parse(input)?;
                let (input, batter_name_2) = parse_terminated(" gained +")
                    .and_then(verify_player_name)
                    .parse(input)?;
                let (input, batter_amount_gained) = terminated(u8, tag(" ")).parse(input)?;
                let (input, batter_attribute) = try_from_word.parse(input)?;
                let (input, durability_loss) = party_durability_loss().parse(input)?;

                if pitcher_name_1 != pitcher_name_2 || batter_name_1 != batter_name_2 {
                    return Err(nom::Err::Error(Error::from_error_kind(
                        outer_input,
                        ErrorKind::Verify,
                    )));
                }

                Ok((
                    input,
                    ParsedEventMessage::Party {
                        pitcher_name: pitcher_name_1,
                        pitcher_amount_gained,
                        pitcher_attribute,
                        batter_name: batter_name_1,
                        batter_amount_gained,
                        batter_attribute,
                        durability_loss,
                    },
                ))
            },
        )
        .parse(input)
    })
}

fn party_for_friends<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context("Party", |input: &'output str| {
        let (input, _) = tag("<strong>🥳 ").parse(input)?;
        try_all_consuming_splits_str(
            " and ",
            |pitcher_name| verify_player_name(pitcher_name),
            |pitcher_name, input| {
                let (input, batter_name) =
                    parse_terminated(" are Partying!</strong> They became Friends!")
                        .and_then(verify_player_name)
                        .parse(input)?;
                Ok((
                    input,
                    ParsedEventMessage::PartyFriendship {
                        pitcher_name,
                        batter_name,
                    },
                ))
            },
        )
        .parse(input)
    })
}

fn balk<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context("Balk", move |input: &'output str| {
        let Some(pitcher) = parsing_context.pitcher_name else {
            return fail().parse(input);
        };

        let (input, _) = tag("Balk. ").parse(input)?;
        // Re-bind `pitcher` to get an instance of it with the right lifetime
        let (input, pitcher) = tag(pitcher).parse(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, (balk_reason, (scores, advances))) = if parsing_context
            .after(Breakpoints::Season11)
            && parsing_context.before(Breakpoints::Season11BalkMessageFix)
        {
            let (input, balk_reason) = tag("dropped the ball..").parse(input)?;
            let (input, scores_advances) = scores_and_advances.parse(input)?;
            // Need to chop off the last period. We know the length of the string will always be the same.
            (input, (&balk_reason[..17], scores_advances))
        } else {
            alt((
                // Has to be hard-coded because all_consuming_sentence_and has no chance
                pair(
                    tag("hit a sick 720. Where did they get a skateboard.."),
                    preceded(tag("."), scores_and_advances),
                ),
                // This is semi-robust to balk messages with periods, but it can still be tripped
                // up by something like "was distracted by Mr. Peanut. A. Player to second base."
                // Without knowledge of either what the balk messages are (would require constant
                // manual updates) or what the baserunner names are (doable but not implemented yet)
                // it's impossible to parse that correctly in the general case.
                all_consuming_sentence_and(rest, scores_and_advances),
            ))
            .parse(input)?
        };

        Ok((
            input,
            ParsedEventMessage::Balk {
                pitcher,
                balk_reason,
                scores,
                advances,
            },
        ))
    })
}

fn special_delivery<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let special_delivery = delivery(parsing_context, "Special Delivery")
        .map(|delivery| ParsedEventMessage::WeatherSpecialDelivery { delivery });
    context("Weather Shipment", all_consuming(special_delivery))
}

fn weather_shipment<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let weather_shipment = separated_list1(tag(" "), delivery(parsing_context, "Shipment"))
        .map(|deliveries| ParsedEventMessage::WeatherShipment { deliveries });
    context("Weather Shipment", all_consuming(weather_shipment))
}

fn weather_delivery<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context(
        "Weather Delivery",
        all_consuming(
            delivery(parsing_context, "Delivery")
                .map(|delivery| ParsedEventMessage::WeatherDelivery { delivery }),
        ),
    )
}

fn weather_prosperity<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let prosperous = |t: EmojiTeam<&'parse str>| {
        move |input: &'output str| {
            delimited(
                (
                    t.parser(),
                    alt((
                        tag(" are Prosperous! They earned "),
                        tag(" are Prosperous! They earn "),
                    )),
                ),
                u32,
                tag(" 🪙."),
            )
            .parse(input)
        }
    };

    let variations = alt((
        separated_pair(
            prosperous(parsing_context.home_emoji_team),
            tag(" "),
            prosperous(parsing_context.away_emoji_team),
        )
        .map(|(home, away)| (Some(home), Some(away))),
        separated_pair(
            prosperous(parsing_context.away_emoji_team),
            tag(" "),
            prosperous(parsing_context.home_emoji_team),
        )
        .map(|(away, home)| (Some(home), Some(away))),
        prosperous(parsing_context.away_emoji_team).map(|away| (None, Some(away))),
        prosperous(parsing_context.home_emoji_team).map(|home| (Some(home), None)),
    ))
    .map(
        |(home_income, away_income)| ParsedEventMessage::WeatherProsperity {
            home_income: home_income.unwrap_or_default(),
            away_income: away_income.unwrap_or_default(),
        },
    );

    context(
        "Weather Prosperity",
        all_consuming(alt((
            variations,
            end_game_tokens_s13.map(
                |(winning_team, winning_team_income, losing_team, losing_team_income)| {
                    ParsedEventMessage::WeatherProsperityS13 {
                        winning_team,
                        winning_team_income,
                        losing_team,
                        losing_team_income,
                    }
                },
            ),
            value(
                ParsedEventMessage::KnownBug {
                    bug: KnownBug::NoOneProspers,
                },
                verify(rest, |s: &str| s.is_empty()),
            ),
        ))),
    )
}

fn falling_star<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Falling Star",
        all_consuming(
            preceded(
                tag("<strong>🌠 "),
                parse_terminated(" is hit by a Falling Star!</strong>"),
            )
            .and_then(verify_player_name)
            .map(|player_name| ParsedEventMessage::FallingStar { player_name }),
        ),
    )
}

fn weather<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    let retirement = (
        preceded(
            tag("😇 "),
            parse_terminated(" retired from MMOLB!").and_then(verify_player_name),
        ),
        opt(preceded(
            tag(" "),
            parse_terminated(" was called up to take their place.").and_then(verify_player_name),
        )),
    );

    let outcomes = delimited(
        tag("<strong>"),
        alt((
            parse_terminated(" was injured by the extreme force of the impact!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::Injury)),
            parse_terminated(" is injured by the extreme force of the impact!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::Injury)),
            retirement.map(|(retired_player_name, replacement_player_name)| {
                (
                    retired_player_name,
                    FallingStarOutcome::Retired(replacement_player_name),
                )
            }),
            parse_terminated(" was infused with a glimmer of celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionI)),
            parse_terminated(" is infused with a glimmer of celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionI)),
            parse_terminated(" began to glow brightly with celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionII)),
            parse_terminated(" begins to glow brightly with celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionII)),
            parse_terminated(" was fully charged with an abundance of celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionIII)),
            parse_terminated(" is fully charged with an abundance of celestial energy!")
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::InfusionIII)),
            preceded(tag("It deflected off "), parse_terminated(" harmlessly."))
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::DeflectedHarmlessly)),
            preceded(tag("It deflects off "), parse_terminated(" harmlessly."))
                .and_then(verify_player_name)
                .map(|name| (name, FallingStarOutcome::DeflectedHarmlessly)),
        )),
        tag("</strong>"),
    );

    let deflection = delimited(
        tag("<strong>"),
        preceded(
            tag("It deflected off "),
            (
                parse_terminated(" and struck "),
                take_until("!</strong> <strong>"),
            ),
        ),
        tag("!</strong> "),
    );

    context(
        "Weather",
        all_consuming(
            verify(
                preceded(tag(" "), (opt(deflection), outcomes)),
                |(deflection, (player_name, _))| {
                    deflection.is_none_or(|(_, struck)| struck == *player_name)
                }, // Verify that if two names are present, they are consistent.
            )
            .map(|(deflection, (player_name, outcome))| {
                ParsedEventMessage::FallingStarOutcome {
                    deflection: deflection.map(|(deflected_off, _)| deflected_off),
                    player_name,
                    outcome,
                }
            }),
        ),
    )
}

fn game_over<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Game Over",
        all_consuming(rest.map_res(GameOverMessage::from_str)),
    )
    .map(|message| ParsedEventMessage::GameOver { message })
}

fn record_keeping<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Record Keeping",
        all_consuming(
            (all_consuming_sentence_and(
                (
                    parse_terminated(" defeated ").and_then(emoji_team_eof),
                    emoji_team_eof,
                ),
                preceded(tag(" Final score: "), separated_pair(u8, tag("-"), u8)),
            ))
            .map(
                |((winning_team, losing_team), (winning_score, losing_score))| {
                    ParsedEventMessage::Recordkeeping {
                        winning_team,
                        losing_team,
                        winning_score,
                        losing_score,
                    }
                },
            ),
        ),
    )
}

fn inning_end<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Inning End",
        all_consuming(
            sentence((
                preceded(tag("End of the "), try_from_word),
                delimited(tag(" of the "), u8, ordinal_suffix),
            ))
            .map(|(side, number)| ParsedEventMessage::InningEnd { number, side }),
        ),
    )
}

fn play_ball<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Play Ball",
        all_consuming(tag("\"PLAY BALL.\"")).map(|_| ParsedEventMessage::PlayBall),
    )
}

fn now_batting<'output>() -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Now Batting",
        all_consuming(alt((
            // When there are stats
            (
                preceded(
                    tag("Now batting: "),
                    parse_terminated(" (").and_then(verify_player_name),
                ),
                terminated(now_batting_stats, tag(")")),
                opt(preceded(tag(" "), swept_away)),
            )
                .map(|(batter, stats, player_swept_away)| {
                    ParsedEventMessage::NowBatting {
                        batter,
                        stats,
                        player_swept_away,
                    }
                }),
            // When there are no stats
            (
                preceded(tag("Now batting: "), verify_player_name),
                opt(preceded(tag(" "), swept_away)),
            )
                .map(
                    |(batter, player_swept_away)| ParsedEventMessage::NowBatting {
                        batter,
                        stats: NowBattingStats::NoStats,
                        player_swept_away,
                    },
                ),
        ))),
    )
}

fn field<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let batter_to_base = all_consuming_sentence_and(
        (
            parse_and(try_from_word, " "),
            preceded(tag(" on a "), try_from_words_m_n(1, 2)),
            preceded(tag(" to "), placed_player_eof),
        ),
        (scores_and_advances, opt(ejection(parsing_context))),
    )
    .map(
        |(((batter, distance), fair_ball_type, fielder), ((scores, advances), ejection))| {
            ParsedEventMessage::BatterToBase {
                batter,
                distance,
                fair_ball_type,
                fielder,
                scores,
                advances,
                ejection,
            }
        },
    );

    let homers = bold(exclamation((
        parse_terminated(" homers on a "),
        try_from_words_m_n(1, 2),
        preceded(tag(" to "), destination),
    )))
    .and(many0(scores_sentence))
    .and(opt(ejection(parsing_context)))
    .map(
        |(((batter, fair_ball_type, destination), scores), ejection)| ParsedEventMessage::HomeRun {
            batter,
            fair_ball_type,
            destination,
            scores,
            grand_slam: false,
            ejection,
        },
    );

    let grand_slam = bold(exclamation((
        parse_terminated(" hits a grand slam on a "),
        try_from_words_m_n(1, 2),
        preceded(tag(" to "), destination),
    )))
    .and(many0(scores_sentence))
    .and(opt(ejection(parsing_context)))
    .map(
        |(((batter, fair_ball_type, destination), scores), ejection)| ParsedEventMessage::HomeRun {
            batter,
            fair_ball_type,
            destination,
            scores,
            grand_slam: true,
            ejection,
        },
    );

    let caught_out = try_all_consuming_splits_char(
        &['.', '!'],
        |sentence| {
            let (sentence, (batter, fair_ball_type)) =
                parse_and(fly_ball_type_verb_name, " ").parse(sentence)?;
            let (sentence, _) = tag(" out ").parse(sentence)?;
            let (sentence, sacrifice) = opt(tag("on a sacrifice fly ")).parse(sentence)?;
            let sacrifice = sacrifice.is_some();
            let (sentence, _) = tag("to ").parse(sentence)?;
            let (sentence, jetpack) = match sentence.strip_suffix(" flying a 🚀 Jetpack") {
                Some(sentence) => (sentence, true),
                None => (sentence, false),
            };
            let (sentence, caught_by) = placed_player_eof(sentence)?;

            Ok((
                sentence,
                (batter, fair_ball_type, sacrifice, jetpack, caught_by),
            ))
        },
        |(batter, fair_ball_type, sacrifice, jetpack, caught_by), remainder| {
            let (remainder, (scores, advances)) = scores_and_advances.parse(remainder)?;
            let (remainder, perfect) =
                opt(bold(exclamation(tag("Perfect catch")))).parse(remainder)?;
            let perfect = perfect.is_some();
            let (remainder, ejection) = opt(ejection(parsing_context)).parse(remainder)?;

            Ok((
                remainder,
                ParsedEventMessage::CaughtOut {
                    batter,
                    fair_ball_type,
                    caught_by,
                    sacrifice,
                    scores,
                    advances,
                    perfect,
                    ejection,
                    jetpack,
                },
            ))
        },
    );

    let grounded_out = (
        many0(assassination),
        all_consuming_sentence_and(
            (
                parse_terminated(" grounds out").and_then(verify_player_name),
                alt((
                    preceded(tag(" to "), placed_player_eof).map(|fielder| vec![fielder]),
                    preceded(tag(", "), fielders_eof),
                )),
            ),
            (
                scores_and_advances,
                opt(ejection(parsing_context)),
                opt(bold(exclamation(tag(if parsing_context.season < 5 {
                    "Perfect catch"
                } else {
                    "Amazing throw"
                }))))
                .map(|perfect| perfect.is_some()),
            ),
        ),
    )
        .map(
            |(assassinations, ((batter, fielders), ((scores, advances), ejection, amazing)))| {
                ParsedEventMessage::GroundedOut {
                    batter,
                    fielders,
                    scores,
                    advances,
                    amazing,
                    ejection,
                    assassinations,
                }
            },
        );

    let forced_out = all_consuming_sentence_and(
        (
            verify(parse_and(fair_ball_type_verb_name, " "), |(name, _)| {
                verify_player_name(name).is_ok()
            }),
            preceded(tag(" into a force out, "), fielders_eof),
        ),
        (sentence(out), scores_and_advances).and(opt(ejection(parsing_context))),
    )
    .map(
        |(((batter, fair_ball_type), fielders), ((out, (scores, advances)), ejection))| {
            ParsedEventMessage::ForceOut {
                batter,
                fair_ball_type,
                fielders,
                out,
                scores,
                advances,
                ejection,
            }
        },
    );

    let reaches_on_fielders_choice_out = all_consuming_sentence_and(
        (
            parse_terminated(" reaches on a fielder's choice out, ").and_then(verify_player_name),
            fielders_eof,
        ),
        (
            sentence(out),
            scores_and_advances,
            opt(ejection(parsing_context)),
        ),
    )
    .map(
        |((batter, fielders), (out, (scores, advances), ejection))| {
            ParsedEventMessage::ReachOnFieldersChoice {
                batter,
                fielders,
                result: FieldingAttempt::Out { out },
                scores,
                advances,
                ejection,
            }
        },
    );

    let reaches_on_fielders_choice_error = all_consuming_sentence_and(
        (
            parse_terminated(" reaches on a fielder's choice, fielded by ")
                .and_then(verify_player_name),
            placed_player_eof,
        ),
        (
            scores_and_advances,
            sentence_eof(separated_pair(
                try_from_word,
                tag(" error by "),
                alt((
                    pair(
                        parse_terminated(". 🤖 ROBO-UMP ejected ").and_then(verify_player_name),
                        successful_ejection_tail(parsing_context),
                    )
                    .map(|(name, ejection)| (name, Some(ejection))),
                    pair(
                        parse_terminated(". 🤖 ROBO-UMP attempted an ejection, but ")
                            .and_then(verify_player_name),
                        failed_ejection_tail,
                    )
                    .map(|(name, ejection)| (name, Some(ejection))),
                    verify_player_name.map(|name| (name, None)),
                )),
            )),
        ),
    )
    .map(
        |((batter, fielder), ((scores, advances), (error, (error_fielder, ejection))))| {
            ParsedEventMessage::ReachOnFieldersChoice {
                batter,
                fielders: vec![fielder],
                result: FieldingAttempt::Error {
                    fielder: error_fielder,
                    error,
                },
                scores,
                advances,
                ejection,
            }
        },
    );

    let reaches_on_fielders_choice_no_out = all_consuming_sentence_and(
        (
            parse_terminated(" reaches on a fielder's choice, fielded by ")
                .and_then(verify_player_name),
            placed_player_eof,
        ),
        (scores_and_advances, opt(ejection(parsing_context))),
    )
    .map(|((batter, fielder), ((scores, advances), ejection))| {
        ParsedEventMessage::ReachOnFieldersChoice {
            batter,
            fielders: vec![fielder],
            result: FieldingAttempt::NoOut,
            scores,
            advances,
            ejection,
        }
    });

    let reaches_on_error = all_consuming_sentence_and(
        (
            parse_terminated(" reaches on a ").and_then(verify_player_name),
            terminated(try_from_word, tag(" error by ")),
            placed_player_eof,
        ),
        scores_and_advances.and(opt(ejection(parsing_context))),
    )
    .map(
        |((batter, error, fielder), ((scores, advances), ejection))| {
            ParsedEventMessage::ReachOnFieldingError {
                batter,
                fielder,
                error,
                scores,
                advances,
                ejection,
            }
        },
    );

    let double_play_grounded = all_consuming_sentence_and(
        (
            // This will eat all instances of double_play_caught on a ground ball. Which is currently fine, because there has never been one. Ground ball double plays are always fielded.
            alt((
                parse_terminated(" grounds into a "),
                parse_terminated(" grounded into a "),
            ))
            .and_then(verify_player_name),
            terminated(
                opt(tag("sacrifice ")).map(|s| s.is_some()),
                tag("double play, "),
            ),
            fielders_eof,
        ),
        (
            sentence(out),
            sentence(out),
            scores_and_advances,
            opt(ejection(parsing_context)),
            opt(preceded(tag(" "), double_trouble)),
        ),
    )
    .map(
        |(
            (batter, sacrifice, fielders),
            (out_one, out_two, (scores, advances), ejection, double_trouble),
        )| {
            ParsedEventMessage::DoublePlayGrounded {
                batter,
                fielders,
                out_one,
                out_two,
                scores,
                advances,
                sacrifice,
                ejection,
                double_trouble,
            }
        },
    );

    let double_play_caught = all_consuming_sentence_and(
        (
            terminated(
                verify(parse_and(fair_ball_type_verb_name, " "), |(player, _)| {
                    verify_player_name(player).is_ok()
                }),
                tag(" into a double play, "),
            ),
            fielders_eof,
        ),
        (
            sentence(out),
            scores_and_advances,
            opt(ejection(parsing_context)),
            opt(preceded(tag(" "), double_trouble)),
        ),
    )
    .map(
        |(
            ((batter, fair_ball_type), fielders),
            (out_two, (scores, advances), ejection, double_trouble),
        )| {
            ParsedEventMessage::DoublePlayCaught {
                batter,
                fair_ball_type,
                fielders,
                out_two,
                scores,
                advances,
                ejection,
                double_trouble,
            }
        },
    );

    let first_baseman_chooses_a_ghost = parse_terminated(" reaches on a fielder's choice out, 1B ")
        .and_then(verify_player_name)
        .and(verify_player_name)
        .map(|(batter, first_baseman)| ParsedEventMessage::KnownBug {
            bug: KnownBug::FirstBasemanChoosesAGhost {
                batter,
                first_baseman,
            },
        });

    let fielding_outcomes = alt((
        batter_to_base,
        homers,
        grand_slam,
        grounded_out,
        caught_out,
        forced_out,
        reaches_on_fielders_choice_out,
        reaches_on_fielders_choice_error,
        reaches_on_fielders_choice_no_out,
        reaches_on_error,
        double_play_grounded,
        double_play_caught,
        first_baseman_chooses_a_ghost,
        fail(),
    ));

    context("Field event", all_consuming(fielding_outcomes))
}

fn pitch<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let fair_ball = (
        many0(assassination),
        sentence((
            parse_terminated(" hits a "),
            try_from_words_m_n(1, 2),
            preceded(tag(" to "), destination),
        )),
        opt(preceded(tag(" "), aurora(parsing_context))),
        opt(preceded(tag(" "), cheer(parsing_context))),
        door_prizes,
        efflorescences,
        opt(temporary_corruption),
        opt(wither_eruption),
    )
        .map(
            |(
                assassinations,
                (batter, fair_ball_type, destination),
                aurora_photos,
                cheer,
                door_prizes,
                efflorescence,
                temporary_corruption,
                wither_eruption,
            )| ParsedEventMessage::FairBall {
                batter,
                fair_ball_type,
                destination,
                cheer,
                aurora_photos,
                door_prizes,
                efflorescence,
                assassinations,
                temporary_corruption,
                wither_eruption,
            },
        );

    let struck_out = (
        many0(assassination),
        opt(sentence(preceded(tag("Foul "), try_from_word))),
        sentence((
            parse_terminated(strike_out_text(
                parsing_context.season,
                parsing_context.day,
                parsing_context.event_index,
            )),
            try_from_word,
        )),
    )
        .and(many0(base_steal_sentence))
        .and(opt(preceded(tag(" "), aurora(parsing_context))))
        .and(opt(preceded(tag(" "), cheer(parsing_context))))
        .and(opt(ejection(parsing_context)))
        .and(opt(wither(parsing_context)))
        .and(opt(temporary_corruption))
        .and(opt(wither_eruption))
        .map(
            |(
                (
                    (
                        (
                            (
                                (((assassinations, foul, (batter, strike)), steals), aurora_photos),
                                cheer,
                            ),
                            ejection,
                        ),
                        wither,
                    ),
                    temporary_corruption,
                ),
                wither_eruption,
            )| {
                ParsedEventMessage::StrikeOut {
                    foul,
                    batter,
                    strike,
                    steals,
                    cheer,
                    aurora_photos,
                    ejection,
                    wither,
                    assassinations,
                    temporary_corruption,
                    wither_eruption,
                }
            },
        );

    let hit_by_pitch = sentence(parse_terminated(hit_by_pitch_text(
        parsing_context.season,
        parsing_context.day,
        parsing_context.event_index,
    )))
    .and(scores_and_advances)
    .and(opt(preceded(tag(" "), aurora(parsing_context))))
    .and(opt(preceded(tag(" "), cheer(parsing_context))))
    .and(opt(ejection(parsing_context)))
    .and(door_prizes)
    .and(opt(wither(parsing_context)))
    .and(efflorescences)
    .and(opt(temporary_corruption))
    .map(
        |(
            (
                (
                    (
                        ((((batter, (scores, advances)), aurora_photos), cheer), ejection),
                        door_prizes,
                    ),
                    wither,
                ),
                efflorescence,
            ),
            temporary_corruption,
        )| ParsedEventMessage::HitByPitch {
            batter,
            scores,
            advances,
            cheer,
            aurora_photos,
            ejection,
            door_prizes,
            wither,
            efflorescence,
            temporary_corruption,
        },
    );

    let walks = many0(assassination)
        .and(preceded(
            sentence(tag("Ball 4")),
            sentence(parse_terminated(" walks")),
        ))
        .and(scores_and_advances)
        .and(opt(preceded(tag(" "), aurora(parsing_context))))
        .and(opt(preceded(tag(" "), cheer(parsing_context))))
        .and(opt(ejection(parsing_context)))
        .and(opt(wither(parsing_context)))
        .and(opt(temporary_corruption))
        .and(opt(wither_eruption))
        .map(
            |(
                (
                    (
                        (
                            (
                                (((assassinations, batter), (scores, advances)), aurora_photos),
                                cheer,
                            ),
                            ejection,
                        ),
                        wither,
                    ),
                    temporary_corruption,
                ),
                wither_eruption,
            )| {
                ParsedEventMessage::Walk {
                    batter,
                    scores,
                    advances,
                    cheer,
                    aurora_photos,
                    ejection,
                    wither,
                    assassinations,
                    temporary_corruption,
                    wither_eruption,
                }
            },
        );

    let ball = many0(assassination)
        .and(preceded(sentence(tag("Ball")), sentence(score_update)))
        .and(many0(base_steal_sentence))
        .and(opt(preceded(tag(" "), aurora(parsing_context))))
        .and(opt(preceded(tag(" "), cheer(parsing_context))))
        .and(opt(ejection(parsing_context)))
        .and(door_prizes)
        .and(opt(wither(parsing_context)))
        .and(efflorescences)
        .and(opt(temporary_corruption))
        .and(opt(wither_eruption))
        .map(
            |(
                (
                    (
                        (
                            (
                                (
                                    ((((assassinations, count), steals), aurora_photos), cheer),
                                    ejection,
                                ),
                                door_prizes,
                            ),
                            wither,
                        ),
                        efflorescence,
                    ),
                    temporary_corruption,
                ),
                wither_eruption,
            )| ParsedEventMessage::Ball {
                steals,
                count,
                cheer,
                aurora_photos,
                ejection,
                door_prizes,
                wither,
                efflorescence,
                assassinations,
                temporary_corruption,
                wither_eruption,
            },
        );

    let strike = many0(assassination)
        .and(sentence(preceded(tag("Strike, "), try_from_word)))
        .and(cut((
            sentence(score_update),
            opt(tag(" 😲 Surprise Strike!")).map(|opt| opt.is_some()),
            many0(base_steal_sentence),
        )))
        .and(opt(preceded(tag(" "), aurora(parsing_context))))
        .and(opt(preceded(tag(" "), cheer(parsing_context))))
        .and(opt(ejection(parsing_context)))
        .and(door_prizes)
        .and(opt(wither(parsing_context)))
        .and(efflorescences)
        .and(opt(temporary_corruption))
        .and(opt(wither_eruption))
        .map(
            |(
                (
                    (
                        (
                            (
                                (
                                    (
                                        (
                                            (
                                                (assassinations, strike),
                                                (count, surprise_strike, steals),
                                            ),
                                            aurora_photos,
                                        ),
                                        cheer,
                                    ),
                                    ejection,
                                ),
                                door_prizes,
                            ),
                            wither,
                        ),
                        efflorescence,
                    ),
                    temporary_corruption,
                ),
                wither_eruption,
            )| ParsedEventMessage::Strike {
                strike,
                steals,
                count,
                cheer,
                aurora_photos,
                ejection,
                door_prizes,
                wither,
                efflorescence,
                surprise_strike,
                assassinations,
                temporary_corruption,
                wither_eruption,
            },
        );

    let foul = many0(assassination)
        .and(sentence(preceded(tag("Foul "), try_from_word)))
        .and(sentence(score_update))
        .and(many0(base_steal_sentence))
        .and(opt(preceded(tag(" "), aurora(parsing_context))))
        .and(opt(preceded(tag(" "), cheer(parsing_context))))
        .and(door_prizes)
        .and(opt(wither(parsing_context)))
        .and(efflorescences)
        .and(opt(temporary_corruption))
        .and(opt(wither_eruption))
        .map(
            |(
                (
                    (
                        (
                            (
                                (((((assassinations, foul), count), steals), aurora_photos), cheer),
                                door_prizes,
                            ),
                            wither,
                        ),
                        efflorescence,
                    ),
                    temporary_corruption,
                ),
                wither_eruption,
            )| ParsedEventMessage::Foul {
                foul,
                steals,
                count,
                cheer,
                aurora_photos,
                door_prizes,
                wither,
                efflorescence,
                assassinations,
                temporary_corruption,
                wither_eruption,
            },
        );

    let pitch_options = alt((
        struck_out,
        walks,
        ball,
        strike,
        foul,
        fair_ball,
        hit_by_pitch,
        fail(),
    ));

    context("Pitch event", all_consuming(pitch_options))
}

/// Parse the home and away pitchers from the pitching matchup message.
fn pitching_matchup<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context(
        "Pitching matchup",
        all_consuming(
            (
                separated_pair(
                    parsing_context.away_emoji_team.parser(),
                    tag(" "),
                    parse_terminated(" vs. ").and_then(verify_team_name),
                ),
                separated_pair(
                    parsing_context.home_emoji_team.parser(),
                    tag(" "),
                    verify_team_name,
                ),
            )
                .map(|((away_team, away_pitcher), (home_team, home_pitcher))| {
                    ParsedEventMessage::PitchingMatchup {
                        home_team,
                        home_pitcher,
                        away_team,
                        away_pitcher,
                    }
                }),
        ),
    )
}

fn lineup_manager(input: &str) -> IResult<'_, &str, &str> {
    let (input, _) = tag("Manager: ").parse(input)?;
    let (input, manager_name) = parse_terminated("<br>").parse(input)?;
    Ok((input, manager_name))
}

fn lineup<'output>(side: HomeAway) -> impl MyParser<'output, ParsedEventMessage<&'output str>> {
    context(
        "Lineup",
        all_consuming(move |input| {
            let (input, manager_name) = opt(lineup_manager).parse(input)?;

            let (input, players) = many1(delimited(
                (digit1, tag(". ")),
                take_until("<br>").and_then(placed_player_eof),
                tag("<br>"),
            ))
            .parse(input)?;

            Ok((
                input,
                ParsedEventMessage::Lineup {
                    side,
                    manager_name,
                    players,
                },
            ))
        }),
    )
}

fn inning_start<'parse, 'output: 'parse>(
    event: &'output Event,
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let parser = |input: &'output str| {
        let mut pitching_team_emoji = |input| match event.inning.pitching_team() {
            Some(side) => team_emoji(side, parsing_context).parse(input),
            None => fail().parse(input),
        };

        let keep_pitcher = sentence(separated_pair(
            pitching_team_emoji,
            tag(" "),
            parse_terminated(" pitching").and_then(verify_player_name),
        ))
        .map(|(emoji, name)| StartOfInningPitcher::Same { emoji, name });

        let swap_pitcher = (
            sentence((
                opt(terminated(pitching_team_emoji, tag(" "))),
                parse_terminated(" is leaving the game").and_then(placed_player_eof),
            )),
            sentence((
                opt(terminated(pitching_team_emoji, tag(" "))),
                parse_terminated(" takes the mound").and_then(placed_player_eof),
            )),
        )
            .map(
                |((leaving_emoji, leaving_pitcher), (arriving_emoji, arriving_pitcher))| {
                    StartOfInningPitcher::Different {
                        leaving_emoji,
                        leaving_pitcher,
                        arriving_emoji,
                        arriving_pitcher,
                    }
                },
            );

        // Yeah, this name is confusing with pitching_team_emoji, sorry
        let mut pitching_emoji_team = |input| match event.inning.pitching_team() {
            Some(side) => side_team(side, parsing_context).parse(input),
            None => fail().parse(input),
        };

        let preempting_pitcher = move |input| {
            let (input, _) = tag(" ").parse(input)?;
            let (input, leaving_placed_pitcher) =
                parse_terminated(" is leaving the game. ").parse(input)?;
            let (_, leaving_pitcher) = placed_player_eof.parse(leaving_placed_pitcher)?;
            let (input, _) = pitching_team_emoji.parse(input)?;
            let (input, _) = tag(" ").parse(input)?;
            let (input, arriving_placed_pitcher) =
                parse_terminated(" takes the mound.").parse(input)?;
            let (_, arriving_pitcher) = placed_player_eof.parse(arriving_placed_pitcher)?;

            Ok((
                input,
                BasicPitcherSwap {
                    leaving_pitcher,
                    arriving_pitcher,
                },
            ))
        };

        let flooded_pitcher = move |input| {
            let (input, _) = tag(" ").parse(input)?;
            let (input, _) = pitching_emoji_team.parse(input)?;
            let (input, _) = tag(" ").parse(input)?;
            let (input, incoming_pitcher_name) = parse_terminated(" pitching. ")
                .and_then(verify_player_name)
                .parse(input)?;
            let (input, swept_pitcher_name) = parse_terminated(" was swept away in the 🌊 Flood!")
                .and_then(verify_player_name)
                .parse(input)?;
            let (input, preemption) = opt(preempting_pitcher).parse(input)?;

            Ok((
                input,
                StartOfInningPitcher::Flooded {
                    swept_pitcher_name,
                    incoming_pitcher_name,
                    preemption,
                },
            ))
        };

        let mut start_inning = |input| {
            let (input, _) = space0(input)?;
            let (input, _) = tag("Start of the ").parse(input)?;
            let (input, top_bottom) = try_from_word::<TopBottom>(input)?;
            let (input, _) = tag(" of the ").parse(input)?;
            let (input, n) = u8(input)?;
            let (input, _) = ordinal_suffix(input)?;
            let (input, _) = tag(".").parse(input)?;

            let (input, _) = space0(input)?;
            let (input, emoji_team) = parse_terminated(" batting.").parse(input)?;
            let (_, emoji_team) = emoji_team_eof(emoji_team)?;
            Ok((input, (top_bottom, n, emoji_team)))
        };

        let automatic_runner = sentence(parse_terminated(" starts the inning on second base"));

        // flooded_pitcher needs to be before keep_pitcher or it causes a false positive
        let pitcher_status = alt((flooded_pitcher, keep_pitcher, swap_pitcher));

        let (input, (side, number, batting_team)) = start_inning.parse(input)?;
        let (input, automatic_runner) = opt(automatic_runner).parse(input)?;
        let (input, pitcher_status) = opt(pitcher_status).parse(input)?;

        Ok((
            input,
            ParsedEventMessage::InningStart {
                number,
                side,
                batting_team,
                automatic_runner,
                pitcher_status,
            },
        ))
    };

    context("Inning Start", all_consuming(parser))
}

// TODO The below could be condensed into fewer parsers that take either
//   "mound visit" or "pitching change" as a parameter
fn parse_mound_visit_basic(input: &str) -> IResult<'_, &str, EmojiTeam<&str>> {
    let (input, _) = tag("The ").parse(input)?;
    let (input, emoji_team_str) =
        parse_terminated(" manager is making a mound visit.").parse(input)?;
    let (_, emoji_team) = emoji_team_eof.parse(emoji_team_str)?;
    Ok((input, emoji_team))
}

fn parse_mound_visit_basic_with_manager(input: &str) -> IResult<'_, &str, (&str, EmojiTeam<&str>)> {
    let (input, _) = tag("Manager ").parse(input)?;
    // Nobody submit the name "of the" please
    let (input, manager_name) = parse_terminated(" of the ").parse(input)?;
    let (input, emoji_team_str) = parse_terminated(" is making a mound visit.").parse(input)?;
    let (_, emoji_team) = emoji_team_eof.parse(emoji_team_str)?;
    Ok((input, (manager_name, emoji_team)))
}

fn parse_mound_visit_pitching_change(input: &str) -> IResult<'_, &str, EmojiTeam<&str>> {
    let (input, _) = tag("The ").parse(input)?;
    let (input, emoji_team_str) =
        parse_terminated(" manager is making a pitching change.").parse(input)?;
    let (_, emoji_team) = emoji_team_eof.parse(emoji_team_str)?;
    Ok((input, emoji_team))
}

fn parse_mound_visit_pitching_change_with_manager(
    input: &str,
) -> IResult<'_, &str, (&str, EmojiTeam<&str>)> {
    let (input, _) = tag("Manager ").parse(input)?;
    // Nobody submit the name "of the" please
    let (input, manager_name) = parse_terminated(" of the ").parse(input)?;
    let (input, emoji_team_str) = parse_terminated(" is making a pitching change.").parse(input)?;
    let (_, emoji_team) = emoji_team_eof.parse(emoji_team_str)?;
    Ok((input, (manager_name, emoji_team)))
}

fn parse_mound_visit_pitcher_swap<'parse, 'output: 'parse>(
    event: &'output Event,
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<
    'output,
    (
        (Option<&'output str>, PlacedPlayer<&'output str>),
        (Option<&'output str>, (Option<Place>, &'output str)),
    ),
> + 'parse {
    let leaves_player = |i| {
        if parsing_context.before(Breakpoints::S2D152) {
            (terminated(try_from_word, tag(" ")), verify_player_name)
                .map(|(place, name)| (Some(place), name))
                .parse(i)
        } else {
            (opt(terminated(try_from_word, tag(" "))), verify_player_name)
                .map(|(place, name)| (place, name))
                .parse(i)
        }
    };

    let team_emoji = |input| match event.inning.pitching_team() {
        Some(side) => team_emoji(side, parsing_context).parse(input),
        None => fail().parse(input),
    };

    (
        sentence((
            opt(terminated(team_emoji, tag(" "))),
            parse_terminated(" is leaving the game").and_then(placed_player_eof),
        )),
        sentence((
            opt(terminated(team_emoji, tag(" "))),
            parse_terminated(" takes the mound").and_then(leaves_player),
        )),
    )
}

fn mound_visit<'parse, 'output: 'parse>(
    event: &'output Event,
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let mound_visit_options = alt((
        parse_mound_visit_basic.map(|team| ParsedEventMessage::MoundVisit {
            manager_name: None,
            team,
            mound_visit_type: MoundVisitType::MoundVisit,
        }),
        parse_mound_visit_basic_with_manager.map(|(manager_name, team)| {
            ParsedEventMessage::MoundVisit {
                manager_name: Some(manager_name),
                team,
                mound_visit_type: MoundVisitType::MoundVisit,
            }
        }),
        parse_mound_visit_pitching_change.map(|team| ParsedEventMessage::MoundVisit {
            manager_name: None,
            team,
            mound_visit_type: MoundVisitType::PitchingChange,
        }),
        parse_mound_visit_pitching_change_with_manager.map(|(manager_name, team)| {
            ParsedEventMessage::MoundVisit {
                manager_name: Some(manager_name),
                team,
                mound_visit_type: MoundVisitType::PitchingChange,
            }
        }),
        parse_mound_visit_pitcher_swap(event, parsing_context).map(
            |(
                (leaving_pitcher_emoji, leaving_pitcher),
                (arriving_pitcher_emoji, (arriving_pitcher_place, arriving_pitcher_name)),
            )| ParsedEventMessage::PitcherSwap {
                leaving_pitcher_emoji,
                leaving_pitcher,
                arriving_pitcher_emoji,
                arriving_pitcher_place,
                arriving_pitcher_name,
            },
        ),
        sentence(parse_terminated(" remains in the game").and_then(placed_player_eof))
            .map(|remaining_pitcher| ParsedEventMessage::PitcherRemains { remaining_pitcher }),
    ));

    context("Mound visit", all_consuming(mound_visit_options))
}

fn live_now<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let time_options = |input: &'output str| {
        if parsing_context.before(Breakpoints::Season3) {
            (
                parse_terminated(" @ ").and_then(emoji_team_eof),
                emoji_team_eof,
            )
                .map(|(away_team, home_team)| ParsedEventMessage::LiveNow {
                    away_team,
                    home_team,
                    stadium: None,
                    weather: None,
                })
                .parse(input)
        } else if parsing_context.before(Breakpoints::Season15) {
            (
                parse_terminated(" vs ").and_then(emoji_team_eof),
                parse_terminated(" @ ").and_then(emoji_team_eof),
                rest,
            )
                .map(
                    |(away_team, home_team, stadium)| ParsedEventMessage::LiveNow {
                        away_team,
                        home_team,
                        stadium: Some(stadium),
                        weather: None,
                    },
                )
                .parse(input)
        } else {
            let (input, away_team) = parse_terminated(" @ ")
                .and_then(emoji_team_eof)
                .parse(input)?;
            let (input, home_team) = parse_terminated(" (Weather: ")
                .and_then(emoji_team_eof)
                .parse(input)?;
            let (input, weather) = alt((
                preceded(
                    tag("Pollen - Pollen Count: "),
                    alt((
                        tag("LOW)").map(|_| AugmentedWeather::Pollen {
                            pollen_count: PollenCount::Low,
                        }),
                        tag("MEDIUM)").map(|_| AugmentedWeather::Pollen {
                            pollen_count: PollenCount::Medium,
                        }),
                        tag("HIGH)").map(|_| AugmentedWeather::Pollen {
                            pollen_count: PollenCount::High,
                        }),
                        tag("EXTREME)").map(|_| AugmentedWeather::Pollen {
                            pollen_count: PollenCount::Extreme,
                        }),
                    )),
                ),
                parse_terminated(")").map(AugmentedWeather::WeatherName),
            ))
            .parse(input)?;

            Ok((
                input,
                ParsedEventMessage::LiveNow {
                    away_team,
                    home_team,
                    stadium: None,
                    weather: Some(weather),
                },
            ))
        }
    };

    context("Live now", all_consuming(time_options))
}

fn weather_reflection<'parse, 'output: 'parse>(
    _parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let weather_reflection = |input| {
        let (input, _) = tag("🪞 The reflection shatters. ").parse(input)?;
        let (input, team) = parse_terminated(" received a Fragment of Reflection.").parse(input)?;
        let (_, team) = emoji_team_eof(team)?;
        Ok((input, ParsedEventMessage::WeatherReflection { team }))
    };
    context("Weather Reflection", all_consuming(weather_reflection))
}

fn weather_wither<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let weather_reflection = |input| {
        let (input, team_emoji) = either_team_emoji(parsing_context).parse(input)?;

        let (input, _) = tag(" ").parse(input)?;
        let (input, (placed_player_str, corrupted)) = alt((
            parse_terminated(" resisted the effects of the 🥀 Wither while Effloresced")
                .map(|n| (n, WitherResult::ResistedEffloresced)),
            parse_terminated(" resisted the effects of the 🥀 Wither with 🦠 Immunity")
                .map(|n| (n, WitherResult::ResistedImmune)),
            parse_terminated(" resists the effects of the 🥀 Wither")
                .map(|n| (n, WitherResult::Resisted)),
            parse_terminated(" resisted the effects of the 🥀 Wither")
                .map(|n| (n, WitherResult::Resisted)),
            parse_terminated(" was Corrupted by the 🥀 Wither")
                .map(|n| (n, WitherResult::Corrupted)),
            parse_terminated(" is Corrupted by the 🥀 Wither")
                .map(|n| (n, WitherResult::Corrupted)),
        ))
        .parse(input)?;

        let (input, contained) = alt((
            wither_contain(parsing_context),
            wither_contain_failed(),
            // This must be after all other combinators, because for the first 45 days of s7
            // the delimiter was ".," instead of ",". We don't want to match ".," here.
            tag(".").map(|_| ContainResult::NoContain),
        ))
        .parse(input)?;

        let (_, player) = placed_player_eof(placed_player_str)?;

        Ok((
            input,
            ParsedEventMessage::WeatherWither {
                team_emoji,
                player,
                corrupted,
                contained,
            },
        ))
    };
    context("Weather Wither", all_consuming(weather_reflection))
}

fn wither_contain<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ContainResult<&'output str>> + 'parse {
    |input| {
        let (input, _) = if parsing_context.before(Breakpoints::Season7SuccessfulContainPeriodFix) {
            tag(".").parse(input)?
        } else {
            (input, "")
        };

        let (input, _) = tag(", and Contained ").parse(input)?;
        let (input, contained_player_name) = parse_terminated(". They were replaced by ")
            .and_then(verify_player_name)
            .parse(input)?;
        let (input, replacement_player_name) = parse_until_period_eof
            .and_then(verify_player_name)
            .parse(input)?;

        Ok((
            input,
            ContainResult::SuccessfulContain {
                contained_player_name,
                replacement_player_name,
            },
        ))
    }
}

fn wither_contain_failed<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ContainResult<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag(".").parse(input)?;
        // let (input, _) = if parsing_context.before(Breakpoints::Season7SuccessfulContainPeriodFix) {
        //     tag(".").parse(input)?
        // } else {
        //     (input, "")
        // };

        let (input, _) = tag(", and tried to Contain ").parse(input)?;
        let (input, target_player_name) = parse_terminated(", but they wouldn't budge.")
            .and_then(verify_player_name)
            .parse(input)?;

        Ok((input, ContainResult::FailedContain { target_player_name }))
    }
}

fn lineal_belt<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    |input| {
        if parsing_context.before(Breakpoints::Season10) {
            let (input, _) = tag("➰ ").parse(input)?;
            let (input, claimed_by_str) =
                parse_terminated(" claimed the Lineal Belt from ").parse(input)?;
            let (_, claimed_by) = emoji_team_eof.parse(claimed_by_str)?;

            // I don't trust that team name locations won't have an exclamation point in them
            let (input, claimed_from_str) = parse_until_exclamation_point_eof.parse(input)?;
            let (_, claimed_from) = emoji_team_eof.parse(claimed_from_str)?;

            Ok((
                input,
                ParsedEventMessage::LinealBeltTransfer {
                    claimed_by,
                    claimed_from,
                },
            ))
        } else {
            let (input, claimed_by_str) =
                parse_terminated(" claimed the ➰ Lineal Belt from ").parse(input)?;
            let (_, claimed_by) = emoji_team_eof.parse(claimed_by_str)?;

            // I don't trust that team name locations won't have an exclamation point in them
            let (input, claimed_from_str) = parse_until_exclamation_point_eof.parse(input)?;
            let (_, claimed_from) = emoji_team_eof.parse(claimed_from_str)?;

            Ok((
                input,
                ParsedEventMessage::LinealBeltTransfer {
                    claimed_by,
                    claimed_from,
                },
            ))
        }
    }
}

fn weather_consumption<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let f = |input| {
        let (input, weather_consumption) = alt((
            weather_consumption_start_contest(parsing_context),
            weather_consumption_consumes(parsing_context),
            weather_consumption_end_contest(),
            weather_consumption_end_contest_tie(),
            weather_consumption_end_contest_simple(),
            weather_consumption_end_contest_simple_tie(),
        ))
        .parse(input)?;

        Ok((
            input,
            ParsedEventMessage::WeatherConsumption(weather_consumption),
        ))
    };

    context("Weather Consumption", f)
}

fn weather_consumption_start_contest<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag("🍽️ Consumption Contest! ").parse(input)?;

        let (input, batting_team_player) = parse_terminated(" vs. ").parse(input)?;
        let (_, batting_team_player) =
            either_team_emoji_player_eof(parsing_context).parse(batting_team_player)?;

        let (input, pitching_team_player) = parse_terminated(".<br>").parse(input)?;
        let (_, pitching_team_player) =
            either_team_emoji_player_eof(parsing_context).parse(pitching_team_player)?;

        let (input, _) = tag("Who can Consume the most ").parse(input)?;
        let (input, emoji_food) = emoji_food(input)?;
        let (input, _) = tag("? Go!").parse(input)?;

        Ok((
            input,
            WeatherConsumptionEvents::StartContest {
                batting_team_player,
                pitching_team_player,
                emoji_food,
            },
        ))
    }
}

fn weather_consumption_consumes<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input: &'output str| {
        let (input, batting_team_emoji) = either_team_emoji(parsing_context).parse(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, batting_team_player) = take_till(|c: char| c.is_ascii_digit()).parse(input)?;
        let (_, batting_team_player) = batting_team_player
            .strip_suffix(" Consumes ")
            .ok_or_else(|| {
                nom::Err::Error(nom::error::make_error(batting_team_player, ErrorKind::Tag))
            })
            .and_then(verify_player_name)?;
        let batting_team_player = EmojiPlayer {
            emoji: batting_team_emoji,
            name: batting_team_player,
        };

        let (input, batting_team_progress) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, food_emoji) = opt(terminated(emoji, tag(" "))).parse(input)?;
        let (input, food1) = FoodName::parse(input)?;
        let (input, _) = tag("!<br>").parse(input)?;

        let (input, pitching_team_emoji) = either_team_emoji(parsing_context).parse(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, pitching_team_player) = take_till(|c: char| c.is_ascii_digit()).parse(input)?;
        let (_, pitching_team_player) = pitching_team_player
            .strip_suffix(" Consumes ")
            .ok_or_else(|| {
                nom::Err::Error(nom::error::make_error(pitching_team_player, ErrorKind::Tag))
            })
            .and_then(verify_player_name)?;
        let pitching_team_player = EmojiPlayer {
            emoji: pitching_team_emoji,
            name: pitching_team_player,
        };

        let (input, pitching_team_progress) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let input = if let Some(food_emoji) = food_emoji {
            tag(food_emoji).parse(input)?.0
        } else {
            input
        };
        let (input, _) = verify(FoodName::parse, |food2| *food2 == food1).parse(input)?;
        let (input, _) = tag("!<br>Score: ").parse(input)?;

        let (input, batting_team_score) = u32(input)?;
        let (input, _) = tag(" - ").parse(input)?;
        let (input, pitching_team_score) = u32(input)?;

        Ok((
            input,
            WeatherConsumptionEvents::Consumes {
                batting_team_player,
                batting_team_progress,
                pitching_team_player,
                pitching_team_progress,
                food_emoji,
                food: food1,
                batting_team_score,
                pitching_team_score,
            },
        ))
    }
}

fn weather_consumption_end_contest<'parse, 'output: 'parse>(
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag("The winner with ").parse(input)?;
        let (input, winning_score) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, food_emoji) = opt(terminated(emoji, tag(" "))).parse(input)?;
        let (input, food) = FoodName::parse(input)?;
        let (input, _) = tag(" Consumed is ").parse(input)?;

        let (input, winning_player) = parse_terminated("!<br>")
            .and_then(separated_pair(emoji, tag(" "), verify_player_name))
            .map(|(emoji, name)| EmojiPlayer { emoji, name })
            .parse(input)?;

        let (input, winning_team) = parse_terminated(" receives 🪙 ")
            .and_then(emoji_team_eof)
            .parse(input)?;
        let (input, winning_tokens) = u32(input)?;
        let (input, _) = tag(", and win a ").parse(input)?;
        let (input, winning_prize) = item.parse(input)?;
        let (input, _) = tag(".<br>").parse(input)?;

        let (input, losing_team) = parse_terminated(" receives 🪙 ")
            .and_then(emoji_team_eof)
            .parse(input)?;
        let (input, losing_tokens) = u32(input)?;
        let (input, _) = tag(".").parse(input)?;

        Ok((
            input,
            WeatherConsumptionEvents::EndContest {
                winning_score,
                food,
                food_emoji,
                winning_player,
                winning_team,
                winning_tokens,
                winning_prize,
                losing_team,
                losing_tokens,
            },
        ))
    }
}

fn weather_consumption_end_contest_tie<'parse, 'output: 'parse>(
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag("The Consumption Contest ends in a tie at ").parse(input)?;
        let (input, final_score) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, food_emoji) = opt(terminated(emoji, tag(" "))).parse(input)?;
        let (input, food) = FoodName::parse(input)?;
        let (input, _) = tag(" Consumed!<br>").parse(input)?;

        let (input, batting_team) = parse_terminated(" receives 🪙 ")
            .and_then(emoji_team_eof)
            .parse(input)?;
        let (input, batting_team_tokens) = u32(input)?;
        let (input, _) = tag(" and a ").parse(input)?;
        let (input, batting_team_prize) = item.parse(input)?;
        let (input, _) = tag(".<br>").parse(input)?;

        let (input, pitching_team) = parse_terminated(" receives 🪙 ")
            .and_then(emoji_team_eof)
            .parse(input)?;
        let (input, pitching_team_tokens) = u32(input)?;
        let (input, _) = tag(" and a ").parse(input)?;
        let (input, pitching_team_prize) = item.parse(input)?;
        let (input, _) = tag(".").parse(input)?;

        Ok((
            input,
            WeatherConsumptionEvents::EndContestTie {
                final_score,
                food_emoji,
                food,
                batting_team,
                batting_team_tokens,
                batting_team_prize,
                pitching_team,
                pitching_team_tokens,
                pitching_team_prize,
            },
        ))
    }
}

fn weather_consumption_end_contest_simple<'parse, 'output: 'parse>(
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input| {
        let (input, winning_player) = parse_terminated(" wins the Consumption Contest with ")
            .and_then(separated_pair(emoji, tag(" "), verify_player_name))
            .map(|(emoji, name)| EmojiPlayer { emoji, name })
            .parse(input)?;
        let (input, winning_score) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, food_emoji) = opt(terminated(emoji, tag(" "))).parse(input)?;
        let (input, food) = FoodName::parse(input)?;
        let (input, _) = tag(" Consumed!").parse(input)?;
        Ok((
            input,
            WeatherConsumptionEvents::EndContestSimple {
                winning_score,
                food,
                food_emoji,
                winning_player,
            },
        ))
    }
}

fn weather_consumption_end_contest_simple_tie<'parse, 'output: 'parse>(
) -> impl MyParser<'output, WeatherConsumptionEvents<&'output str>> + 'parse {
    |input| {
        let (input, _) = tag("The Consumption Contest ends in a tie at ").parse(input)?;
        let (input, final_score) = u32(input)?;
        let (input, _) = tag(" ").parse(input)?;
        let (input, food_emoji) = opt(terminated(emoji, tag(" "))).parse(input)?;
        let (input, food) = FoodName::parse(input)?;
        let (input, _) = tag(" Consumed!").parse(input)?;

        Ok((
            input,
            WeatherConsumptionEvents::EndContestSimpleTie {
                final_score,
                food,
                food_emoji,
            },
        ))
    }
}

fn weather_simulacrum<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let f = |input| {
        if let Ok((input, _)) = tag::<_, _, crate::nom_parsing::shared::Error>(
            "The Simulacrum yields no tokens during the Offseason.",
        )
        .parse(input)
        {
            return Ok((input, ParsedEventMessage::WeatherSimulacrumOffseason));
        }

        let (input, real_team) = parse_terminated(" were defeated by the ").parse(input)?;
        let (_, real_team) = emoji_team_eof(real_team)?;

        let (input, simulacrum_team) = parse_terminated(" and earned ").parse(input)?;
        let (_, simulacrum_team) = emoji_team_eof(simulacrum_team)?;

        let (input, tokens_earnt) = u32(input)?;
        let (input, _) = tag(" 🪙.").parse(input)?;

        Ok((
            input,
            ParsedEventMessage::WeatherSimulacrum {
                real_team,
                simulacrum_team,
                tokens_earnt,
            },
        ))
    };

    context("Weather Simulacrum", f)
}

fn weather_noisy<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let f = |input| {
        let (input, player_team) = parse_terminated(" were defeated by the ").parse(input)?;
        let (_, player_team) = emoji_team_eof(player_team)?;

        let (input, ump_team) = parse_terminated(" and earned ").parse(input)?;
        let (_, ump_team) = emoji_team_eof(ump_team)?;

        let (input, tokens_earnt) = u32(input)?;
        let (input, _) = tag(" 🪙.").parse(input)?;

        Ok((
            input,
            ParsedEventMessage::WeatherNoisy {
                player_team,
                ump_team,
                tokens_earnt,
            },
        ))
    };

    context("Weather Noisy", f)
}

fn end_game_tokens_s13(
    input: &str,
) -> IResult<'_, &str, (EmojiTeam<&str>, u32, EmojiTeam<&str>, u32)> {
    let (input, winning_emoji_team) = parse_terminated(" earned ").parse(input)?;
    let (_, winning_team) = emoji_team_eof(winning_emoji_team)?;
    let (input, winning_team_income) = u32.parse(input)?;
    let (input, _) = tag(" 🪙. ").parse(input)?;

    let (input, losing_emoji_team) = parse_terminated(" earned ").parse(input)?;
    let (_, losing_team) = emoji_team_eof(losing_emoji_team)?;
    let (input, losing_team_income) = u32.parse(input)?;
    let (input, _) = tag(" 🪙.").parse(input)?;

    Ok((
        input,
        (
            winning_team,
            winning_team_income,
            losing_team,
            losing_team_income,
        ),
    ))
}

fn end_game_tokens_source(input: &str) -> IResult<'_, &str, EndGameIncomeSource<&str>> {
    // Each plural must be before the corresponding singular
    alt((
        // "Run(s) under the Law" must be before "Run(s)"
        (u32, preceded(tag(" Runs under the Law in inning "), u32)).map(|(amount, inning)| {
            EndGameIncomeSource::RunsUnderTheLaw {
                runs: amount,
                inning,
            }
        }),
        (u32, preceded(tag(" Run under the Law in inning "), u32)).map(|(amount, inning)| {
            EndGameIncomeSource::RunsUnderTheLaw {
                runs: amount,
                inning,
            }
        }),
        // "Run(s) scored on hits" must be before "Run(s)"
        (u32, tag(" Runs scored on hits"))
            .map(|(amount, _)| EndGameIncomeSource::RunsScoredOnHits { runs: amount }),
        (u32, tag(" Run scored on a hit"))
            .map(|(amount, _)| EndGameIncomeSource::RunsScoredOnHits { runs: amount }),
        (u32, tag(" Runs")).map(|(amount, _)| EndGameIncomeSource::Runs { runs: amount }),
        (u32, tag(" Run")).map(|(amount, _)| EndGameIncomeSource::Runs { runs: amount }),
        (u32, tag(" Strikeouts"))
            .map(|(amount, _)| EndGameIncomeSource::Strikeouts { strikeouts: amount }),
        (u32, tag(" Strikeout"))
            .map(|(amount, _)| EndGameIncomeSource::Strikeouts { strikeouts: amount }),
        (u32, tag(" Wither eruptions"))
            .map(|(amount, _)| EndGameIncomeSource::WitherEruption { eruptions: amount }),
        (u32, tag(" Wither eruption"))
            .map(|(amount, _)| EndGameIncomeSource::WitherEruption { eruptions: amount }),
        (u32, tag(" Consumption Contests"))
            .map(|(amount, _)| EndGameIncomeSource::ConsumptionContest { contests: amount }),
        (u32, tag(" Consumption Contest"))
            .map(|(amount, _)| EndGameIncomeSource::ConsumptionContest { contests: amount }),
        ((parse_terminated(" and "), u32), tag(" total Runs")).map(
            |((weather_name, amount), _)| EndGameIncomeSource::WeatherAndRuns {
                weather_name,
                runs: amount,
            },
        ),
        // This isn't pluralized properly as of s18d4 but we may as well support it if it's ever fixed
        ((parse_terminated(" and "), u32), tag(" total Run")).map(|((weather_name, amount), _)| {
            EndGameIncomeSource::WeatherAndRuns {
                weather_name,
                runs: amount,
            }
        }),
        (u32, tag(" Double Plays")).map(|(amount, _)| EndGameIncomeSource::DoublePlays {
            double_plays: amount,
        }),
        (u32, tag(" Double Play")).map(|(amount, _)| EndGameIncomeSource::DoublePlays {
            double_plays: amount,
        }),
        (u32, tag(" Parties")).map(|(amount, _)| EndGameIncomeSource::Party { parties: amount }),
        (u32, tag(" Party")).map(|(amount, _)| EndGameIncomeSource::Party { parties: amount }),
        (u32, tag(" Players swept away in Flood")).map(|(amount, _)| EndGameIncomeSource::Flood {
            players_swept: amount,
        }),
        (u32, tag(" Player swept away in Flood")).map(|(amount, _)| EndGameIncomeSource::Flood {
            players_swept: amount,
        }),
    ))
    .parse(input)
}

fn u32_separated(input: &str) -> IResult<'_, &str, u32> {
    map_res(
        take_while(|c: char| c.is_numeric() || c == ','),
        |s: &str| s.replace(',', "").parse::<u32>(),
    )
    .parse(input)
}

pub fn end_game_tokens_to_team_s18(input: &str) -> IResult<'_, &str, TeamEndGameIncome<&str>> {
    let (input, emoji_team) = parse_terminated(" earned ").parse(input)?;
    let (_, team) = emoji_team_eof(emoji_team)?;
    let (input, tokens) = u32_separated.parse(input)?;
    let (input, _) = tag(" Tokens for ").parse(input)?;
    let (input, source) = end_game_tokens_source.parse(input)?;
    let (input, _) = tag(".").parse(input)?;

    Ok((
        input,
        TeamEndGameIncome {
            team,
            tokens,
            source,
        },
    ))
}

// This also parses the <br> that separates it from the other earnings
pub fn end_game_tokens_to_league_s18(input: &str) -> IResult<'_, &str, LeagueEndGameIncome<&str>> {
    let (input, _) = tag("<br>The ").parse(input)?;
    let (input, league_name) = parse_terminated(" Silver Spire Lottery earned ").parse(input)?;
    let (input, tokens) = u32_separated.parse(input)?;
    let (input, _) = tag(" Tokens from Prosperity.").parse(input)?;

    Ok((
        input,
        LeagueEndGameIncome {
            league_name,
            tokens,
        },
    ))
}

pub fn end_game_tokens_s18(
    input: &str,
) -> IResult<
    '_,
    &str,
    (
        Vec<TeamEndGameIncome<&str>>,
        Option<LeagueEndGameIncome<&str>>,
    ),
> {
    let (input, to_team) =
        separated_list1(tag("<br>"), end_game_tokens_to_team_s18).parse(input)?;
    let (input, to_league) = opt(end_game_tokens_to_league_s18).parse(input)?;

    Ok((input, (to_team, to_league)))
}

fn end_game_tokens<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context(
        "End game tokens",
        alt((
            end_game_tokens_s13.map(
                |(winning_team, winning_team_income, losing_team, losing_team_income)| {
                    ParsedEventMessage::EndGameIncome {
                        winning_team,
                        winning_team_income,
                        losing_team,
                        losing_team_income,
                    }
                },
            ),
            end_game_tokens_s18.map(|(to_teams, to_league)| {
                ParsedEventMessage::SourcedEndGameIncome {
                    to_teams,
                    to_league,
                }
            }),
        )),
    )
}

fn weather_pollen<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let f = |input| {
        let (input, winning_emoji_team) = parse_terminated(" earned ").parse(input)?;
        let (_, winning_team) = emoji_team_eof(winning_emoji_team)?;
        let (input, winning_team_pollen) = u32.parse(input)?;
        let (input, _) = tag(" 🏵️. ").parse(input)?;

        let (input, losing_emoji_team) = parse_terminated(" earned ").parse(input)?;
        let (_, losing_team) = emoji_team_eof(losing_emoji_team)?;
        let (input, losing_team_pollen) = u32.parse(input)?;
        let (input, _) = tag(" 🏵️.").parse(input)?;

        Ok((
            input,
            ParsedEventMessage::WeatherPollen {
                winning_team,
                winning_team_pollen,
                losing_team,
                losing_team_pollen,
            },
        ))
    };

    context("Weather Pollen", f)
}

fn weather_solar_eclipse_countdown<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let f = |input| {
        let (input, _) = tag("⚫ The Solar Eclipse will reach Totality in ").parse(input)?;
        let (input, seconds_until_totality) = u32.parse(input)?;
        let (input, _) = tag(if seconds_until_totality == 1 {
            " second"
        } else {
            " seconds"
        })
        .parse(input)?;

        Ok((
            input,
            ParsedEventMessage::SolarEclipseCountdown {
                seconds_until_totality,
            },
        ))
    };

    context("Weather SolarEclipseCountdown", f)
}

fn weather_solar_eclipse<'parse, 'output: 'parse>(
    parsing_context: &'parse ParsingContext<'parse>,
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    let loom = |input| {
        let (input, _) =
            tag("⚫ The Solar Eclipse looms overhead. Players stop to gaze.").parse(input)?;
        Ok((input, ParsedEventMessage::SolarEclipseLooms))
    };

    let look = |input| {
        let (input, player_emoji_name) =
            parse_terminated(" looked at the Solar Eclipse for ").parse(input)?;
        let (_, player) = either_team_emoji_player_eof(parsing_context).parse(player_emoji_name)?;
        let (input, seconds_looked) = u32.parse(input)?;
        let (input, _) = tag(if seconds_looked == 1 {
            " second."
        } else {
            " seconds."
        })
        .parse(input)?;
        Ok((
            input,
            ParsedEventMessage::SolarEclipsePlayerLooked {
                player,
                seconds_looked,
            },
        ))
    };

    let eclipsed = |input| {
        let (input, player_emoji_name) = parse_terminated(" was ⚫ Eclipsed!").parse(input)?;
        let (_, player) = either_team_emoji_player_eof(parsing_context).parse(player_emoji_name)?;
        Ok((
            input,
            ParsedEventMessage::SolarEclipsePlayerEclipsed { player },
        ))
    };

    context("Weather SolarEclipse", alt((loom, look, eclipsed)))
}

fn weather_judgment<'parse, 'output: 'parse>(
) -> impl MyParser<'output, ParsedEventMessage<&'output str>> + 'parse {
    context("Weather Judgment", |input| {
        let (input, _) = tag("ROBO-UMP: \"LAW: ").parse(input)?;
        let (input, law) = parse_terminated(".\"").parse(input)?;
        Ok((input, ParsedEventMessage::JudgmentLaw { law }))
    })
}

#[cfg(test)]
mod test {
    use nom::{Finish, Parser};

    use crate::{
        enums::{Base, BaseNameVariant, Day, Distance, FairBallType, Place},
        nom_parsing::{shared::verify_player_name, ParsingContext},
        parsed_event::{EmojiTeam, PlacedPlayer, RunnerAdvance, RunnerOut},
        ParsedEventMessage, UnparsingContext,
    };

    #[test]
    fn jr_test() {
        let text = "Traci Rivers grounded into a double play, SS Ellen Updog to 2B Chalia Jr. to 1B Elena Karapetyan. Lance Green out at second base. Traci Rivers out at first base.";
        let parsing_context = ParsingContext {
            game_id: "68aab8a3318f19d301830b7c",
            event_log: &[],
            event_index: None,
            home_emoji_team: EmojiTeam {
                emoji: "",
                name: "",
            },
            away_emoji_team: EmojiTeam {
                emoji: "",
                name: "",
            },
            season: 5,
            day: None,
            pitcher_name: None,
        };

        assert_eq!(
            super::field(&parsing_context).parse(text),
            Ok((
                "",
                ParsedEventMessage::DoublePlayGrounded {
                    batter: "Traci Rivers",
                    fielders: vec![
                        PlacedPlayer {
                            place: Place::ShortStop,
                            name: "Ellen Updog"
                        },
                        PlacedPlayer {
                            place: Place::SecondBaseman,
                            name: "Chalia Jr."
                        },
                        PlacedPlayer {
                            place: Place::FirstBaseman,
                            name: "Elena Karapetyan"
                        }
                    ],
                    out_one: RunnerOut {
                        runner: "Lance Green",
                        base: BaseNameVariant::SecondBase
                    },
                    out_two: RunnerOut {
                        runner: "Traci Rivers",
                        base: BaseNameVariant::FirstBase
                    },
                    scores: Vec::new(),
                    advances: Vec::new(),
                    sacrifice: false,
                    ejection: None,
                    double_trouble: None,
                }
            ))
        );
    }

    #[test]
    fn bob_e_quiros() {
        let text = "Victor Rodriguez singles on a line drive to RF Bob E. Quiros. Myra Roussel to third base.";
        let parsing_context = ParsingContext {
            game_id: "68d5f3a3a4ec9a9adffeea83",
            event_log: &[],
            event_index: None,
            home_emoji_team: EmojiTeam {
                emoji: "",
                name: "",
            },
            away_emoji_team: EmojiTeam {
                emoji: "",
                name: "",
            },
            season: 5,
            day: None,
            pitcher_name: None,
        };

        assert_eq!(
            super::field(&parsing_context).parse(text),
            Ok((
                "",
                ParsedEventMessage::BatterToBase {
                    batter: "Victor Rodriguez",
                    distance: Distance::Single,
                    fair_ball_type: FairBallType::LineDrive,
                    fielder: PlacedPlayer {
                        name: "Bob E. Quiros",
                        place: Place::RightField
                    },
                    scores: vec![],
                    advances: vec![RunnerAdvance {
                        runner: "Myra Roussel",
                        base: Base::Third
                    }],
                    ejection: None
                }
            ))
        );
    }

    #[test]
    fn a_big_pile_of_dirt() {
        let text =
            "🔨 Springfield Just Just Justice vs 🪱 Cabo Verde Caecilians @ A Big Pile of Dirt";
        let parsing_context = ParsingContext {
            game_id: "68d62be1a4ec9a9adffeebaf",
            event_log: &[],
            event_index: None,
            home_emoji_team: EmojiTeam {
                emoji: "🪱",
                name: "Cabo Verde Caecilians",
            },
            away_emoji_team: EmojiTeam {
                emoji: "🔨",
                name: "Springfield Just Just Justice",
            },
            season: 5,
            day: None,
            pitcher_name: None,
        };

        assert_eq!(
            super::live_now(&parsing_context).parse(text),
            Ok((
                "",
                ParsedEventMessage::LiveNow {
                    away_team: parsing_context.away_emoji_team,
                    home_team: parsing_context.home_emoji_team,
                    stadium: Some("A Big Pile of Dirt"),
                    weather: None,
                }
            ))
        );
    }

    #[test]
    fn stanley_demir_i() {
        assert_eq!(
            verify_player_name("Stanley Demir I"),
            Ok(("", "Stanley Demir I"))
        )
    }

    #[test]
    fn dr_connor() {
        assert!(verify_player_name("Dr").is_err());
        assert!(verify_player_name("Dr. Connor").is_ok());
    }

    #[test]
    fn cecilia_st_galentines() {
        assert!(verify_player_name("Cecilia St").is_err());
        assert!(verify_player_name("Cecilia St. Galentines").is_ok());
    }

    #[test]
    fn weather_consumption_consumes() {
        let text = "🦡 Cool Tanner Consumes 14 bunches of grapes!<br>🧮 Yadier Valencia Consumes 19 bunches of grapes!<br>Score: 66 - 72";
        let context = ParsingContext {
            game_id: "69409776b5f71d23c819c208",
            event_log: &[],
            event_index: None,
            home_emoji_team: EmojiTeam {
                emoji: "🦡",
                name: "Durhamshire Badgers",
            },
            away_emoji_team: EmojiTeam {
                emoji: "🧮",
                name: "Dallas Instruments",
            },
            season: 9,
            day: Some(Day::Day(0)),
            pitcher_name: None,
        };
        super::weather_consumption_consumes(&context)
            .parse(text)
            .finish()
            .unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn weather_consumption_consumes_with_number_emoji() {
        let text = "4️⃣ Nap Nelson Consumes 22 Belgian waffles!<br>☠️ Loopy Fujii Consumes 11 Belgian waffles!<br>Score: 54 - 36";
        let context = ParsingContext {
            game_id: "6941d6928f4b689f46bfdeed",
            event_log: &[],
            event_index: None,
            home_emoji_team: EmojiTeam {
                emoji: "4️⃣",
                name: "Monroeville Objective Objects",
            },
            away_emoji_team: EmojiTeam {
                emoji: "☠️",
                name: "Batman Dead Parents",
            },
            season: 9,
            day: Some(Day::Day(0)),
            pitcher_name: None,
        };
        super::weather_consumption_consumes(&context)
            .parse(text)
            .finish()
            .unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn weird_round_trip_failure() {
        let text = "Lincoln Hwang flies out to P Dizzy Pereira. Luna Ren to second base. <strong>Perfect catch!</strong>";
        let parsing_context = ParsingContext {
            game_id: "694657ad277e53871c0f855b",
            event_log: &[],
            event_index: Some(14),
            home_emoji_team: EmojiTeam {
                emoji: "👩‍❤️‍💋‍👩",
                name: "Eden Ultimate Room Mates",
            },
            away_emoji_team: EmojiTeam {
                emoji: "🌌",
                name: "Providence Astronomers",
            },
            season: 9,
            day: Some(Day::Day(106)),
            pitcher_name: None,
        };
        let (_, event) = super::field(&parsing_context).parse(text).unwrap();

        let unparsing_context = UnparsingContext {
            season: 9,
            day: Some(Day::Day(106)),
            away_emoji_team: EmojiTeam {
                emoji: "🌌",
                name: "Providence Astronomers",
            },
            home_emoji_team: EmojiTeam {
                emoji: "👩‍❤️‍💋‍👩",
                name: "Eden Ultimate Room Mates",
            },
        };

        assert_eq!(text, event.unparse(unparsing_context, Some(14)));
    }
}
