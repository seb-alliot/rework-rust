//! `PUT` and `DELETE …/results/{phase}/{stage}/{round}/{position}`: the result of a match,
//! entered, corrected or cleared by the staff.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{
    MatchInPath, Spot, announce, contact,
    held::{STARTED, enter as enter_server, hold},
    loading::{Loaded, load},
    no_match, not_running, public_page, refused,
    sent_scores::scores_in,
    settle,
};
use crate::{
    board::{Kind, Match, Status},
    whole::teams,
};
use base_bot::told::business_events::BusinessEvent;
use base_database::db::{create_or_change, now, short_id};
use base_web::{request::JsonBody, response::Failure};
use entities_community_life::{
    tournament::Model,
    tournament_result::{self as result, Column},
    tournament_result_change as change,
};
use guild_core::access::{InGuild, Own};

/// `PUT …`: `{ scores }` for a duel, `{ places }` for a lobby. Gives the board.
pub async fn enter(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<MatchInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    save(&engine, &member, &path, Some(&sent)).await
}

/// `DELETE …`: the match is to be played again. Gives the board.
pub async fn clear(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<MatchInPath>,
) -> Result<Response, Failure> {
    save(&engine, &member, &path, None).await
}

/// The first result of a match: a correction doesn't count as another one played.
struct Played {
    winner_id: String,
    loaded: Loaded,
    event: BusinessEvent,
}

async fn save(
    engine: &AEngine,
    member: &InGuild,
    path: &MatchInPath,
    sent: Option<&Value>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter_server(db, member).await?;
    let spot = path.spot()?;
    let id = path.tournament_id.as_str();
    let staff_id = member.session.user_id.as_str();

    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, id, &STARTED).await?;
    let tournament = tournament.ok_or_else(not_running)?;
    let loaded = load(&transaction, &[&tournament]).await?.remove(id);
    let loaded = loaded.ok_or_else(not_running)?;
    if loaded.draw.is_some() {
        return Err(refused(StatusCode::CONFLICT, "tournament_drawing"));
    }
    let entry = Entry {
        transaction: &transaction,
        tournament: &tournament,
        spot,
        staff_id,
    };
    let played = match sent {
        Some(sent) => entry.write(guild_id, loaded, sent).await?,
        None => {
            entry.clear(&loaded).await?;
            None
        }
    };
    transaction.commit().await?;

    if let Some(mut played) = played {
        let teams = teams(db, id).await?;
        let winner = contact(&played.loaded.entrants, &teams, &played.winner_id);
        if let BusinessEvent::TournamentMatchPlayed { winner_user_id, .. } = &mut played.event {
            *winner_user_id = winner;
        }
        announce(guild_id, &played.event);
    }
    let board = settle(engine, guild_id, &data_id, id).await?;
    Ok(Json(json!({ "board": board })).into_response())
}

/// A result being written, the tournament held.
struct Entry<'a> {
    transaction: &'a DatabaseTransaction,
    tournament: &'a Model,
    spot: Spot<'a>,
    staff_id: &'a str,
}

