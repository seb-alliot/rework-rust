//! `/api/admin/broadcast/templates`: the announcements saved to be sent again.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::Admin;
use base::{
    common::{
        database::whole_row::whole_row,
        web::{
            request::JsonBody,
            response::Failure,
            sent_values::{cut_text, length, text},
        },
        writing::format::strings_in,
    },
    discord::server_content::emojis::Emojis,
};
use entities_kotbo_admin::broadcast_template::{ActiveModel, Column, Entity};

const MOST_LISTED: u64 = 100;
const LONGEST_NAME: usize = 120;
/// What Discord allows in a message's card.
const LONGEST_TITLE: usize = 256;
const LONGEST_MESSAGE: usize = 4000;
const LONGEST_FOOTER: usize = 2048;

const USUAL_COLOUR: &str = "#5865F2";
const USUAL_ENGLISH_TITLE: &str = "📢 Kotbo Global Announcement";
const USUAL_ENGLISH_FOOTER: &str = "Kotbo global announcement system";

/// The names a title may also use, which aren't emojis of the bot.
const OTHER_NAMES: [(&str, &str); 4] = [
    (":loading:", "⏳"),
    (":line:", "━"),
    (":empty:", "\u{200B}"),
    (":bullet:", "▸"),
];

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// `GET /api/admin/broadcast/templates`: the latest changed first.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let templates = Entity::find()
        .order_by_desc(Column::UpdatedAt)
        .limit(MOST_LISTED)
        .all(&engine.db)
        .await?;
    let templates: Vec<Value> = templates.iter().map(whole_row).collect();
    Ok(Json(json!({ "templates": templates })).into_response())
}

/// `POST /api/admin/broadcast/templates`: an announcement with a `name`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let sent = |name: &str| text(body.get(name));
    let (name, message) = (sent("name"), sent("message"));
    if name.is_empty() {
        return Err(refused("api.broadcast_template_needs_name"));
    }
    if message.is_empty() {
        return Err(refused("api.broadcast_needs_message"));
    }
    if length(message) > LONGEST_MESSAGE {
        return Err(refused("api.broadcast_message_too_long"));
    }
    let translations = translations_in(&body).await?;

    let optional = |name: &str| Some(sent(name).to_string()).filter(|text| !text.is_empty());
    let chosen = |name: &str, usual: &str| {
        let chosen = body.get(name).and_then(Value::as_str);
        let chosen = chosen.filter(|chosen| !chosen.is_empty());
        chosen.unwrap_or(usual).to_string()
    };
    let servers = body.get("targetGuilds").map(strings_in);
    let servers = servers.map(|servers| servers.map(str::to_string).collect::<Vec<_>>());
    let saved = ActiveModel {
        name: Set(cut_text(name, LONGEST_NAME).to_string()),
        title: Set(optional("title")),
        message: Set(message.to_string()),
        color: Set(chosen("color", USUAL_COLOUR)),
        thumbnail_url: Set(optional("thumbnailUrl")),
        image_url: Set(optional("imageUrl")),
        footer_text: Set(optional("footerText")),
        target: Set(chosen("target", "ALL")),
        target_guilds: Set(Some(servers.unwrap_or_default())),
        channel_pref: Set(chosen("channelPref", "AUTO")),
        translations: Set(translations),
        created_by: Set(admin.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&engine.db)
    .await?;
    Ok((StatusCode::CREATED, Json(whole_row(&saved))).into_response())
}

/// The English text, checked as when it is sent; `None` without one. Its
/// message is needed as soon as a field is filled.
async fn translations_in(body: &Value) -> Result<Option<Value>, Failure> {
    let english = body.pointer("/translations/en");
    let sent = |name: &str| text(english.and_then(|english| english.get(name)));
    let (title, message, footer) = (sent("title"), sent("message"), sent("footerText"));
    if [title, message, footer].iter().all(|text| text.is_empty()) {
        return Ok(None);
    }
    if message.is_empty() {
        return Err(refused("api.broadcast_english_needs_message"));
    }
    for (text, longest, why) in [
        (
            message,
            LONGEST_MESSAGE,
            "api.broadcast_english_message_too_long",
        ),
        (title, LONGEST_TITLE, "api.broadcast_english_title_too_long"),
        (
            footer,
            LONGEST_FOOTER,
            "api.broadcast_english_footer_too_long",
        ),
    ] {
        if length(text) > longest {
            return Err(refused(why));
        }
    }

    // Discord shows no emoji of the bot in a title or a footer.
    let plain = Emojis::plain();
    let drawn = |text: &str, usual: &str| {
        let text = if text.is_empty() { usual } else { text };
        OTHER_NAMES
            .iter()
            .fold(plain.draw(text), |text, (name, glyph)| {
                text.replace(name, glyph)
            })
    };
    Ok(Some(json!({
        "en": {
            "title": drawn(title, USUAL_ENGLISH_TITLE),
            "message": Emojis::of_discord().await.draw(message),
            "footerText": drawn(footer, USUAL_ENGLISH_FOOTER),
        },
    })))
}

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// `DELETE /api/admin/broadcast/templates/{template_id}`: one already gone is
/// no failure.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    Entity::delete_by_id(template_id).exec(&engine.db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
