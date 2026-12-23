//! `GET /tag-automod/events`: what the bot did about tags, latest first.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, enter};
use crate::{
    common::{
        format::{is_discord_id, iso_date},
        request::non_empty,
        response::Failure,
        sent_values::date_in,
    },
    entities::tag_automod_event::{Column, Entity, Model},
    guild::{access::Own, network::data_server},
};

const USUAL_PAGE: f64 = 50.0;
const LONGEST_PAGE: f64 = 100.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    limit: Option<String>,
    /// Only what happened before this date: the page after the one shown.
    #[serde(default, deserialize_with = "non_empty")]
    before: Option<String>,
    /// Only the tag of this server.
    #[serde(default, deserialize_with = "non_empty")]
    tag_guild_id: Option<String>,
}

impl Asked {
    /// As many events as asked, 50 when the number is 0 or isn't one.
    fn page(&self) -> u64 {
        let asked = self
            .limit
            .as_deref()
            .and_then(|limit| limit.trim().parse::<f64>().ok())
            .filter(|limit| limit.is_finite() && *limit != 0.0)
            .unwrap_or(USUAL_PAGE);
        asked.trunc().clamp(1.0, LONGEST_PAGE) as u64
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let before = match asked.before.as_deref() {
        Some(before) => {
            let Some(before) = date_in(before) else {
                let why = t("api.tag_automod_date_invalid");
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            };
            Some(before)
        }
        None => None,
    };
    let page = asked.page();
    let data_id = data_server(db, &member.guild_id).await;

    let mut events = Entity::find().filter(Column::GuildId.eq(data_id));
    if let Some(before) = before {
        events = events.filter(Column::CreatedAt.lt(before));
    }
    if let Some(server) = asked.tag_guild_id.filter(|id| is_discord_id(id)) {
        events = events.filter(Column::TagGuildId.eq(server));
    }
    let events = events
        .order_by_desc(Column::CreatedAt)
        .limit(page)
        .all(db)
        .await?;

    let has_more = events.len() as u64 == page;
    let events: Vec<Value> = events.iter().map(shown).collect();
    Ok(Json(json!({ "events": events, "hasMore": has_more })).into_response())
}

fn shown(event: &Model) -> Value {
    json!({
        "id": event.id,
        "guildId": event.guild_id,
        "userId": event.user_id,
        "userTag": event.user_tag,
        "tagGuildId": event.tag_guild_id,
        "tag": event.tag,
        "trigger": event.trigger,
        "ruleId": event.rule_id,
        "waveId": event.wave_id,
        "action": event.action,
        "status": event.status,
        "detail": event.detail,
        "dueAt": event.due_at.as_ref().map(iso_date),
        "escalateAction": event.escalate_action,
        "escalateDurationMin": event.escalate_duration_min,
        "createdAt": iso_date(&event.created_at),
    })
}
