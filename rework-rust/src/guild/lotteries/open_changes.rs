//! `PUT /lotteries/{lottery_id}` for an open lottery: members paid for what it offers
//! and gives. Its texts, its end, the channel of its requests, its wheel and its look
//! still change.
use runique::prelude::{serde_json::Value, *};

use super::{
    announcement, conflict,
    drafts::{bad_request, invalid},
    formulaires::{OFFERS, drawn_at, texts},
    look, stored,
};
use base_database::db::now;
use base_discord::server_content::channels;
use base_web::response::Failure;
use entities_games::lottery::{ActiveModel, Column, Entity, Model};

/// The channel sent: left out it stays, empty there is none.
fn request_channel(sent: &Value, before: &Model) -> Option<String> {
    match sent.get("requestChannelId") {
        None => before.request_channel_id.clone(),
        Some(sent) => {
            let id = sent.as_str().filter(|id| !id.is_empty());
            id.map(str::to_string)
        }
    }
}

/// The lottery as `sent` leaves it: what is left out stays.
fn changed(before: &Model, sent: &Value) -> Result<ActiveModel, Failure> {
    let field = |name: &str| sent.get(name).filter(|sent| !sent.is_null());
    let (title, description) = (
        Value::from(before.title.as_str()),
        Value::from(before.description.as_str()),
    );
    let title = field("title").unwrap_or(&title);
    let description = field("description").unwrap_or(&description);
    let (title, description) = texts(Some(title), Some(description)).map_err(invalid)?;
    let mut lottery = ActiveModel {
        title: Set(title.to_string()),
        description: Set(description.to_string()),
        request_channel_id: Set(request_channel(sent, before)),
        updated_at: Set(now()),
        ..Default::default()
    };
    // An end left as it is may already be too close: it is only checked when it is sent.
    if let Some(end) = sent.get("endsAt") {
        lottery.ends_at = Set(drawn_at(Some(end)).map_err(invalid)?);
    }
    if let Some(has_wheel) = field("wheelAnimation").and_then(Value::as_bool) {
        lottery.wheel_animation = Set(has_wheel);
    }
    if let Some(sent) = sent.get(OFFERS) {
        let offers = stored::checked_offers(sent).map_err(invalid)?;
        if !stored::sell_the_same(&stored::offers(&before.offers), &offers) {
            return Err(conflict("lot_offers_locked"));
        }
        lottery.offers = Set(serde_json::to_value(&offers)?);
    }
    if let Some(sent) = sent.get("appearance") {
        let look = look::checked_appearance(sent).map_err(invalid)?;
        lottery.appearance = Set(serde_json::to_value(&look)?);
    }
    Ok(lottery)
}

/// Writes what `sent` changes; its announcement and its event on Discord follow aside.
pub(super) async fn save(
    engine: &AEngine,
    guild_id: &str,
    before: &Model,
    sent: &Value,
) -> Result<(), Failure> {
    let lottery = changed(before, sent)?;
    if let Some(channel_id) = lottery
        .request_channel_id
        .try_as_ref()
        .and_then(Option::as_ref)
        && !channels::is_of_server(channel_id, guild_id).await?
    {
        return Err(bad_request("lot_bad_channel", "Salon invalide."));
    }

    let saved = Entity::update_many()
        .set(lottery)
        .filter(Column::Id.eq(before.id.as_str()))
        .filter(Column::Status.eq("OPEN"))
        .exec(&engine.db)
        .await?;
    if saved.rows_affected == 0 {
        return Err(conflict("lot_not_editable"));
    }
    announcement::follow_aside(&engine.db, &before.id);
    Ok(())
}
