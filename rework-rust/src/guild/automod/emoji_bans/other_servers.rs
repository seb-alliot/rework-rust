//! `GET /emoji-bans/search` and `/emoji-bans/sources/{source_id}`: the servers Kotbo knows
//! whose emojis can all be refused, and what one of them has.
//!
//! A private server Kotbo is in isn't told to another one, as on Discord.
use runique::sea_orm::{Condition, DerivePartialModel};
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};
use sea_query::{NullOrdering, Order};

use super::{AUTOMOD, sections};
use base_discord::server_content::expressions;
use base_web::response::Failure;
use base_writing::{format::is_discord_id, sent_values::cut_text};
use entities_measures::discord_external_guild::{self as external, Column, Entity};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    user::guilds::{self, Guilds},
};

const MOST_SERVERS: u64 = 20;
const LONGEST_SEARCH: usize = 100;
/// What Kotbo knows of a server only by being in it.
const PRIVATE_SOURCES: [&str; 2] = ["bot", "cache"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundServer {
    pub guild_id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub member_count: Option<i32>,
    pub kotbo_present: bool,
}

/// The emojis and the stickers of a server.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assets {
    pub kotbo_present: bool,
    pub emojis: Vec<Emoji>,
    pub stickers: Vec<Sticker>,
}

#[derive(Serialize)]
pub struct Emoji {
    pub id: String,
    pub name: String,
    pub animated: bool,
    pub url: String,
}

#[derive(Serialize)]
pub struct Sticker {
    pub id: String,
    pub name: String,
    pub url: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
pub struct SourceInPath {
    source_id: String,
}

async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(AUTOMOD))
    }
}

pub async fn read_found(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let servers = search(&engine.db, &member, &asked.q).await?;
    Ok(Json(json!({ "servers": servers })).into_response())
}

pub async fn read_assets(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SourceInPath { source_id }): Path<SourceInPath>,
) -> Result<Response, Failure> {
    Ok(Json(assets_of(&engine.db, &member, &source_id).await?).into_response())
}

/// What is read of a known server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "external::Entity")]
struct KnownServer {
    guild_id: String,
    name: String,
    icon: Option<String>,
    member_count: Option<i32>,
}

/// The servers whose name holds `searched`, or whose identifier it is, the largest first.
pub async fn search(
    db: &ADb,
    member: &InGuild,
    searched: &str,
) -> Result<Vec<FoundServer>, Failure> {
    enter(db, member).await?;
    let searched = cut_text(searched.trim(), LONGEST_SEARCH);
    if searched.is_empty() {
        return Ok(Vec::new());
    }
    let of_bot = guilds::of_bot().await?;
    let listed = of_bot.iter().filter(|server| server.is_discoverable);
    let listed = listed.map(|server| server.id.as_str());
    let mut named = Condition::any().add(Column::Name.ilike(like_pattern("%", searched, "%")));
    if is_discord_id(searched) {
        named = named.add(Column::GuildId.eq(searched));
    }
    // Filtered before the limit: private servers would empty the page otherwise.
    let is_public = Condition::any()
        .add(Column::Source.is_not_in(PRIVATE_SOURCES))
        .add(Column::GuildId.is_in(listed));
    let found = search!(Entity => GuildId ne member.guild_id.as_str())
        .into_select()
        .filter(named)
        .filter(is_public)
        .order_by_with_nulls(Column::MemberCount, Order::Desc, NullOrdering::Last)
        .limit(MOST_SERVERS)
        .into_partial_model::<KnownServer>()
        .all(db)
        .await?;
    let found = found.into_iter().map(|server| FoundServer {
        icon_url: icon_address(&server),
        kotbo_present: is_in(&of_bot, &server.guild_id),
        guild_id: server.guild_id,
        name: server.name,
        member_count: server.member_count,
    });
    Ok(found.collect())
}

/// The emojis and the stickers of the server `source_id`: none for one Kotbo isn't in, or
/// that is private.
pub async fn assets_of(db: &ADb, member: &InGuild, source_id: &str) -> Result<Assets, Failure> {
    enter(db, member).await?;
    if !is_discord_id(source_id) {
        return Ok(Assets::default());
    }
    let source: Option<String> = search!(Entity => GuildId eq source_id)
        .into_select()
        .select_only()
        .column(Column::Source)
        .into_tuple()
        .one(db)
        .await?;
    let Some(source) = source else {
        return Ok(Assets::default());
    };
    let of_bot = guilds::of_bot().await?;
    let server = of_bot.iter().find(|server| server.id == source_id);
    let is_private = PRIVATE_SOURCES.contains(&source.as_str());
    if server.is_none_or(|server| is_private && !server.is_discoverable) {
        return Ok(Assets::default());
    }
    let (emojis, stickers) = tokio::try_join!(
        expressions::emojis(source_id),
        expressions::stickers(source_id)
    )?;
    let emojis = emojis.into_iter().map(|emoji| Emoji {
        url: emoji.address(),
        id: emoji.id,
        name: emoji.name,
        animated: emoji.animated,
    });
    let stickers = stickers.into_iter().map(|sticker| Sticker {
        url: sticker.address(),
        id: sticker.id,
        name: sticker.name,
    });
    Ok(Assets {
        kotbo_present: true,
        emojis: emojis.collect(),
        stickers: stickers.collect(),
    })
}

fn is_in(of_bot: &Guilds, guild_id: &str) -> bool {
    of_bot.iter().any(|server| server.id == guild_id)
}

/// Where Discord serves the icon. Some are kept as a whole address already.
fn icon_address(server: &KnownServer) -> Option<String> {
    let icon = server.icon.as_deref().filter(|icon| !icon.is_empty())?;
    if icon.starts_with("http://") || icon.starts_with("https://") {
        return Some(icon.to_string());
    }
    let extension = if icon.starts_with("a_") { "gif" } else { "png" };
    let id = &server.guild_id;
    Some(format!(
        "https://cdn.discordapp.com/icons/{id}/{icon}.{extension}?size=128"
    ))
}
