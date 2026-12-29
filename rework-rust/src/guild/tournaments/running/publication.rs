//! `POST …/publish`: the message members sign up with is posted, and the tournament opens.
use runique::prelude::{serde_json::json, *};

use crate::{
    TournamentInPath,
    drafts::{check_start, record_write},
    held::{DRAFT, REGISTRATION, enter, read},
    on_discord::{self, planned_event, take_away},
    refused,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::tournament::{ActiveModel, Column, Entity};
use guild_core::access::Own;

fn not_draft() -> Failure {
    refused(StatusCode::CONFLICT, "tournament_not_draft")
}

pub async fn publish(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let tournament = read(db, &data_id, &tournament_id).await?;
    if tournament.status != DRAFT {
        return Err(not_draft());
    }
    check_start(tournament.scheduled_at)?;
    let bad_request = |code: &str| refused(StatusCode::BAD_REQUEST, code);
    let channel_id = tournament.channel_id.as_deref().filter(|id| !id.is_empty());
    let channel_id = channel_id.ok_or_else(|| bad_request("tournament_no_channel"))?;
    let message_id = on_discord::post(db, guild_id, channel_id, &tournament).await?;
    let message_id = message_id.ok_or_else(|| bad_request("tournament_channel_unavailable"))?;

    let opened = Entity::update_many()
        .set(ActiveModel {
            status: Set(REGISTRATION.to_string()),
            message_id: Set(Some(message_id.clone())),
            published_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&tournament.id))
        .filter(Column::Status.eq(DRAFT))
        .exec(db)
        .await?;
    if opened.rows_affected == 0 {
        // Someone else published it: one message is enough.
        take_away(guild_id, Some(channel_id), Some(&message_id)).await;
        return Err(not_draft());
    }
    planned_event::follow_aside(&engine, guild_id, &tournament.id);
    let details = format!("« {} »", tournament.title);
    record_write(&engine, &member, "Publication d'un tournoi", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
