//! `PATCH /tournaments/{tournament_id}`: its settings and its format. Everything moves
//! until it starts; after, only its texts, its places and the matches picked by hand do:
//! another format would change what the results mean.
use runique::sea_orm::{ExprTrait, QueryTrait};
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{
    TournamentInPath,
    board::phases::{self, Phase},
    drafts::{check_channel, check_start, check_votes, details, note},
    held::{CANCELLED, REGISTRATION, enter, is_started, read},
    on_discord::{changed, planned_event},
    refused, waiting_list,
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_community_life::{
    tournament::{Column, Entity, Model},
    tournament_entrant as entrant, tournament_team_member as player, tournament_waiter as waiter,
};
use guild_core::access::Own;

fn conflict(code: &str) -> Failure {
    refused(StatusCode::CONFLICT, code)
}

/// What is sent over what the tournament has. What the votes and the teams rest on is
/// fixed once it has started.
fn over(tournament: &Model, sent: &Value) -> Value {
    let mut whole = json!({
        "title": tournament.title,
        "description": tournament.description,
        "maxEntrants": tournament.max_entrants,
        "requiredRoleIds": tournament.required_role_ids,
        "resultRoleIds": tournament.result_role_ids,
        "scheduledAt": tournament.scheduled_at.as_ref().map(iso_date),
        "voteMinutes": tournament.vote_minutes,
        "votesAtOnce": tournament.votes_at_once,
        "teamSize": tournament.team_size,
    });
    let has_started = is_started(tournament);
    let fields = whole.as_object_mut().into_iter().flatten();
    for (name, value) in fields {
        let is_fixed =
            has_started && ["voteMinutes", "votesAtOnce", "teamSize"].contains(&name.as_str());
        let Some(sent) = sent.get(name).filter(|_| !is_fixed) else {
            continue;
        };
        // Only the date is taken off by `null`.
        if !sent.is_null() || name == "scheduledAt" {
            *value = sent.clone();
        }
    }
    whole
}

/// Whether the size of the teams can't become `next`: those who signed up alone don't
/// become teams, nor the reverse, and no team loses a player.
async fn is_size_locked(db: &ADb, tournament: &Model, next: i32) -> Result<bool, DbErr> {
    let (id, current) = (tournament.id.as_str(), tournament.team_size);
    if current == next {
        return Ok(false);
    }
    if (current > 1) != (next > 1) {
        let (entrants, waiters) = tokio::try_join!(
            search!(entrant::Entity => TournamentId eq id).count(db),
            search!(waiter::Entity => TournamentId eq id).count(db),
        )?;
        return Ok(entrants + waiters > 0);
    }
    let larger = player::Entity::find()
        .select_only()
        .column(player::Column::TeamId)
        .filter(player::Column::TournamentId.eq(id))
        .group_by(player::Column::TeamId)
        .having(player::Column::Id.count().gt(next))
        .into_query();
    let found = player::Entity::find()
        .filter(player::Column::TournamentId.eq(id))
        .filter(player::Column::TeamId.in_subquery(larger))
        .count(db)
        .await?;
    Ok(found > 0)
}

/// What makes the rules of the phases: all but their names and the matches picked by hand.
fn rules_of(phases: &[Phase]) -> serde_json::Result<Vec<Value>> {
    phases
        .iter()
        .map(|phase| {
            let mut rules = serde_json::to_value(phase)?;
            if let Some(fields) = rules.as_object_mut() {
                fields.remove("name");
                fields.remove("layout");
            }
            Ok(rules)
        })
        .collect()
}

pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let current = read(db, &data_id, &tournament_id).await?;
    if current.status == CANCELLED {
        return Err(conflict("tournament_not_editable"));
    }
    let has_started = is_started(&current);
    let mut row = details(&over(&current, &sent))?;
    // The date it already has may be gone: the rest is still saved. The page has no seconds.
    let minute = |at: NaiveDateTime| at.and_utc().timestamp().div_euclid(60);
    let start = row.scheduled_at.try_as_ref().copied().flatten();
    if start.map(minute) != current.scheduled_at.map(minute) {
        check_start(start)?;
    }
    let team_size = row.team_size.try_as_ref().copied();
    if is_size_locked(db, &current, team_size.unwrap_or(current.team_size)).await? {
        return Err(conflict("tournament_team_size_locked"));
    }

    let before = phases::read(&current.phases);
    let next = sent.get("phases").map(phases::read);
    if let Some(next) = &next {
        if has_started && rules_of(&before)? != rules_of(next)? {
            return Err(conflict("tournament_rules_locked"));
        }
        row.phases = Set(json!(next));
    }
    if !has_started && row.vote_minutes.try_as_ref() != Some(&0) {
        check_votes(next.as_deref().unwrap_or(&before))?;
    }

    // Its message stays where it is.
    if current.message_id.is_none()
        && let Some(channel_id) = sent.get("channelId")
    {
        let channel_id = channel_id.as_str().filter(|id| !id.is_empty());
        if let Some(channel_id) = channel_id
            && current.channel_id.as_deref() != Some(channel_id)
        {
            check_channel(guild_id, channel_id).await?;
        }
        row.channel_id = Set(channel_id.map(str::to_string));
    }
    row.updated_at = Set(now());
    let title = row.title.try_as_ref().cloned().unwrap_or_default();
    let saved = Entity::update_many()
        .set(row)
        .filter(Column::Id.eq(&current.id))
        .filter(Column::Status.eq(&current.status))
        .exec(db)
        .await?;
    if saved.rows_affected == 0 {
        return Err(conflict("tournament_changed"));
    }

    planned_event::follow_aside(&engine, guild_id, &current.id);
    if current.status == REGISTRATION {
        waiting_list::fill_open_places(db, guild_id, &current).await?;
    }
    changed(&engine, guild_id, &current).await;
    let details = format!("« {title} » ({})", current.status);
    note(&engine, &member, "Modification d'un tournoi", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
