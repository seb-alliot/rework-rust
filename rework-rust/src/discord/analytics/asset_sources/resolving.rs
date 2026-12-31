//! Asking Discord where an emoji or a sticker comes from, a few every minute. One it doesn't
//! know is asked for again a month later.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use super::{breaker, servers};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::{api::as_bot, pace::patiently},
    server_content::previews,
};
use discord_shared::checks::failures::Failed;
use entities_measures::discord_asset_source::{ActiveModel, Column, Entity};

const EACH_MINUTE: u64 = 20;
const UNKNOWN_FOR: TimeDelta = TimeDelta::days(30);

/// What Discord says of it.
enum Found {
    From(Source),
    /// Nobody can tell.
    Nobody,
    /// It isn't asked for now.
    Later,
}

/// Who owns it. All `None` for a sticker of Discord itself.
#[derive(Default)]
struct Source {
    id: Option<String>,
    name: Option<String>,
    icon: Option<String>,
}

impl From<servers::Server> for Source {
    fn from(server: servers::Server) -> Self {
        Self {
            id: Some(server.id.to_string()),
            name: Some(server.name),
            icon: server.icon,
        }
    }
}

/// How many may be asked for each minute.
fn each_minute() -> u64 {
    let set = base_settings::text("CONTENT_ASSET_RESOLVE_PER_MIN");
    let set = set.and_then(|written| written.trim().parse::<u64>().ok());
    set.filter(|many| *many > 0).unwrap_or(EACH_MINUTE)
}

pub async fn resolve_some(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let unknown_long_ago = Condition::all()
        .add(Column::Status.eq("unknown"))
        .add(Column::CheckedAt.lt(now() - UNKNOWN_FOR));
    let is_due = Condition::any()
        .add(Column::Status.eq("pending"))
        .add(unknown_long_ago);
    let due: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Kind])
        .filter(is_due)
        .order_by_asc(Column::CreatedAt)
        .limit(each_minute())
        .into_tuple()
        .all(db)
        .await?;
    for (id, kind) in due {
        let found = patiently(async {
            if kind == "sticker" {
                source_of_sticker(&id).await
            } else {
                source_of_emoji(&id).await
            }
        });
        match found.await {
            Ok(Found::From(source)) => save(db, &id, Some(source)).await?,
            Ok(Found::Nobody) => save(db, &id, None).await?,
            // `breaker` tells of the failures.
            Ok(Found::Later) | Err(_) => {}
        }
    }
    Ok(())
}

/// `source` is `None` when nobody can tell.
async fn save(db: &ADb, id: &str, source: Option<Source>) -> Result<(), DbErr> {
    use sea_query::ExprTrait;

    let mut changes = ActiveModel {
        checked_at: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    if let Some(source) = source {
        changes.status = Set("resolved".to_string());
        changes.source_guild_id = Set(source.id);
        changes.source_guild_name = Set(source.name);
        changes.source_guild_icon = Set(source.icon);
    } else {
        changes.status = Set("unknown".to_string());
    }
    Entity::update_many()
        .set(changes)
        .col_expr(Column::Attempts, Expr::col(Column::Attempts).add(1))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

/// What Discord answers at `path`; `None` for what it doesn't know, or doesn't show.
async fn ask<T: serde::de::DeserializeOwned>(path: &str) -> Result<Option<T>, DiscordError> {
    match as_bot(path).await {
        Ok(answer) => {
            breaker::note_success();
            Ok(Some(answer))
        }
        Err(DiscordError::Refused(400 | 404)) => {
            breaker::note_success();
            Ok(None)
        }
        Err(error) => {
            breaker::note_failure(&error);
            Err(error)
        }
    }
}

#[derive(Deserialize)]
struct EmojiSource {
    guild: Option<EmojiServer>,
    application: Option<Application>,
}

#[derive(Deserialize)]
struct EmojiServer {
    id: Option<String>,
    name: Option<String>,
    icon: Option<String>,
}

#[derive(Deserialize)]
struct Application {
    name: Option<String>,
}

/// Discord documents nowhere the address it is asked at: it may close it.
async fn source_of_emoji(id: &str) -> Result<Found, DiscordError> {
    if let Some(server) = servers::owner_of_emoji(id) {
        return Ok(Found::From(server.into()));
    }
    if !breaker::is_open() {
        return Ok(Found::Later);
    }
    let Some(found) = ask::<EmojiSource>(&format!("/emojis/{id}/source")).await? else {
        return Ok(Found::Nobody);
    };
    if let Some(server) = found.guild.filter(|server| server.id.is_some()) {
        return Ok(Found::From(Source {
            id: server.id,
            name: server.name,
            icon: server.icon,
        }));
    }
    let name = found.application.and_then(|application| application.name);
    let name = name.filter(|name| !name.is_empty());
    Ok(name.map_or(Found::Nobody, |name| {
        Found::From(Source {
            name: Some(name),
            ..Source::default()
        })
    }))
}

async fn source_of_sticker(id: &str) -> Result<Found, DiscordError> {
    /// A sticker of Discord itself.
    const OFFICIAL: u8 = 1;

    #[derive(Deserialize)]
    struct Sticker {
        #[serde(rename = "type")]
        kind: u8,
        guild_id: Option<String>,
    }

    if !breaker::is_open() {
        return Ok(Found::Later);
    }
    let Some(sticker) = ask::<Sticker>(&format!("/stickers/{id}")).await? else {
        return Ok(Found::Nobody);
    };
    if sticker.kind == OFFICIAL {
        return Ok(Found::From(Source::default()));
    }
    let Some(guild_id) = sticker.guild_id else {
        return Ok(Found::Nobody);
    };
    let known = guild_id.parse::<u64>().ok().and_then(servers::known);
    if let Some(server) = known {
        return Ok(Found::From(server.into()));
    }
    // A server Discord doesn't list keeps its number alone.
    let preview = previews::read(&guild_id).await.ok().flatten();
    let (name, icon) = preview.map_or((None, None), |shown| (Some(shown.name), shown.icon));
    Ok(Found::From(Source {
        id: Some(guild_id),
        name,
        icon,
    }))
}
