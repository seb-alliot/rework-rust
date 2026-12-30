//! `POST /tickets/import/scan` and `/apply`: the tickets another bot left. Nothing is made
//! nor moved on Discord: each channel becomes the one of a ticket.
// Bot: modules/tickets.ts; ticketImportService.ts.
mod candidates;
mod inspection;
mod recognition;
mod taking_over;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use crate::{cycle::NotDone, panel::admins_only};
use base_bot::told::live_updates::{self, tell_pages};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use guild_core::{
    access::{InGuild, Own},
    journal::note_by_hand,
};
use taking_over::Wanted;

/// The channels a write names, at the most.
const MOST_NAMED: usize = 100;

/// The server whose data is used. Every channel is read, those the staff doesn't see too.
async fn enter(engine: &AEngine, member: &InGuild) -> Result<String, Failure> {
    let data_id = crate::enter(&engine.db, member).await?;
    admins_only(member, "api.ticket_import_admins_only")?;
    Ok(data_id)
}

fn ids(sent: &Value) -> Vec<String> {
    let sent = sent.as_array().into_iter().flatten();
    let ids = sent.filter_map(Value::as_str).take(MOST_NAMED);
    ids.map(str::to_string).collect()
}

/// `POST /tickets/import/scan`, with `categoryIds` and where to go on from, `offset`: what
/// the next channels hold.
pub async fn scan(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine, &member).await?;
    let offset = number(sent.get("offset")).unwrap_or(0.0).max(0.0) as usize;
    let categories = ids(&sent["categoryIds"]);
    let found = candidates::scan(&engine.db, &member.guild_id, &data_id, &categories, offset);
    Ok(Json(found.await.map_err(failed)?).into_response())
}

/// `POST /tickets/import/apply`, with `channelIds`, the `categoryIds` of the search, and
/// whether to `postPanel` and to keep `transcripts`.
pub async fn apply(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine, &member).await?;
    let is_on = |name: &str| sent[name] == Value::Bool(true);
    let wanted = Wanted {
        channel_ids: ids(&sent["channelIds"]),
        category_ids: ids(&sent["categoryIds"]),
        posts_panel: is_on("postPanel"),
        keeps_transcripts: is_on("transcripts"),
    };
    let taken = taking_over::take(&engine, &member.guild_id, &data_id, &wanted).await;
    let (imported, left) = taken.map_err(failed)?;
    if imported > 0 {
        let details = format!("{imported} ticket(s) repris d’un autre bot.");
        note_by_hand(
            &engine.db,
            &member,
            "Tickets",
            "Import de tickets",
            &details,
        )
        .await;
        forget_server_at_once(&engine, &member.guild_id).await;
        tell_pages(&member.guild_id, live_updates::TICKETS);
    }
    Ok(Json(json!({ "imported": imported, "failed": left })).into_response())
}

fn failed(why: NotDone) -> Failure {
    tracing::error!(%why, "reprise de tickets impossible");
    let why = tf("api.ticket_import_failed", &[&*t("api.unexpected_error")]);
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
}
