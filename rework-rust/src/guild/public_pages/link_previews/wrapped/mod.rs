//! The links to a Wrapped: `/wrapped`, which invites to open one's own,
//! `/w/{token}`, the one a member shared, and `/w/s/{guild_id}`, the public one
//! of a server.
//!
//! A private Wrapped, a link taken back and one that never was all answer the
//! same: nothing says which of the three it is.
mod shared_page;
mod subject;

use reqwest::Url;
use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::described::asked_in;
use base_writing::{format::is_discord_id, sent_values::cut_text};
use entities_wrapped_recaps::{wrapped_guild_setting as setting, wrapped_snapshot as snapshot};
use guild_core::{
    language::spoken_on,
    network::data_server,
    user::{
        wrapped::{YEAR, is_published},
        wrapped_share::shared_row,
    },
};
use shared_page::SharedPage;
use subject::{Kind, Subject};

const CARDS: usize = 4;
const LONGEST_TITLE: usize = 70;
const LONGEST_TOKEN: usize = 64;
const LONGEST_SERVER: usize = 24;
/// The layout of the figures the bot computes today.
const LAYOUT: i32 = 1;

/// What a link says of a Wrapped.
pub enum Shared {
    /// The link leads somewhere else.
    No,
    /// The Wrapped of a server nobody opened yet: the bot computes it.
    NotComputed,
    Yes(Box<SharedPage>),
}

/// The Wrapped the link `asked` leads to.
pub async fn shared(db: &ADb, asked: &str) -> Shared {
    let lang = asked_in(asked, "lang").and_then(|lang| match lang.as_str() {
        "fr" => Some("fr"),
        "en" => Some("en"),
        _ => None,
    });
    if let Some(page) = invitation(asked, lang) {
        return Shared::Yes(Box::new(page));
    }
    let without_place = asked.trim().split('#').next().unwrap_or_default();
    let path = without_place.split('?').next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let (found, path, pictures) = match parts.as_slice() {
        ["w", token] => {
            let written = runique::urlencoding::encode(cut_text(token, LONGEST_TOKEN));
            let pictures = format!("/api/og/wrapped/{written}");
            let path = format!("/w/{written}");
            (of_member(db, token, lang).await, path, pictures)
        }
        ["w", "s", guild_id] => {
            let written = runique::urlencoding::encode(cut_text(guild_id, LONGEST_SERVER));
            let pictures = format!("/api/og/wrapped/server/{written}");
            let path = format!("/w/s/{written}");
            let found = match of_server(db, guild_id, lang).await {
                Ok(OfServer::NotComputed) => return Shared::NotComputed,
                Ok(OfServer::Private) => Ok(None),
                Ok(OfServer::Public(subject)) => Ok(Some(*subject)),
                Err(error) => Err(error),
            };
            (found, path, pictures)
        }
        _ => return Shared::No,
    };
    let subject = found.unwrap_or_else(|error| {
        tracing::warn!(%error, "Wrapped partagé illisible pour l'aperçu");
        None
    });
    // Only the language asked for: the one of the server would say it exists.
    let subject = subject.unwrap_or_else(|| Subject::nobody(lang_of(lang)));
    Shared::Yes(Box::new(SharedPage {
        title: subject.heading(LONGEST_TITLE),
        open: subject.said("wrapped_share_open"),
        is_mosaic: asked_in(asked, "layout").as_deref() == Some("mosaic")
            && matches!(subject.kind, Kind::Server)
            && subject.figures.len() >= CARDS,
        subject,
        path,
        pictures,
        lang,
    }))
}

fn lang_of(asked: Option<&str>) -> Lang {
    Lang::from(asked.unwrap_or("fr"))
}

/// `/wrapped`, the link members paste for others to open their own.
fn invitation(asked: &str, lang: Option<&'static str>) -> Option<SharedPage> {
    let url = Url::parse("http://x").ok()?.join(asked).ok()?;
    let path = url.path();
    if path.strip_suffix('/').unwrap_or(path) != "/wrapped" {
        return None;
    }
    let guild_id = asked_in(asked, "guild").filter(|id| is_discord_id(id));
    let mut subject = Subject::nobody(lang_of(lang));
    subject.summary = subject.said("wrapped_launch_text");
    Some(SharedPage {
        title: subject.said("wrapped_launch_title"),
        open: subject.said("wrapped_launch_open"),
        subject,
        path: match guild_id {
            Some(id) => format!("/wrapped?guild={id}"),
            None => "/wrapped".to_string(),
        },
        pictures: "/api/og/wrapped/launch".to_string(),
        is_mosaic: false,
        lang,
    })
}

/// The language asked for, else the one the bot speaks on the server.
async fn spoken(db: &ADb, guild_id: &str, asked: Option<&str>) -> Lang {
    match asked {
        Some(lang) => Lang::from(lang),
        None => spoken_on(db, guild_id).await,
    }
}

async fn of_member(db: &ADb, token: &str, lang: Option<&str>) -> Result<Option<Subject>, DbErr> {
    let Some(row) = shared_row(db, token).await? else {
        return Ok(None);
    };
    let guild_id = row.data.pointer("/guild/id").and_then(Value::as_str);
    let lang = spoken(db, guild_id.unwrap_or(&row.guild_id), lang).await;
    Ok(Some(Subject::member(&row.data, lang)))
}

enum OfServer {
    /// Not open to everybody, or too small a server to have figures.
    Private,
    NotComputed,
    Public(Box<Subject>),
}

async fn of_server(db: &ADb, guild_id: &str, lang: Option<&str>) -> Result<OfServer, DbErr> {
    if !is_discord_id(guild_id) {
        return Ok(OfServer::Private);
    }
    let data_id = data_server(db, guild_id).await;
    let kept = setting::Entity::find_by_id(data_id.as_str())
        .one(db)
        .await?;
    let is_open =
        kept.is_some_and(|kept| kept.public_enabled && is_published(false, kept.lock_override));
    if !is_open {
        return Ok(OfServer::Private);
    }
    let row = search!(snapshot::Entity =>
        GuildId eq data_id.as_str(), UserId eq "", Year eq YEAR, Kind eq "server")
    .first(db)
    .await?;
    let usable = row.filter(|row| row.frozen_at.is_some() || row.schema_version == LAYOUT);
    let Some(row) = usable else {
        return Ok(OfServer::NotComputed);
    };
    let is_small = row.data.get("small").and_then(Value::as_bool) == Some(true)
        || row.data.pointer("/meta/route").and_then(Value::as_str) == Some("small");
    if is_small {
        return Ok(OfServer::Private);
    }
    let lang = spoken(db, guild_id, lang).await;
    let subject = Subject::server(&row.data, lang);
    Ok(OfServer::Public(Box::new(subject)))
}
