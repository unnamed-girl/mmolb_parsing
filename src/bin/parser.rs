use clap::{Parser, ValueEnum};
use mmolb_parsing::{
    enums::FoulType,
    player::Player,
    player_feed::{parse_player_feed_event, PlayerFeed},
    process_event,
    team::Team,
    team_feed::{parse_team_feed_event, TeamFeed},
    Game, ParsedEventMessage,
};
use serde::{de::IntoDeserializer, Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Write},
    path::Path,
};

use mmolb_parsing::feed_event::FeedEvent;
use mmolb_parsing::parsed_event::{ContainResult, PartyDurabilityLoss, WitherResult};
use mmolb_parsing::player_feed::ParsedPlayerFeedEventText;
use mmolb_parsing::team_feed::ParsedTeamFeedEventText;
use mmolb_parsing::time::Time;
use reqwest::blocking::Client;
use strum::IntoDiscriminant;
use tracing::{info, span::EnteredSpan, Level};
use tracing_subscriber::{fmt::writer::MakeWriterExt, layer::SubscriberExt};

#[derive(Serialize, Deserialize)]
pub struct FreeCashewResponse<T> {
    pub items: Vec<T>,
    pub next_page: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct EntityResponse<T> {
    pub kind: String,
    pub entity_id: String,
    pub valid_from: String,
    pub valid_to: Option<String>,
    pub data: T,
}

#[derive(Serialize, Deserialize)]
pub struct FeedEventResponse<T> {
    pub event_id: String,
    pub subject_type: String,
    pub subject_id: String,
    pub timestamp: String,
    pub data: T,
}

#[derive(Serialize, Deserialize)]
pub enum EitherResponse<T> {
    // Unfortunately serde sees this as a 1-tuple, meaning if we try to use
    // untagged it will fail because it doesn't match the 1-tuple, it matches
    // the thing inside it. #[serde(transparent)] allows solving this problem
    // in other contexts but doesn't appear to be supported in this context.
    Entity(EntityResponse<T>),
    FeedEvent(FeedEventResponse<T>),
}

#[derive(Serialize, Deserialize)]
pub struct CasheGameInfo {
    game_id: String,
    state: String,
    season: u8,
    day: u16,
    home_team_id: String,
    away_team_id: String,
}

#[derive(Parser, Debug)]
struct Args {
    /// One or more ids (comma separated)
    #[arg(long)]
    id: Option<String>,

    /// The page to start at.
    #[arg(long)]
    start_page: Option<String>,

    #[clap(long, action)]
    no_round_trip: bool,

    #[clap(long, action)]
    no_path_to_error: bool,

    #[clap(short, long, action)]
    refetch: bool,

    #[clap(short, long, action)]
    verbose: bool,
    #[clap(long)]
    with_max_level: Option<Level>,

    #[clap(long, action)]
    desc: bool,
    #[clap(long)]
    after: Option<String>,
    #[clap(long)]
    before: Option<String>,

    #[clap(long, default_value = "game")]
    kind: Kind,

    /// Grab from cashews' /versions endpoint instead of /entities
    #[clap(long, action)]
    versions: bool,

    /// Use https://cheapcashews.beiju.me instead of real cashews
    #[clap(long, action)]
    beiju: bool,

    /// When a new combination of fields for an event is seen, save it to the given file. Also loads
    /// the current list from that file.
    ///
    /// Exclusive to games right now.
    #[clap(long)]
    export_event_variants: Option<String>,

    #[clap(long)]
    count: Option<u32>,

    /// Remove text formatting for errors, so that piping stderr is more useful
    #[clap(long, action)]
    no_ansi: bool,

    #[clap(long)]
    output_folder: Option<String>,
}

#[derive(ValueEnum, Clone, Default, Debug, Copy, PartialEq, Eq)]
enum Kind {
    #[default]
    Game,
    Team,
    Player,
    PlayerFeed,
    TeamFeed,
    GameFeed,
    Time,
    TeamEvent,
    PlayerEvent,
}

impl Kind {
    fn as_chron_kind(&self) -> &'static str {
        match self {
            Kind::Game => "game",
            Kind::Team => "team",
            Kind::Player => "player",
            Kind::PlayerFeed => "player_feed",
            Kind::TeamFeed => "team_feed",
            Kind::GameFeed => "game_feed",
            Kind::Time => "time",
            Kind::TeamEvent => "team", // for feed_event api, this is subject_type
            Kind::PlayerEvent => "player", // for feed_event api, this is subject_type
        }
    }

