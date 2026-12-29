//! `…/calls/{call_id}`: a call changed or removed. For administrators.
// Bot: staffLeadershipService.ts, `updateCall` and `deleteCall`.
use runique::prelude::serde_json::json;
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};

use super::{Planned, invited, own_channel, texts_in};
use crate::{record_write, refused};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date_in, text};
use entities_team::{staff_call as call, staff_call::CallStatus, staff_call_invitee as invitee};
use guild_core::{
    access::{InGuild, Own},
    features::sections::admins_only,
    network::data_server,
    staff_rows::staff_by_id,
};

#[derive(Deserialize)]
pub struct CallInPath {
    pub call_id: String,
}

/// The call when it is one of the server's.
async fn own_call(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    call_id: &str,
) -> Result<Option<call::Model>, Failure> {
    if !member.access.can_manage_settings() {
        return Err(admins_only());
    }
    let found = search!(call::Entity => Id eq call_id, GuildId eq data_id);
    Ok(found.first(db).await?)
}

/// `PATCH`: `{ title?, description?, scheduledAt?, endedAt?, status?, invitees? }`; the
/// invitees sent replace those there were.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CallInPath { call_id }): Path<CallInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let before = own_call(db, &member, &data_id, &call_id)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.call_not_found"))?;

    let wrong = |key: &str| refused(StatusCode::BAD_REQUEST, key);
    let named = |key: &str| Some(text(sent.get(key))).filter(|said| !said.is_empty());
    let date = |said: &str| date_in(said).ok_or_else(|| wrong("api.call_date_invalid"));
    let mut changes = call::ActiveModel {
        id: Set(before.id),
        ..Default::default()
    };
    if let Some(title) = named("title") {
        changes.title = Set(title.to_string());
    }
    if let Some(said) = sent.get("description") {
        changes.description = Set(said.as_str().map(str::to_string));
    }
    if let Some(start) = named("scheduledAt") {
        let start = date(start)?;
        changes.scheduled_at = Set(start);
        // Said again when it starts, at its new hour.
        if start != before.scheduled_at {
            changes.start_notified_at = Set(None);
        }
    }
    if let Some(end) = named("endedAt") {
        changes.ended_at = Set(Some(date(end)?));
    }
    let mut is_over = false;
    if let Some(status) = named("status") {
        let status = status.parse::<CallStatus>();
        let status = status.map_err(|_| wrong("api.call_status_invalid"))?;
        is_over = status == CallStatus::Completed;
        changes.status = Set(status);
        if is_over && before.ended_at.is_none() {
            changes.ended_at = Set(Some(now()));
        }
    }
    let invited = match sent.get("invitees").filter(|sent| sent.is_array()) {
        Some(_) => {
            let named = texts_in(sent.get("invitees"));
            Some(invited::lines_of(db, guild_id, &data_id, &named).await?)
        }
        None => None,
    };

    let transaction = db.begin().await?;
    let call = changes.update(&transaction).await?;
    if let Some(invited) = &invited {
        invitee::Entity::delete_many()
            .filter(invitee::Column::CallId.eq(call_id.as_str()))
            .exec(&transaction)
            .await?;
        invited::invite(&transaction, &call_id, invited).await?;
    }
    transaction.commit().await?;

    if is_over {
        own_channel::close(db, guild_id, &call, "bot.y6_staff_call_ended_reason").await;
    }
    let status = call.status.db_value();
    let details = format!("Appel {call_id} mis à jour. Statut: {status}");
    record_write(&engine, &member, "Mise à jour appel", &details).await;
    tell_pages(guild_id, live_updates::PLANNING);

    let invitees = search!(invitee::Entity => CallId eq call_id.as_str())
        .all(db)
        .await?;
    let people = invitees
        .iter()
        .map(|invitee| invitee.staff_user_id.as_str());
    let staff = staff_by_id(db, people.chain([call.creator_id.as_str()])).await?;
    let changed = Planned {
        call,
        invitees,
        staff,
    };
    Ok(Json(changed.shown()).into_response())
}

/// `DELETE`: one already gone is no failure.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CallInPath { call_id }): Path<CallInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    if let Some(gone) = own_call(db, &member, &data_id, &call_id).await? {
        call::Entity::delete_by_id(gone.id.as_str())
            .exec(db)
            .await?;
        own_channel::close(db, guild_id, &gone, "bot.y6_staff_call_deleted_reason").await;
    }
    let details = format!("Appel {call_id} supprimé");
    record_write(&engine, &member, "Suppression appel", &details).await;
    tell_pages(guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "ok": true })).into_response())
}
