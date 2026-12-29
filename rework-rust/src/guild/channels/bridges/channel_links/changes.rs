//! `PATCH` and `DELETE /channel-links/{group_id}`: what a bridge relays, and its end.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use runique::sea_orm::IntoActiveModel;

use super::{
    super::channel_link_invites::enter_to_change,
    bridge::{Bridge, bad_request},
    group, needs_message_map, topics,
};
use base_web::{request::JsonBody, response::Failure};
use entities_channels::channel_link_group_message as copy;
use guild_core::access::Own;

fn invalid() -> Failure {
    bad_request("api.section_settings_invalid")
}

/// Writes in `changed` what was sent; what wasn't stays.
fn change(changed: &mut group::ActiveModel, sent: &Value) -> Result<(), Failure> {
    match sent.get("name") {
        None => {}
        Some(Value::Null) => changed.name = Set(None),
        Some(Value::String(name)) => changed.name = Set(Some(name.clone())),
        Some(_) => return Err(invalid()),
    }
    for (name, column) in [
        ("relayText", &mut changed.relay_text),
        ("relayImages", &mut changed.relay_images),
        ("relayEmbeds", &mut changed.relay_embeds),
        ("relayReactions", &mut changed.relay_reactions),
        ("relayEdits", &mut changed.relay_edits),
        ("relayDeletes", &mut changed.relay_deletes),
        ("relayThreads", &mut changed.relay_threads),
        ("relayPolls", &mut changed.relay_polls),
        ("relayPins", &mut changed.relay_pins),
        ("enabled", &mut changed.enabled),
        ("updateTopic", &mut changed.update_topic),
    ] {
        if let Some(sent) = sent.get(name) {
            *column = Set(sent.as_bool().ok_or_else(invalid)?);
        }
    }
    Ok(())
}

/// `PATCH /channel-links/{group_id}`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let mut bridge = Bridge::of_server(db, &group_id, &member.guild_id).await?;
    let mut changed = bridge.group.into_active_model();
    change(&mut changed, &sent)?;
    bridge.group = changed.update(db).await?;
    bridge.forget(&engine).await;
    // Which copy is whose serves nothing any more: it isn't kept.
    if !needs_message_map(&bridge.group) {
        copy::Entity::delete_many()
            .filter(copy::Column::GroupId.eq(&bridge.group.id))
            .exec(db)
            .await?;
    }
    Ok(Json(bridge.shown(&member.guild_id).await?).into_response())
}

/// `DELETE /channel-links/{group_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, group_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let bridge = Bridge::of_server(db, &group_id, &member.guild_id).await?;
    // Its channels, and which copy is whose, go with it.
    group::Entity::delete_by_id(&bridge.group.id)
        .exec(db)
        .await?;
    bridge.forget(&engine).await;
    if bridge.group.update_topic {
        topics::clear(bridge.members);
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