    fn is_single_feed_event(&self) -> bool {
        match self {
            Kind::TeamEvent | Kind::PlayerEvent => true,
            _ => false,
        }
    }
}

struct Fetch<'a> {
    client: &'a Client,
    endpoint: &'a str,
    kind: &'static str,
    extra: String,
    next_page: Option<String>,
    complete: bool,
}

impl<'a> Fetch<'a> {
    fn new(
        client: &'a Client,
        endpoint: &'a str,
        kind: Kind,
        extra: String,
        start_page: Option<String>,
    ) -> Self {
        Self {
            client,
            endpoint,
            kind: kind.as_chron_kind(),
            extra,
            next_page: start_page,
            complete: false,
        }
    }
}

impl Iterator for Fetch<'_> {
    type Item = Vec<EitherResponse<Box<serde_json::value::RawValue>>>;
    fn next(&mut self) -> Option<Self::Item> {
        let Fetch {
            client,
            endpoint,
            kind,
            extra,
            next_page,
            complete,
        } = self;
        if *complete {
            return None;
        }
        let url = match next_page {
            Some(page) => format!("{endpoint}?kind={kind}{extra}&page={page}"),
            None => format!("{endpoint}?kind={kind}{extra}"),
        };

        info!("Fetching {kind}s from cashews page {next_page:?}");
        let response = client.get(url).send().unwrap().error_for_status().unwrap();
        info!("{response:?}");
        let response = serde_json::from_reader::<
            _,
            FreeCashewResponse<EitherResponse<Box<serde_json::value::RawValue>>>,
        >(response)
        .unwrap();
        info!(
            "{} {kind}s fetched from cashews page {next_page:?}",
            response.items.len()
        );

        self.next_page = response.next_page;
        if self.next_page.is_none() {
            self.complete = true;
        }

        Some(response.items)
    }
}

fn main() {
    let args = Args::parse();

    let err_layer = tracing_subscriber::fmt::Layer::new()
        .with_ansi(!args.no_ansi)
        .with_writer(std::io::stderr.with_max_level(Level::ERROR));

    let stdout_layer = tracing_subscriber::fmt::Layer::new()
        .with_writer(
            std::io::stdout
                .with_max_level(args.with_max_level.unwrap_or(Level::INFO))
                .with_min_level(Level::WARN),
        )
        .with_ansi(!args.no_ansi);

    let collector = tracing_subscriber::registry()
        .with(err_layer)
        .with(stdout_layer);

    let guard = tracing::subscriber::set_global_default(collector);

    let endpoint = if args.beiju {
        "https://cheapcashews.beiju.me/chron/v0"
    } else {
        "https://freecashe.ws/api/chron/v0"
    };
    let endpoint = if args.kind.is_single_feed_event() {
        format!("{endpoint}/feed_events")
    } else if args.versions {
        format!("{endpoint}/versions")
    } else {
        format!("{endpoint}/entities")
    };

    let mut event_variants: Option<HashSet<String>> = None;

    if let Some(f) = &args.export_event_variants {
        if Path::new(f).exists() {
            let mut text = String::new();
            let mut file = File::open(f).unwrap();
            file.read_to_string(&mut text).unwrap();
            let variants = text
                .lines()
                .map(|s| s.split("###").next().unwrap())
                .map(str::to_string)
                .collect();
            event_variants = Some(variants);
        }
    }

    let func = get_func();

    if let Some(id) = &args.id {
        let kind = args.kind.as_chron_kind();
        let client = Client::builder().timeout(None).build().unwrap();
        let url = if args.kind.is_single_feed_event() {
            format!("{endpoint}?subject_type={kind}&event_id={id}")
        } else {
            format!("{endpoint}?kind={kind}&id={id}")
        };

        let json_str = client
            .get(url)
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .unwrap();
        let des = &mut serde_json::Deserializer::from_str(&json_str);
        let entities_obj = if args.kind.is_single_feed_event() {
            let entities_obj: FreeCashewResponse<
                FeedEventResponse<Box<serde_json::value::RawValue>>,
            > = serde_path_to_error::deserialize(des).unwrap();
            FreeCashewResponse {
                items: entities_obj
                    .items
                    .into_iter()
                    .map(|e| EitherResponse::FeedEvent(e))
                    .collect(),
                next_page: entities_obj.next_page,
            }
        } else {
            let entities_obj: FreeCashewResponse<EntityResponse<Box<serde_json::value::RawValue>>> =
                serde_path_to_error::deserialize(des).unwrap();
            FreeCashewResponse {
                items: entities_obj
                    .items
                    .into_iter()
                    .map(|e| EitherResponse::Entity(e))
                    .collect(),
                next_page: entities_obj.next_page,
            }
        };
        let entities = entities_obj.items;

        if entities.is_empty() {
            tracing::error!("Didn't find any entities");
        }
        for entity in entities.into_iter() {
            func(&args, entity, true, event_variants.as_mut());
        }
        return;
    }

    let after = args
        .after
        .as_ref()
        .map(|after| format!("&after={after}"))
        .unwrap_or_default();
    let before = args
        .before
        .as_ref()
        .map(|before| format!("&before={before}"))
        .unwrap_or_default();
    let desc = if args.desc { "&order=desc" } else { "" };
    let count = args.count.unwrap_or(1000);
    let extra = format!("{after}{before}{desc}&count={count}");

    let client = Client::new();

    let fetch = Fetch::new(
        &client,
        &endpoint,
        args.kind,
        extra,
        args.start_page.clone(),
    );

    for games in fetch {
        let last = games.len().max(1) - 1;
        for (i, game) in games.into_iter().enumerate() {
            func(&args, game, i == last, event_variants.as_mut())
        }
    }
    drop(guard);
}

