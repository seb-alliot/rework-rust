//! `GET /tag-automod/events`: what the bot did about tags, latest first.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t};

use super::{Doing, enter};
use base_web::{request::non_empty, response::Failure};
use base_writing::{
    format::{is_discord_id, iso_date},
    sent_values::date_in,
};
use entities_protection::tag_automod_event::{Column, Entity, Model};
use guild_core::{access::Own, network::data_server};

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsAnswer<'a> {
    pub events: Vec<ShownEvent<'a>>,
    pub has_more: bool,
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
    let events: Vec<_> = events.iter().map(event_as_json).collect();
    Ok(Json(EventsAnswer { events, has_more }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub user_tag: Option<&'a str>,
    pub tag_guild_id: Option<&'a str>,
    pub tag: Option<&'a str>,
    pub trigger: &'a str,
    pub rule_id: Option<&'a str>,
    pub wave_id: Option<&'a str>,
    pub action: &'a str,
    pub status: &'a str,
    pub detail: Option<&'a str>,
    pub due_at: Option<String>,
    pub escalate_action: Option<&'a str>,
    pub escalate_duration_min: Option<i32>,
    pub created_at: String,
}

fn event_as_json(event: &Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        user_id: &event.user_id,
        user_tag: event.user_tag.as_deref(),
        tag_guild_id: event.tag_guild_id.as_deref(),
        tag: event.tag.as_deref(),
        trigger: &event.trigger,
        rule_id: event.rule_id.as_deref(),
        wave_id: event.wave_id.as_deref(),
        action: &event.action,
        status: &event.status,
        detail: event.detail.as_deref(),
        due_at: event.due_at.as_ref().map(iso_date),
        escalate_action: event.escalate_action.as_deref(),
        escalate_duration_min: event.escalate_duration_min,
        created_at: iso_date(&event.created_at),
    }
}
