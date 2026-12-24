//! `POST /social-follows/huggingface`: the settings of a repository or an
//! author already followed. Following a new one goes to the bot, which asks
//! Hugging Face whether it exists, with its own token.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::Value;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Service, enter, shown_hugging_face, written};
use crate::{
    bot::relay::forward_to_bot,
    common::{
        db::create_or_change,
        request::json_and_request,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::hugging_face_follow::{ActiveModel, Column, Entity},
    guild::access::{InGuild, Own},
};

const MOST_FOLLOWS: u64 = 25;
const LONGEST_MESSAGE: usize = 500;

const MODEL: &str = "MODEL";
const DATASET: &str = "DATASET";
const SPACE: &str = "SPACE";
const AUTHOR: &str = "AUTHOR";

static HUB_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)huggingface\.co/(?:(datasets|spaces)/)?([^?#\s]+)"));
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$"));
static ROLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:<@&([0-9]{5,})>|([0-9]{5,}))$"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the follows are valid")
}

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// What is followed: its kind, and `owner/name` or the name of an author. The
/// kind an address of the Hub tells wins over the one chosen.
fn target_in(sent: &Value) -> Option<(&'static str, String)> {
    let chosen = sent.get("kind").and_then(Value::as_str)?;
    let mut kind = [MODEL, DATASET, SPACE, AUTHOR]
        .into_iter()
        .find(|kind| *kind == chosen)?;
    let mut target = text(sent.get("target")).to_string();
    let address = HUB_ADDRESS.captures(&target).map(|found| {
        let section = found.get(1).map(|name| name.as_str().to_ascii_lowercase());
        // The pages of a repository, `/tree/main`, only keep `owner/name`.
        let parts: Vec<&str> = found[2].split('/').take(2).collect();
        (section, parts.join("/"))
    });
    if let Some((section, path)) = address {
        kind = match section.as_deref() {
            Some("datasets") => DATASET,
            Some(_) => SPACE,
            None if path.contains('/') => MODEL,
            None => AUTHOR,
        };
        target = path;
    }
    let target = target.strip_prefix('@').unwrap_or(&target);
    let target = target.trim_end_matches('/');
    let names: Vec<&str> = target.split('/').collect();
    let expected = if kind == AUTHOR { 1 } else { 2 };
    let is_valid = names.len() == expected && names.iter().all(|name| NAME.is_match(name));
    is_valid.then(|| (kind, target.to_string()))
}

/// A text that may be left out; an empty one counts as such.
fn optional<'a>(sent: &'a Value, name: &str) -> Result<Option<&'a str>, Failure> {
    match sent.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str()).filter(|text| !text.is_empty())),
        Some(_) => Err(wrong(&t("api.payload_invalid"))),
    }
}

/// Who an alert notifies, as Discord reads it: everyone, those online, or a
/// role. Anything else would notify nobody, and isn't kept.
fn mention_in(sent: &str) -> Option<String> {
    let sent = sent.trim();
    if matches!(sent, "@everyone" | "@here") {
        return Some(sent.to_string());
    }
    let role = ROLE.captures(sent)?;
    let role_id = role.get(1).or_else(|| role.get(2))?;
    Some(format!("<@&{}>", role_id.as_str()))
}

pub async fn save(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, |rights| rights.can_configure).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    match change_followed(&engine, &member, &sent).await? {
        Some(follow) => Ok(Json(follow).into_response()),
        None => Ok(forward_to_bot(request).await),
    }
}

/// The same for a page: `None` for one that isn't followed yet, which is the bot's.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    enter(&engine.db, member, |rights| rights.can_configure).await?;
    change_followed(engine, member, sent).await
}

async fn change_followed(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let Some((kind, target)) = target_in(sent) else {
        return Err(wrong(&t("api.hugging_face_target_invalid")));
    };

    let followed = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Kind.eq(kind))
        .filter(Column::Target.eq(target.as_str()))
        .count(db)
        .await?;
    if followed == 0 {
        let follows = Entity::find()
            .filter(Column::GuildId.eq(guild_id))
            .count(db)
            .await?;
        if follows >= MOST_FOLLOWS {
            let most = MOST_FOLLOWS.to_string();
            return Err(wrong(&tf("api.hugging_face_too_many_follows", &[&most])));
        }
        return Ok(None);
    }

    let message = optional(sent, "message")?.map(str::trim);
    let message = message.filter(|message| !message.is_empty());
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        kind: Set(kind.to_string()),
        target: Set(target),
        discord_channel_id: Set(optional(sent, "discordChannelId")?.map(str::to_string)),
        mention: Set(optional(sent, "mention")?.and_then(mention_in)),
        message: Set(message.map(|message| cut(message, LONGEST_MESSAGE).to_string())),
        ..Default::default()
    };
    let key = [Column::GuildId, Column::Kind, Column::Target];
    let follow = create_or_change(db, row, &key).await?;

    let details = format!(
        "Suivi Hugging Face {} \"{}\" ajouté/mis à jour.",
        follow.kind, follow.target
    );
    written(engine, member, Service::HuggingFace, "Follow", &details).await;
    Ok(Some(shown_hugging_face(&follow)))
}