fn get_func<'a, 'b>() -> impl Fn(
    &'a Args,
    EitherResponse<Box<serde_json::value::RawValue>>,
    bool,
    Option<&'b mut HashSet<String>>,
) + 'a {
    |args: &Args, response, progress_report, event_variants| match args.kind {
        Kind::Game => ingest(response, args, progress_report, event_variants, game_inner),
        Kind::Team => ingest(response, args, progress_report, event_variants, team_inner),
        Kind::Player => ingest(
            response,
            args,
            progress_report,
            event_variants,
            player_inner,
        ),
        Kind::PlayerFeed => ingest(
            response,
            args,
            progress_report,
            event_variants,
            player_feed_inner,
        ),
        Kind::TeamFeed => ingest(
            response,
            args,
            progress_report,
            event_variants,
            team_feed_inner,
        ),
        Kind::GameFeed => todo!(),
        Kind::Time => ingest(response, args, progress_report, event_variants, time_inner),
        Kind::TeamEvent => ingest(
            response,
            args,
            progress_report,
            event_variants,
            team_event_inner,
        ),
        Kind::PlayerEvent => ingest(
            response,
            args,
            progress_report,
            event_variants,
            player_event_inner,
        ),
    }
}

fn ingest<T: for<'a> Deserialize<'a> + Serialize>(
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    progress_report: bool,
    event_variants: Option<&mut HashSet<String>>,
    inner_checks: impl Fn(
        T,
        EitherResponse<Box<serde_json::value::RawValue>>,
        &Args,
        Option<&mut HashSet<String>>,
    ) -> EnteredSpan,
) {
    let (entity_id, valid_from, data) = match &response {
        EitherResponse::Entity(e) => (&e.entity_id, &e.valid_from, e.data.as_ref()),
        EitherResponse::FeedEvent(e) => (&e.event_id, &e.timestamp, e.data.as_ref()),
    };

    let _ingest_guard = tracing::span!(
        Level::INFO,
        "Entity Ingest",
        entity_id = entity_id,
        valid_from = valid_from,
    )
    .entered();

    let entity: T = if !args.no_path_to_error {
        let des = data.into_deserializer();
        serde_path_to_error::deserialize(des)
            .map_err(|e| format!("Failed to deserialize {}, {e}", entity_id))
            .expect(&entity_id)
    } else {
        T::deserialize(data.into_deserializer())
            .map_err(|e| format!("Failed to deserialize {}, {e:?}", entity_id))
            .expect(&entity_id)
    };

    let valid_from = valid_from.clone();

    if !args.no_round_trip {
        let data = serde_json::Value::deserialize(data.into_deserializer()).unwrap();
        let round_tripped = serde_json::to_value(&entity).unwrap();

        let diff = serde_json_diff::values(data, round_tripped);
        if let Some(diff) = diff {
            tracing::warn!(
                "round trip failed. Diff: {}",
                serde_json::to_string(&diff).unwrap()
            );
        }
    }

    let span = inner_checks(entity, response, args, event_variants);

    if progress_report {
        tracing::info!("Reached {}", valid_from);
    }

    drop(span);
}

fn time_inner(
    _time: Time,
    _response: EitherResponse<Box<serde_json::value::RawValue>>,
    _args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    // Nothing else to do, for now...
    tracing::span!(Level::INFO, "Time").entered()
}

