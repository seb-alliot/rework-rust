//! The board, worked out and shown.
use std::collections::HashMap;

use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{bracket, language, refused};
use crate::{
    data_of, event_not_found,
    tournament::bracket::{Entrant, SignedUp, Stored, Tournament},
};
use base_discord_people::identities::{self, Identity};
use base_web::response::Failure;
use entities_community_life::{
    custom_event_registration as registration,
    event::{self, EventType},
    event_tournament_match as played,
};
use guild_core::access::InGuild;

const AVATAR_SIZE: u16 = 128;

/// The registrations and the matches of an event.
type Entries = (Vec<registration::Model>, Vec<played::Model>);

/// A tournament with those who signed up, the first first, and its scores.
pub(super) struct Loaded {
    pub(super) event: event::Model,
    pub(super) registrations: Vec<registration::Model>,
    matches: Vec<played::Model>,
}

/// The tournament `event_id` of the member's server. Refuses what `kind_of` does,
/// then an event that isn't a tournament.
pub(super) async fn own_tournament(
    db: &ADb,
    member: &InGuild,
    event_id: &str,
) -> Result<Loaded, Failure> {
    let data_id = data_of(db, member).await?;
    let event = search!(event::Entity => Id eq event_id, GuildId eq data_id).first(db);
    let (event, entries) = tokio::try_join!(event, entries_of(db, event_id))?;
    loaded(event.ok_or_else(event_not_found)?, entries)
}

/// The tournament `event_id`; refused for an event that isn't one.
async fn tournament(db: &ADb, event_id: &str) -> Result<Loaded, Failure> {
    let event = search!(event::Entity => Id eq event_id).first(db);
    let (event, entries) = tokio::try_join!(event, entries_of(db, event_id))?;
    loaded(event.ok_or_else(not_a_tournament)?, entries)
}

fn not_a_tournament() -> Failure {
    // The bot says it in French whatever the server speaks.
    refused(&Lang::from("fr").get("bot.x6_tourn_not_found"))
}

fn loaded(event: event::Model, (registrations, matches): Entries) -> Result<Loaded, Failure> {
    if !matches!(event.kind, EventType::Tournament) {
        return Err(not_a_tournament());
    }
    Ok(Loaded {
        event,
        registrations,
        matches,
    })
}

/// Those who signed up to `event_id`, the first first, and its scores.
async fn entries_of(db: &ADb, event_id: &str) -> Result<Entries, DbErr> {
    tokio::try_join!(
        search!(registration::Entity => EventId eq event_id, asc CreatedAt).all(db),
        search!(played::Entity => EventId eq event_id).all(db),
    )
}

/// The whole board. `names` are the members as the server shows them; those
/// it doesn't know keep the name written when they signed up.
pub(super) fn computed(
    loaded: &Loaded,
    names: &HashMap<String, Identity>,
    lang: &Lang,
) -> Tournament {
    let settings = bracket::settings_in(loaded.event.config.as_ref());
    let name_of = |id: &str, written: Option<&String>| -> String {
        names
            .get(id)
            .map(|identity| &identity.name)
            .filter(|name| !name.is_empty())
            .or(written.filter(|written| !written.is_empty()))
            .cloned()
            .unwrap_or_else(|| lang.get("bot.x6_tourn_player_fallback").into_owned())
    };
    let in_teams = settings.team_size > 1;
    let entrants: Vec<Entrant> = loaded
        .registrations
        .iter()
        .filter_map(|row| {
            let seed = row.seed?;
            let written = [&row.username, &row.user_tag]
                .into_iter()
                .flatten()
                .find(|written| !written.is_empty());
            let team = row
                .team_name
                .as_ref()
                .filter(|team| in_teams && !team.is_empty());
            let members = if in_teams {
                let mates = row.team_member_ids.as_deref().unwrap_or_default();
                let mut members = vec![name_of(&row.user_id, row.username.as_ref())];
                members.extend(mates.iter().map(|mate| {
                    let written = row.username.as_ref().filter(|_| *mate == row.user_id);
                    name_of(mate, written)
                }));
                members
            } else {
                Vec::new()
            };
            Some(Entrant::new(SignedUp {
                id: row.user_id.clone(),
                seed,
                name: team
                    .cloned()
                    .unwrap_or_else(|| name_of(&row.user_id, written)),
                members,
            }))
        })
        .collect();
    let results: Vec<Stored> = loaded
        .matches
        .iter()
        .map(|row| Stored {
            stage: &row.stage,
            round: row.round,
            position: row.position,
            player1_id: &row.player1_id,
            player2_id: &row.player2_id,
            score1: row.score1,
            score2: row.score2,
            sets: row.sets.as_ref(),
        })
        .collect();
    bracket::build(settings, entrants, &results)
}

/// The whole state of a tournament.
#[derive(Serialize)]
pub(super) struct ShownBoard {
    event: ShownTournament,
    registrations: usize,
    seeded: bool,
    #[serde(flatten)]
    board: Tournament,
}

impl ShownBoard {
    pub(super) fn is_seeded(&self) -> bool {
        self.seeded
    }

    pub(super) fn podium(&self) -> impl Iterator<Item = (usize, &str)> {
        self.board.podium()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownTournament {
    id: String,
    guild_id: String,
    title: String,
    description: Option<String>,
    status: &'static str,
}

/// The whole state of the tournament `event_id`, with the names the server
/// shows now.
pub(super) async fn tournament_board(
    engine: &AEngine,
    event_id: &str,
) -> Result<ShownBoard, Failure> {
    let loaded = tournament(&engine.db, event_id).await?;
    shown_board(engine, loaded).await
}

/// The same for the tournament `event`, already read.
pub(super) async fn event_board(
    engine: &AEngine,
    event: event::Model,
) -> Result<ShownBoard, Failure> {
    let entries = entries_of(&engine.db, &event.id).await?;
    shown_board(engine, loaded(event, entries)?).await
}

/// The same for a tournament already read with its entrants and its scores.
pub(super) async fn shown_board(engine: &AEngine, loaded: Loaded) -> Result<ShownBoard, Failure> {
    let db = &engine.db;
    let guild_id = loaded.event.guild_id.as_str();
    let lang = language(engine, guild_id).await;
    let mut ids: Vec<&str> = Vec::new();
    for row in &loaded.registrations {
        ids.push(&row.user_id);
        let mates = row.team_member_ids.as_deref().unwrap_or_default();
        ids.extend(mates.iter().map(String::as_str));
    }
    // Names that can't be read leave those written at sign-up.
    let names = identities::of_members(db, guild_id, &ids, AVATAR_SIZE)
        .await
        .unwrap_or_default();
    let board = computed(&loaded, &names, &lang);
    let event = loaded.event;
    Ok(ShownBoard {
        event: ShownTournament {
            status: event.status.db_value(),
            id: event.id,
            guild_id: event.guild_id,
            title: event.title,
            description: event.description,
        },
        registrations: loaded.registrations.len(),
        seeded: !board.entrants.is_empty(),
        board,
    })
}
