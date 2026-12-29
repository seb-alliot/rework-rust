//! `…/recruitment/panels`: posting a panel, changing it, taking it away.
// Bot: recruitmentPanelService.ts, `saveRecruitmentPanel` and `deleteRecruitmentPanel`.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::status_panels::ShownPanel;
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{requests::messages, server_content::channels::is_of_server};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_questionnaires::{custom_form as form, recruitment_panel as panel};
use guild_core::access::{InGuild, Own};
use guild_recruitment_forms::{Doing, enter, open_positions::panels::publish};

const LONGEST_TITLE: usize = 100;
const MOST_POSITIONS: usize = 25;

#[derive(Deserialize)]
pub struct PanelInPath {
    panel_id: String,
}

/// What a panel is made of, checked.
struct Sent {
    title: String,
    channel_id: String,
    form_ids: Vec<String>,
}

impl Sent {
    async fn read(
        db: &ADb,
        member: &InGuild,
        data_id: &str,
        body: &Value,
    ) -> Result<Self, Failure> {
        let text = |name: &str| {
            let text = body.get(name).and_then(Value::as_str);
            text.map(str::trim).unwrap_or_default()
        };
        let wrong = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
        let title = cut_text(text("title"), LONGEST_TITLE);
        if title.is_empty() {
            return Err(wrong("api.recruitment_panel_title_missing"));
        }
        let channel_id = text("channelId");
        if channel_id.is_empty() || !is_of_server(channel_id, &member.guild_id).await? {
            return Err(wrong("api.recruitment_panel_channel_unknown"));
        }
        let wanted = body.get("formIds").and_then(Value::as_array);
        let wanted = wanted.into_iter().flatten().filter_map(Value::as_str);
        let wanted: Vec<&str> = wanted.take(MOST_POSITIONS).collect();
        let known: HashSet<String> = search!(form::Entity =>
            Id in (wanted.clone()), GuildId eq data_id, IsRecruitment eq true)
        .into_select()
        .select_only()
        .column(form::Column::Id)
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
        let kept = wanted.into_iter().filter(|id| known.contains(*id));
        Ok(Self {
            title: title.to_string(),
            channel_id: channel_id.to_string(),
            form_ids: kept.map(str::to_string).collect(),
        })
    }
}

fn not_found() -> Failure {
    let why = t("api.recruitment_panel_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

/// The panel is a Discord message: it stays with its own server in a network.
async fn panel_of(db: &ADb, guild_id: &str, panel_id: &str) -> Result<panel::Model, Failure> {
    search!(panel::Entity => Id eq panel_id, GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(not_found)
}

fn shown(panel: &panel::Model) -> Json<Value> {
    Json(json!({ "panel": ShownPanel::from(panel) }))
}

/// `POST`: `{ title, channelId, formIds }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let sent = Sent::read(db, &member, &data_id, &body).await?;
    let added = panel::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        channel_id: Set(sent.channel_id),
        title: Set(sent.title),
        form_ids: Set(Some(sent.form_ids)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let id = added.id.clone();
    let published = match publish(db, added).await {
        Ok(published) => published,
        Err(why) => {
            // Asked for again, it would be there twice.
            panel::Entity::delete_by_id(id).exec(db).await?;
            return Err(why);
        }
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, shown(&published)).into_response())
}

/// `PATCH /{panel_id}`: the same. In another channel, it is posted again.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PanelInPath { panel_id }): Path<PanelInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let sent = Sent::read(db, &member, &data_id, &body).await?;
    let before = panel_of(db, &member.guild_id, &panel_id).await?;
    let moves = before.channel_id != sent.channel_id;
    let changed = panel::ActiveModel {
        id: Set(panel_id),
        channel_id: Set(sent.channel_id),
        title: Set(sent.title),
        form_ids: Set(Some(sent.form_ids)),
        message_id: if moves { Set(None) } else { NotSet },
        ..Default::default()
    }
    .update(db)
    .await?;
    if moves {
        take_away(&before).await;
    }
    let published = publish(db, changed).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(shown(&published).into_response())
}

/// `DELETE /{panel_id}`, with its message.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PanelInPath { panel_id }): Path<PanelInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let gone = panel_of(db, &member.guild_id, &panel_id).await?;
    panel::Entity::delete_by_id(panel_id).exec(db).await?;
    take_away(&gone).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Removes the message of the panel; one Discord keeps is only logged.
async fn take_away(panel: &panel::Model) {
    if let Some(message_id) = panel.message_id.as_deref()
        && let Err(error) = messages::remove(&panel.channel_id, message_id, "").await
    {
        tracing::warn!(%error, panel_id = panel.id, "message du panneau de recrutement non retiré");
    }
}