fn player_inner(
    player: Player,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _player_span_guard = tracing::span!(
        Level::INFO,
        "Player",
        name = if let Ok(Some(suffix)) = &player.suffix {
            format!("{} {} {suffix}", player.first_name, player.last_name)
        } else {
            format!("{} {}", player.first_name, player.last_name)
        }
    )
    .entered();

    let EitherResponse::Entity(response) = response else {
        tracing::error!("Player response must be an Entity");
        return _player_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.entity_id)).unwrap());

    for event in player.feed.unwrap_or_default() {
        let _event_span_guard = tracing::span!(
            Level::INFO,
            "Feed Event",
            season = event.season,
            day = format!("{:?}", event.day),
            timestamp = event.timestamp.to_string(),
            r#type = format!("{:?}", event.event_type),
            message = event.text
        )
        .entered();

        let parsed_text = parse_player_feed_event(&event);
        if tracing::enabled!(Level::WARN) {
            let unparsed = parsed_text.unparse(&event);
            if event.text != unparsed {
                tracing::warn!(
                    "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                    event.text,
                    unparsed
                );
            }
        }

        if args.verbose {
            info!("{:?} ({})", parsed_text, event.text);
        }

        if let Some(f) = &mut output {
            writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
        }

        drop(_event_span_guard);
    }
    _player_span_guard
}

fn team_inner(
    team: Team,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _team_span_guard = tracing::span!(Level::INFO, "Team", name = team.name).entered();

    let EitherResponse::Entity(response) = response else {
        tracing::error!("Team response must be an Entity");
        return _team_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.entity_id)).unwrap());

    for event in team.feed.unwrap_or_default() {
        let _event_span_guard = tracing::span!(
            Level::INFO,
            "Feed Event",
            season = event.season,
            day = format!("{:?}", event.day),
            timestamp = event.timestamp.to_string(),
            r#type = format!("{:?}", event.event_type),
            message = format!("{:?}", event.text)
        )
        .entered();

        let parsed_text = parse_team_feed_event(&event);
        if tracing::enabled!(Level::WARN) {
            let unparsed = parsed_text.unparse(&event);
            if event.text != unparsed {
                tracing::warn!(
                    "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                    event.text,
                    unparsed
                );
            }
        }

        if args.verbose {
            info!("{:?} ({})", parsed_text, event.text);
        }

        if let Some(f) = &mut output {
            writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
        }

        drop(_event_span_guard);
    }

    _team_span_guard
}

fn game_inner(
    game: Game,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    mut event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _game_guard = tracing::span!(
        Level::INFO,
        "Game",
        season = game.season,
        day = format!("{:?}", game.day),
        scale = format!("{:?}", game.league_scale)
    )
    .entered();

    let EitherResponse::Entity(response) = response else {
        tracing::error!("Game response must be an Entity");
        return _game_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.entity_id)).unwrap());
    let mut event_variants_file = args
        .export_event_variants
        .as_ref()
        .map(|f| File::options().append(true).open(f).unwrap());

    for event in &game.event_log {
        let _event_span_guard = tracing::span!(
            Level::INFO,
            "Event",
            index = event.index,
            r#type = format!("{:?}", event.event),
            message = event.message
        )
        .entered();

        let parsed_event_message = process_event(event, &game, &response.entity_id);
        if tracing::enabled!(Level::WARN) {
            let unparsed = parsed_event_message.unparse(&game, event.index);
            if event.message != unparsed {
                tracing::warn!(
                    "Event round trip failure expected:\n'{}'\nGot:\n'{}'",
                    event.message,
                    unparsed
                );
            }
        }

        if args.verbose {
            info!("{:?} ({})", parsed_event_message, event.message);
        }

        if let Some(ref mut f) = event_variants_file {
            let checked = check(&parsed_event_message);
            // SAFETY: we're single threaded and we later use `let _ = event_variants_ref` to stop holding onto the reference.
            // todo: do this literally any other way
            let event_variants_ref = event_variants.as_mut().unwrap();
            if !event_variants_ref.contains(&checked) {
                writeln!(
                    f,
                    "{checked}###{}?event={}",
                    response.entity_id,
                    event.index.map(|n| n as i32).unwrap_or(-1)
                )
                .unwrap();

                event_variants_ref.insert(checked);
            }

            let _ = event_variants_ref; // stops us from accidentally holding onto a copy of a mutable reference
        }

        if let Some(f) = &mut output {
            writeln!(
                f,
                "{}",
                serde_json::to_string(&parsed_event_message).unwrap()
            )
            .unwrap();
        }

        drop(_event_span_guard);
    }
    _game_guard
}

