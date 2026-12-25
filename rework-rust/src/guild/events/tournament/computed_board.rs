//! The board, worked out and shown.
use std::collections::HashMap;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
    utils::aliases::ADb,
};

use super::{bracket, language, refused};
use crate::tournament::bracket::{Entrant, Stored, Tournament};
use base::{
    common::{web::response::Failure, writing::format::merged},
    discord::people::identities::{self, Identity},
};
use entities_community_life::{
    custom_event_registration as registration,
    event::{self, EventType},
    event_tournament_match as played,
};

const AVATAR_SIZE: u16 = 128;

/// A tournament with those who signed up, the first first, and its scores.
pub(super) struct Loaded {
    pub(super) event: event::Model,
    pub(super) registrations: Vec<registration::Model>,
    matches: Vec<played::Model>,
}

/// The tournament `event_id`; refused for an event that isn't one.
pub(super) async fn tournament(db: &ADb, event_id: &str) -> Result<Loaded, Failure> {
    let event = event::Entity::find_by_id(event_id)
        .one(db)
        .await?
        .filter(|event| matches!(event.kind, EventType::Tournament));
    let Some(event) = event else {
        // The bot says it in French whatever the server speaks.
        return Err(refused(&Lang::from("fr").get("bot.x6_tourn_not_found")));
    };
    let (registrations, matches) = tokio::try_join!(
        registration::Entity::find()
            .filter(registration::Column::EventId.eq(event_id))
            .order_by_asc(registration::Column::CreatedAt)
            .all(db),
        played::Entity::find()
            .filter(played::Column::EventId.eq(event_id))
            .all(db),
    )?;
    Ok(Loaded {
        event,
        registrations,
        matches,
    })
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
            Some(Entrant {
                id: row.user_id.clone(),
                seed,
                name: team
                    .cloned()
                    .unwrap_or_else(|| name_of(&row.user_id, written)),
                members,
            })
        })
        .collect();
    let results: Vec<Stored> = loaded
        .matches
        .iter()
        .map(|row| Stored {
            stage: row.stage.clone(),
            round: row.round,
            position: row.position,
            player1_id: row.player1_id.clone(),
            player2_id: row.player2_id.clone(),
            score1: row.score1,
            score2: row.score2,
            sets: row.sets.clone(),
        })
        .collect();
    bracket::build(settings, entrants, &results)
}

/// The whole state of the tournament `event_id`, with the names the server
/// shows now.
pub(super) async fn tournament_as_json(engine: &AEngine, event_id: &str) -> Result<Value, Failure> {
    let db = &engine.db;
    let loaded = tournament(db, event_id).await?;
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
    let event = &loaded.event;
    let state = json!({
        "event": {
            "id": event.id,
            "guildId": event.guild_id,
            "title": event.title,
            "description": event.description,
            "status": event.status.db_value(),
        },
        "registrations": loaded.registrations.len(),
        "seeded": !board.entrants.is_empty(),
    });
    Ok(merged([state, serde_json::to_value(&board)?]))
}
