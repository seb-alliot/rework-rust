//! The pages that open one thing: the record of a ticket, an appeal, a check, a piece of evidence, a profile. What is behind a sign-in is named
//! without saying whose it is.
use runique::chrono::Datelike;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_query::Func;

use super::{
    super::page::{Description, Media, picture_of, said},
    USUAL_LANGUAGE, is_id, name_of,
};
use base_discord::server_content::server;
use base_writing::format::{grouped_number, is_discord_id};
use entities_sanctions::{ban_appeal_config, sanction_evidence_file as evidence_file};
use entities_support::transcript;
use guild_core::{language::chosen, network::data_server};
use guild_moderation::written_reports::evidence_access::shared_link;

const FRENCH_MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
/// What starts each group of messages in the records kept as HTML.
const GROUP: &str = r#"<div class="message-group">"#;
/// The version of a picture that never changes.
const FIXED: &str = "v1";

/// The record of a ticket. Neither its channel, named after a member, nor who
/// spoke in it are told.
pub async fn transcript(db: &ADb, path: &str, id: &str) -> Result<Option<Description>, DbErr> {
    if !is_id(id) {
        return Ok(None);
    }
    let kept: Option<(String, NaiveDateTime, Option<i32>)> = transcript::Entity::find_by_id(id)
        .select_only()
        .columns([
            transcript::Column::GuildId,
            transcript::Column::CreatedAt,
            transcript::Column::MessageCount,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((guild_id, created_at, count)) = kept else {
        return Ok(None);
    };
    let count = match count {
        Some(count) => Some(i64::from(count)),
        None => counted_in_html(db, id)
            .await
            .inspect_err(|error| tracing::warn!(%error, id, "messages de l'archive non comptés"))
            .unwrap_or_default(),
    };
    let lang = chosen(db, &guild_id).await;
    let guild = name_of(&guild_id).await;
    let count = count.map_or_else(
        || "?".to_string(),
        |count| grouped_number(count, lang.code()),
    );
    let day = day_of(&created_at, &lang);
    let title = said(&lang, "og_transcript_title", &[("guild", &guild)]);
    let values = [("count", count.as_str()), ("date", day.as_str())];
    let version = created_at.and_utc().timestamp_millis().to_string();
    Ok(Some(Description {
        text: said(&lang, "og_transcript_desc", &values),
        picture: Some(picture_of(path, &version)),
        picture_text: title.clone(),
        title,
        author: Some(guild),
        kind: "article",
        is_listed: false,
        ..Description::usual(lang)
    }))
}

/// How many groups of messages the page of an old record holds. The page
/// weighs megabytes: the database counts.
async fn counted_in_html(db: &ADb, id: &str) -> Result<Option<i64>, DbErr> {
    let html = || Expr::col(transcript::Column::Html);
    let without = Func::cust("replace").args([html(), Expr::val(GROUP), Expr::val("")]);
    let lengths: Option<(Option<i32>, Option<i32>)> = transcript::Entity::find_by_id(id)
        .select_only()
        .expr_as(Func::char_length(html()), "whole")
        .expr_as(Func::char_length(Expr::expr(without)), "without")
        .into_tuple()
        .one(db)
        .await?;
    let group = GROUP.chars().count() as i64;
    Ok(match lengths {
        Some((Some(whole), Some(without))) => Some(i64::from(whole - without) / group),
        _ => None,
    })
}

/// `28 déc. 2026`, `Dec 28, 2026`.
fn day_of(date: &NaiveDateTime, lang: &Lang) -> String {
    if lang.code() != "fr" {
        return date.format("%b %d, %Y").to_string();
    }
    let month = FRENCH_MONTHS[date.month0() as usize];
    format!("{:02} {month} {}", date.day(), date.year())
}

/// The appeal form of a server, and whether it is open.
pub async fn appeal(db: &ADb, path: &str, guild_id: &str) -> Result<Option<Description>, DbErr> {
    if !is_discord_id(guild_id) {
        return Ok(None);
    }
    let data_id = data_server(db, guild_id).await;
    let is_open = search!(ban_appeal_config::Entity => GuildId eq data_id, Enabled eq true)
        .count(db)
        .await?
        > 0;
    let lang = chosen(db, guild_id).await;
    let guild = name_of(guild_id).await;
    let (text, version) = if is_open {
        ("og_appeal_desc", "open")
    } else {
        ("og_appeal_desc_closed", "closed")
    };
    let title = said(&lang, "og_appeal_title", &[("guild", &guild)]);
    Ok(Some(Description {
        text: said(&lang, text, &[("guild", &guild)]),
        picture: Some(picture_of(path, version)),
        picture_text: title.clone(),
        title,
        author: Some(guild),
        // Sent to one person, in private.
        is_listed: false,
        ..Description::usual(lang)
    }))
}

/// The check of an account. Its address holds a key used once: the picture
/// doesn't repeat it.
pub async fn verification(db: &ADb, guild_id: Option<&str>) -> Description {
    let (lang, guild, path) = match guild_id {
        Some(id) => {
            let path = format!("/verify/{id}");
            (chosen(db, id).await, Some(name_of(id).await), path)
        }
        None => (Lang::from(USUAL_LANGUAGE), None, "/verify".to_string()),
    };
    let title = match &guild {
        Some(guild) => said(&lang, "og_verify_title", &[("guild", guild)]),
        None => said(&lang, "og_verify_title_generic", &[]),
    };
    Description {
        text: said(&lang, "og_verify_desc", &[]),
        picture: Some(picture_of(&path, FIXED)),
        picture_text: title.clone(),
        title,
        author: guild,
        is_listed: false,
        ..Description::usual(lang)
    }
}

/// A piece of evidence. Only a link the staff signed (`share`) shows the file.
pub async fn evidence(
    db: &ADb,
    path: &str,
    file_id: &str,
    share: Option<&str>,
) -> Result<Description, DbErr> {
    let lang = Lang::from(USUAL_LANGUAGE);
    let title = said(&lang, "og_evidence_title", &[]);
    let neutral = Description {
        text: said(&lang, "og_evidence_desc", &[]),
        picture: Some(picture_of(path, FIXED)),
        picture_text: title.clone(),
        title,
        is_listed: false,
        ..Description::usual(lang)
    };
    let Some(link) = share.and_then(|share| shared_link(file_id, share)) else {
        return Ok(neutral);
    };
    let file: Option<(String, String)> = evidence_file::Entity::find_by_id(file_id)
        .select_only()
        .columns([
            evidence_file::Column::FileName,
            evidence_file::Column::MimeType,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((name, mime_type)) = file else {
        return Ok(neutral);
    };
    let is_shown = mime_type.starts_with("image/") || mime_type.starts_with("video/");
    let media = is_shown.then_some(Media {
        path: link,
        mime_type,
    });
    Ok(Description {
        title: name.clone(),
        picture_text: name,
        picture: neutral.picture.filter(|_| media.is_none()),
        media,
        text: neutral.text,
        is_listed: false,
        ..Description::usual(Lang::from(USUAL_LANGUAGE))
    })
}

/// The profile of a member: their name, which Discord tells to anyone.
pub async fn profile(path: &str, user_id: &str) -> Description {
    let lang = Lang::from(USUAL_LANGUAGE);
    let user = server::ask_user(user_id)
        .await
        .inspect_err(|error| tracing::warn!(%error, user_id, "compte Discord illisible"))
        .ok()
        .flatten();
    let name = user.map(|user| {
        let shown = user.global_name.filter(|name| !name.is_empty());
        shown.unwrap_or(user.username)
    });
    let title = match &name {
        Some(name) => said(&lang, "og_profile_title", &[("user", name)]),
        None => said(&lang, "og_profile_title_generic", &[]),
    };
    Description {
        text: said(&lang, "og_profile_desc", &[]),
        picture: Some(picture_of(path, FIXED)),
        picture_text: title.clone(),
        title,
        kind: "profile",
        is_listed: false,
        ..Description::usual(lang)
    }
}