fn player_feed_inner(
    feed: PlayerFeed,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _player_feed_span_guard = tracing::span!(Level::INFO, "Player Feed").entered();

    let EitherResponse::Entity(response) = response else {
        tracing::error!("Player feed response must be an Entity. (Note: Player feed is different from player event)");
        return _player_feed_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.entity_id)).unwrap());

    for event in feed.feed {
        let _event_span_guard = tracing::span!(
            Level::INFO,
            "Feed Event",
            season = event.season,
            day = format!("{:?}", event.day),
            timestamp = event.timestamp.to_string(),
            r#type = format!("{:?}", event.event_type),
            message = event.text
        )
        .entered();

        let parsed_text = parse_player_feed_event(&event);
        if tracing::enabled!(Level::WARN) {
            let unparsed = parsed_text.unparse(&event);
            if event.text != unparsed {
                tracing::warn!(
                    "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                    event.text,
                    unparsed
                );
            }
        }

        if args.verbose {
            info!("{:?} ({})", parsed_text, event.text);
        }

        if let Some(f) = &mut output {
            writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
        }

        drop(_event_span_guard);
    }
    _player_feed_span_guard
}

fn team_feed_inner(
    feed: TeamFeed,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _team_feed_span_guard = tracing::span!(Level::INFO, "Team Feed").entered();

    let EitherResponse::Entity(response) = response else {
        tracing::error!(
            "Team feed response must be an Entity. (Note: Team feed is different from team event)"
        );
        return _team_feed_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.entity_id)).unwrap());

    for event in feed.feed {
        let _event_span_guard = tracing::span!(
            Level::INFO,
            "Feed Event",
            season = event.season,
            day = format!("{:?}", event.day),
            timestamp = event.timestamp.to_string(),
            r#type = format!("{:?}", event.event_type),
            message = event.text
        )
        .entered();

        let parsed_text = parse_team_feed_event(&event);
        if tracing::enabled!(Level::WARN) {
            let unparsed = parsed_text.unparse(&event);
            if event.text != unparsed {
                tracing::warn!(
                    "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                    event.text,
                    unparsed
                );
            }
        }

        if args.verbose {
            info!("{:?} ({})", parsed_text, event.text);
        }

        if let Some(f) = &mut output {
            writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
        }

        drop(_event_span_guard);
    }
    _team_feed_span_guard
}

fn team_event_inner(
    event: FeedEvent,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _team_event_span_guard = tracing::span!(Level::INFO, "Team Feed Event").entered();

    let EitherResponse::FeedEvent(response) = response else {
        tracing::error!("Team event response must be a Feed Event. (Note: Team event is different from team feed)");
        return _team_event_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.event_id)).unwrap());

    let parsed_text = parse_team_feed_event(&event);
    if let ParsedTeamFeedEventText::ParseError { error, text: _ } = &parsed_text {
        tracing::error!("Feed event parse failed: {error:?}")
    }

    if tracing::enabled!(Level::WARN) {
        let unparsed = parsed_text.unparse(&event);
        if event.text != unparsed {
            tracing::warn!(
                "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                event.text,
                unparsed
            );
        }
    }

    if args.verbose {
        info!("{:?} ({})", parsed_text, event.text);
    }

    if let Some(f) = &mut output {
        writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
    }
    _team_event_span_guard
}

fn player_event_inner(
    event: FeedEvent,
    response: EitherResponse<Box<serde_json::value::RawValue>>,
    args: &Args,
    _event_variants: Option<&mut HashSet<String>>,
) -> EnteredSpan {
    let _player_event_span_guard = tracing::span!(Level::INFO, "Player Feed Event").entered();

    let EitherResponse::FeedEvent(response) = response else {
        tracing::error!("Player event response must be a Feed Event. (Note: Player event is different from player feed)");
        return _player_event_span_guard;
    };

    let mut output = args
        .output_folder
        .as_ref()
        .map(|folder| File::create(format!("{folder}/{}.json", response.event_id)).unwrap());

    let parsed_text = parse_player_feed_event(&event);
    if let ParsedPlayerFeedEventText::ParseError { error, text: _ } = &parsed_text {
        tracing::error!("Feed event parse failed: {error:?}")
    }
    if tracing::enabled!(Level::WARN) {
        let unparsed = parsed_text.unparse(&event);
        if event.text != unparsed {
            tracing::warn!(
                "Feed event round trip failure expected:\n'{}'\nGot:\n'{}'",
                event.text,
                unparsed
            );
        }
    }

    if args.verbose {
        info!("{:?} ({})", parsed_text, event.text);
    }

    if let Some(f) = &mut output {
        writeln!(f, "{}", serde_json::to_string(&parsed_text).unwrap()).unwrap();
    }
    _player_event_span_guard
}