impl Entry<'_> {
    async fn previous(&self) -> Result<Option<result::Model>, DbErr> {
        let spot = &self.spot;
        result::Entity::find()
            .filter(Column::TournamentId.eq(&self.tournament.id))
            .filter(Column::Phase.eq(spot.phase))
            .filter(Column::Stage.eq(spot.stage))
            .filter(Column::Round.eq(spot.round))
            .filter(Column::Position.eq(spot.position))
            .one(self.transaction)
            .await
    }

    fn found<'b>(&self, loaded: &'b Loaded) -> Option<&'b Match> {
        let spot = &self.spot;
        let board = &loaded.board;
        board.find(spot.phase, spot.stage, spot.round, spot.position)
    }

    async fn clear(&self, loaded: &Loaded) -> Result<(), DbErr> {
        let Some(previous) = self.previous().await? else {
            return Ok(());
        };
        result::Entity::delete_by_id(previous.id.as_str())
            .exec(self.transaction)
            .await?;
        let entrant_ids = previous.entrant_ids.clone().unwrap_or_default();
        let number = self.found(loaded).map_or(0, |found| found.number);
        self.remember(number, entrant_ids, Vec::new(), Some(previous))
            .await
    }

    /// Keeps what was there, for the staff to come back to it.
    async fn remember(
        &self,
        number: i64,
        entrant_ids: Vec<String>,
        scores: Vec<i32>,
        previous: Option<result::Model>,
    ) -> Result<(), DbErr> {
        let (tournament, spot) = (self.tournament, &self.spot);
        let (before, scores_before) = previous
            .map(|previous| (previous.entrant_ids, previous.scores))
            .unwrap_or_default();
        let change = change::ActiveModel {
            id: Set(short_id()),
            tournament_id: Set(tournament.id.clone()),
            guild_id: Set(tournament.guild_id.clone()),
            phase: Set(spot.phase),
            stage: Set(spot.stage.to_string()),
            round: Set(spot.round),
            position: Set(spot.position),
            match_number: Set(i32::try_from(number).unwrap_or(0)),
            entrant_ids: Set(Some(entrant_ids)),
            scores: Set(Some(scores)),
            previous_entrant_ids: Set(Some(before.unwrap_or_default())),
            previous_scores: Set(Some(scores_before.unwrap_or_default())),
            changed_by: Set(Some(self.staff_id.to_string())),
            // Set while the tournament is held: the order of the lines is that of the
            // entries.
            created_at: Set(now()),
            ..Default::default()
        };
        change.insert(self.transaction).await?;
        Ok(())
    }

    /// Writes the result sent; gives the match when it is played for the first time.
    async fn write(
        &self,
        guild_id: &str,
        loaded: Loaded,
        sent: &Value,
    ) -> Result<Option<Played>, Failure> {
        let found = self.found(&loaded).ok_or_else(no_match)?;
        let scores = scores_in(found, sent)?;
        let players: Vec<_> = found.slots.iter().flatten().collect();
        let entrant_ids: Vec<String> = players
            .iter()
            .map(|player| player.id.as_str().to_string())
            .collect();
        let previous = self.previous().await?;
        let row = result_row(
            self.tournament,
            &self.spot,
            &entrant_ids,
            &scores,
            self.staff_id,
        );
        create_or_change(self.transaction, row, &SPOT).await?;
        let is_same = previous.as_ref().is_some_and(|previous| {
            previous.scores.as_ref() == Some(&scores)
                && previous.entrant_ids.as_ref() == Some(&entrant_ids)
        });
        if !is_same {
            self.remember(found.number, entrant_ids.clone(), scores.clone(), previous)
                .await?;
        }
        if found.status != Status::Ready {
            return Ok(None);
        }

        let (winner, score) = match (found.kind, scores.as_slice()) {
            (Kind::Duel, [one, two]) => (usize::from(one <= two), format!("{one}-{two}")),
            _ => {
                let first = scores.iter().position(|place| *place == 1);
                (first.unwrap_or(0), String::new())
            }
        };
        let mut names: Vec<String> = players
            .iter()
            .map(|player| player.name.as_str().to_string())
            .collect();
        let winner_name = names.remove(winner);
        let event = BusinessEvent::TournamentMatchPlayed {
            tournament_id: self.tournament.id.clone(),
            title: self.tournament.title.clone(),
            match_number: found.number,
            // Read once the result is written.
            winner_user_id: None,
            winner_name,
            opponent_names: names,
            score,
            url: public_page(guild_id, &self.tournament.id),
        };
        Ok(Some(Played {
            winner_id: entrant_ids[winner].clone(),
            loaded,
            event,
        }))
    }
}

/// What makes two results those of the same match.
pub(super) const SPOT: [Column; 5] = [
    Column::TournamentId,
    Column::Phase,
    Column::Stage,
    Column::Round,
    Column::Position,
];

pub(super) fn result_row(
    tournament: &Model,
    spot: &Spot<'_>,
    entrant_ids: &[String],
    scores: &[i32],
    staff_id: &str,
) -> result::ActiveModel {
    result::ActiveModel {
        tournament_id: Set(tournament.id.clone()),
        guild_id: Set(tournament.guild_id.clone()),
        phase: Set(spot.phase),
        stage: Set(spot.stage.to_string()),
        round: Set(spot.round),
        position: Set(spot.position),
        entrant_ids: Set(Some(entrant_ids.to_vec())),
        scores: Set(Some(scores.to_vec())),
        reported_by: Set(Some(staff_id.to_string())),
        ..Default::default()
    }
}