fn check<S>(event: &ParsedEventMessage<S>) -> String {
    let discriminant_name = event.discriminant().to_string();
    let unique = match event {
        ParsedEventMessage::ParseError {
            error: _,
            message: _,
        } => "".to_string(),
        ParsedEventMessage::KnownBug { bug } => {
            format!("Bug: {}", bug.discriminant())
        }
        ParsedEventMessage::LiveNow {
            away_team: _,
            home_team: _,
            stadium,
            weather,
        } => {
            format!(
                "Stadium: {}, weather: {}",
                stadium.is_some(),
                weather.is_some()
            )
        }
        ParsedEventMessage::PitchingMatchup {
            away_team: _,
            home_team: _,
            home_pitcher: _,
            away_pitcher: _,
        } => "".to_string(),
        ParsedEventMessage::Lineup {
            side,
            manager_name,
            players,
        } => {
            format!(
                "Side: {side}, manager_name: {}, player_count: {}",
                manager_name.is_some(),
                players.len()
            )
        }
        ParsedEventMessage::PlayBall => "".to_string(),
        ParsedEventMessage::GameOver { message } => format!("Message: {message}"),
        ParsedEventMessage::Recordkeeping {
            winning_team: _,
            losing_team: _,
            winning_score: _,
            losing_score: _,
        } => "".to_string(),
        ParsedEventMessage::InningStart {
            number,
            side,
            batting_team: _,
            automatic_runner,
            pitcher_status,
        } => {
            format!(
                "number: {number}, side: {side}, automatic_runner: {}, pitcher_status: {:?}",
                automatic_runner.is_some(),
                pitcher_status.as_ref().map(|status| status.discriminant())
            )
        }
        ParsedEventMessage::NowBatting {
            batter: _,
            stats,
            player_swept_away,
        } => {
            format!(
                "stats: {}, player_swept_away: {}",
                stats.discriminant(),
                player_swept_away.is_some()
            )
        }
        ParsedEventMessage::InningEnd { number, side } => {
            format!("number: {number}, side: {side}")
        }
        ParsedEventMessage::MoundVisit {
            manager_name,
            team: _,
            mound_visit_type,
        } => {
            format!(
                "manager_name: {}, type: {}",
                manager_name.is_some(),
                mound_visit_type
            )
        }
        ParsedEventMessage::PitcherRemains {
            remaining_pitcher: _,
        } => "".to_string(),
        ParsedEventMessage::PitcherSwap {
            leaving_pitcher_emoji,
            leaving_pitcher: _,
            arriving_pitcher_emoji,
            arriving_pitcher_place,
            arriving_pitcher_name: _,
        } => {
            format!(
                "leaving_pitcher_emoji: {}, arriving_pitcher_emoji: {}, arriving_pitcher_place: {}",
                leaving_pitcher_emoji.is_some(),
                arriving_pitcher_emoji.is_some(),
                arriving_pitcher_place.is_some()
            )
        }
        ParsedEventMessage::Ball {
            steals,
            count: _,
            cheer,
            aurora_photos,
            ejection,
            door_prizes,
            wither,
            efflorescence,
            assassinations,
            temporary_corruption,
            wither_eruption,
        } => {
            format!(
                "steals: {}, cheer: {}, aurora_photos: {}, ejection: {}, door_prizes: {}, wither: {}, efflorescence: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                steals.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                ejection.is_some(),
                door_prizes.len(),
                wither.is_some(),
                efflorescence.len(),
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::Strike {
            strike,
            steals,
            count: _,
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
        } => {
            format!(
                "strike: {strike}, steals: {}, cheer: {}, aurora_photos: {}, ejection: {}, door_prizes: {}, wither: {}, efflorescence: {}, surprise_strike: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                steals.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                ejection.is_some(),
                door_prizes.len(),
                wither.is_some(),
                efflorescence.len(),
                surprise_strike,
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::Foul {
            foul,
            steals,
            count: _,
            cheer,
            aurora_photos,
            door_prizes,
            wither,
            efflorescence,
            assassinations,
            temporary_corruption,
            wither_eruption,
        } => {
            format!(
                "foul: {foul}, steals: {}, cheer: {}, aurora_photos: {}, door_prizes: {}, wither: {}, efflorescence: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                steals.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                door_prizes.len(),
                wither.is_some(),
                efflorescence.len(),
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::Walk {
            batter: _,
            scores,
            advances: _,
            cheer,
            aurora_photos,
            ejection,
            wither,
            assassinations,
            temporary_corruption,
            wither_eruption,
        } => {
            format!(
                "scores: {}, cheer: {}, aurora_photos: {}, ejection: {}, wither: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                scores.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                ejection.is_some(),
                wither.is_some(),
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::HitByPitch {
            batter: _,
            scores,
            advances: _,
            cheer,
            aurora_photos,
            ejection,
            door_prizes,
            wither,
            efflorescence,
            temporary_corruption,
        } => {
            format!(
                "scores: {}, cheer: {}, aurora_photos: {}, ejection: {}, door_prizes: {}, wither: {}, efflorescence: {}, temporary_corruption: {}",
                scores.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                ejection.is_some(),
                door_prizes.len(),
                wither.is_some(),
                efflorescence.len(),
                temporary_corruption.is_some(),
            )
        }
        ParsedEventMessage::FairBall {
            batter: _,
            fair_ball_type,
            destination,
            cheer,
            aurora_photos,
            door_prizes,
            efflorescence,
            assassinations,
            temporary_corruption,
            wither_eruption,
        } => {
            format!(
                "fair_ball_type: {fair_ball_type}, destination: {destination}, cheer: {}, aurora_photos: {}, door_prizes: {}, efflorescence: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                cheer.is_some(),
                aurora_photos.is_some(),
                door_prizes.len(),
                efflorescence.len(),
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::StrikeOut {
            foul,
            batter: _,
            strike,
            steals,
            cheer,
            aurora_photos,
            ejection,
            wither,
            assassinations,
            temporary_corruption,
            wither_eruption,
        } => {
            format!(
                "foul: {}, strike: {strike}, steals: {}, cheer: {}, aurora_photos: {}, ejection: {}, wither: {}, assassinations: {}, temporary_corruption: {}, wither_eruption: {}",
                foul.as_ref().map(FoulType::to_string).unwrap_or_else(|| "False".to_string()),
                steals.len(),
                cheer.is_some(),
                aurora_photos.is_some(),
                ejection.is_some(),
                wither.is_some(),
                assassinations.len(),
                temporary_corruption.is_some(),
                wither_eruption.is_some(),
            )
        }
        ParsedEventMessage::BatterToBase {
            batter: _,
            distance,
            fair_ball_type,
            fielder: _,
            scores,
            advances,
            ejection,
        } => {
            format!("distance: {distance}, fair_ball_type: {fair_ball_type}, scores: {}, advances: {}, ejection: {}", scores.len(), advances.len(), ejection.is_some())
        }
        ParsedEventMessage::HomeRun {
            batter: _,
            fair_ball_type,
            destination,
            scores,
            grand_slam,
            ejection,
        } => {
            format!("fair_ball_type: {fair_ball_type}, destination: {destination}, grand_slam: {grand_slam}, scores: {}, ejection: {}", scores.len(), ejection.is_some())
        }
        ParsedEventMessage::CaughtOut {
            batter: _,
            fair_ball_type,
            caught_by: _,
            scores,
            advances,
            sacrifice,
            perfect,
            ejection,
            jetpack,
        } => {
            format!("fair_ball_type: {fair_ball_type}, sacrifice: {sacrifice}, perfect: {perfect}, scores: {}, advances: {}, ejection: {}, jetpack: {jetpack}", scores.len(), advances.len(), ejection.is_some())
        }
        ParsedEventMessage::GroundedOut {
            batter: _,
            fielders,
            scores,
            advances,
            amazing,
            ejection,
            assassinations,
        } => {
            format!(
                "fielders: {}, amazing: {amazing}, scores: {}, advances: {}, ejection: {}, assassinations: {}",
                fielders.len(),
                scores.len(),
                advances.len(),
                ejection.is_some(),
                assassinations.len(),
            )
        }
        ParsedEventMessage::ForceOut {
            batter: _,
            fielders,
            fair_ball_type: _,
            out: _,
            scores,
            advances,
            ejection,
        } => {
            format!(
                "fielders: {}, scores: {}, advances: {}, ejection: {}",
                fielders.len(),
                scores.len(),
                advances.len(),
                ejection.is_some()
            )
        }
        ParsedEventMessage::ReachOnFieldersChoice {
            batter: _,
            fielders,
            result,
            scores,
            advances,
            ejection,
        } => {
            format!(
                "fielders: {}, result: {}, scores: {}, advances: {}, ejection: {}",
                fielders.len(),
                result.discriminant(),
                scores.len(),
                advances.len(),
                ejection.is_some()
            )
        }
        ParsedEventMessage::DoublePlayGrounded {
            batter: _,
            fielders,
            out_one: _,
            out_two: _,
            scores,
            advances,
            sacrifice,
            ejection,
            double_trouble,
        } => {
            format!(
                "fielders: {}, sacrifice: {sacrifice}, scores: {}, advances: {}, ejection: {}, double_trouble: {}",
                fielders.len(),
                scores.len(),
                advances.len(),
                ejection.is_some(),
                double_trouble.is_some(),
            )
        }
        ParsedEventMessage::DoublePlayCaught {
            batter: _,
            fair_ball_type,
            fielders,
            out_two: _,
            scores,
            advances,
            ejection,
            double_trouble,
        } => {
            format!(
                "fielders: {}, fair_ball_type: {fair_ball_type}, scores: {}, advances: {}, ejection: {}, double_trouble: {}",
                fielders.len(),
                scores.len(),
                advances.len(),
                ejection.is_some(),
                double_trouble.is_some(),
            )
        }
        ParsedEventMessage::ReachOnFieldingError {
            batter: _,
            fielder: _,
            error,
            scores,
            advances,
            ejection,
        } => {
            format!(
                "error: {error}, scores: {}, advances: {}, ejection: {}",
                scores.len(),
                advances.len(),
                ejection.is_some()
            )
        }
        ParsedEventMessage::WeatherDelivery { delivery: _ } => "".to_string(),
        ParsedEventMessage::FallingStar { player_name: _ } => "".to_string(),
        ParsedEventMessage::FallingStarOutcome {
            deflection,
            player_name: _,
            outcome,
        } => {
            format!(
                "deflection: {}, outcome: {}",
                deflection.is_some(),
                outcome.discriminant()
            )
        }
        ParsedEventMessage::WeatherShipment { deliveries } => {
            format!("deliveries: {}", deliveries.len())
        }
        ParsedEventMessage::WeatherSpecialDelivery { delivery: _ } => "".to_string(),
        ParsedEventMessage::Balk {
            pitcher: _,
            balk_reason: _,
            scores,
            advances,
        } => {
            format!("scores: {}, advances: {}", scores.len(), advances.len())
        }
        ParsedEventMessage::WeatherProsperity {
            home_income: _,
            away_income: _,
        } => "".to_string(),
        ParsedEventMessage::PhotoContest {
            winning_team: _,
            winning_tokens: _,
            winning_player: _,
            winning_score: _,
            losing_team: _,
            losing_tokens: _,
            losing_player: _,
            losing_score: _,
        } => "".to_string(),
        ParsedEventMessage::Party {
            pitcher_name: _,
            pitcher_amount_gained: _,
            pitcher_attribute: _,
            batter_name: _,
            batter_amount_gained: _,
            batter_attribute: _,
            durability_loss,
        } => {
            format!(
                "durability loss: {}",
                match durability_loss {
                    PartyDurabilityLoss::Both(_) => "both",
                    PartyDurabilityLoss::OneProtected { .. } => "one",
                }
            )
        }
        ParsedEventMessage::WeatherReflection { team: _ } => "()".to_string(),
        ParsedEventMessage::WeatherWither {
            team_emoji: _,
            player: _,
            corrupted,
            contained,
        } => {
            format!(
                "corrupted: {}, contained: {}",
                match corrupted {
                    WitherResult::Resisted => "false",
                    WitherResult::ResistedEffloresced => "false_effloresced",
                    WitherResult::ResistedImmune => "false_immune",
                    WitherResult::Corrupted => "true",
                },
                match contained {
                    ContainResult::NoContain => "none",
                    ContainResult::SuccessfulContain { .. } => "success",
                    ContainResult::FailedContain { .. } => "failure",
                }
            )
        }
        ParsedEventMessage::LinealBeltTransfer {
            claimed_by: _,
            claimed_from: _,
        } => "()".to_string(),
        _ => unimplemented!("add the new event here before trying this"),
    };

    format!("{discriminant_name} ({unique})")
}
