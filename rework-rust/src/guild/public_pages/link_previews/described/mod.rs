//! What a link says of its page, from its address alone. A page behind a
//! sign-in tells what it is, never what it holds.
mod dashboard;
mod form;
mod leaderboards;
mod resources;
mod server_pages;

use reqwest::Url;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_query::Func;

use super::page::{Description, picture_of, said};
use base_discord::server_content::server;
use base_writing::{
    format::{grouped_number, is_discord_id},
    sent_values::cut_text,
};
use entities_kotbo_admin::bot_instance_stats as instance;

/// For a page of no server.
const USUAL_LANGUAGE: &str = "en";
/// The dashboard and its home are told in the language of the community.
const FRENCH: &str = "fr";
const LONGEST_PATH: usize = 512;

/// The path in `asked`, a path or a whole address: without its search nor a `/`
/// at the end.
pub fn path_in(asked: &str) -> String {
    let asked = asked.trim();
    let is_whole = asked
        .get(..8)
        .unwrap_or(asked)
        .to_ascii_lowercase()
        .starts_with("http");
    let whole = is_whole.then(|| Url::parse(asked).ok()).flatten();
    let path = whole.as_ref().map_or(asked, Url::path);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if path.contains("..") {
        return "/".to_string();
    }
    let path = format!("/{}", path.strip_prefix('/').unwrap_or(path));
    let path = match path.strip_suffix('/') {
        Some(short) if !short.is_empty() => short,
        _ => &path,
    };
    cut_text(path, LONGEST_PATH).to_string()
}

/// What `name` says in the search of an address.
pub fn asked_in(address: &str, name: &str) -> Option<String> {
    let (_, query) = address.split_once('?')?;
    let query = query.split('#').next().unwrap_or_default();
    Url::parse(&format!("http://x/?{query}"))
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// What the page at `asked` says, Kotbo alone for one nobody knows.
pub async fn described(db: &ADb, asked: &str) -> Description {
    let path = path_in(asked);
    match by_address(db, &path, asked).await {
        Ok(Some(description)) => return description,
        Ok(None) => {}
        Err(error) => tracing::error!(%error, path, "aperçu d'un lien illisible"),
    }
    dashboard::section(&path).unwrap_or_else(|| Description {
        picture: Some(picture_of(&path, "generic")),
        ..Description::usual(Lang::from(USUAL_LANGUAGE))
    })
}

async fn by_address(db: &ADb, path: &str, asked: &str) -> Result<Option<Description>, DbErr> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    match parts.as_slice() {
        [] => home(db).await.map(Some),
        ["transcripts", id] => resources::transcript(db, path, id).await,
        ["form", id] => form::form(db, path, id).await,
        ["appeal", guild_id] => resources::appeal(db, path, guild_id).await,
        ["verify", rest @ ..] => {
            let guild_id = rest.first().copied().filter(|id| is_discord_id(id));
            Ok(Some(resources::verification(db, guild_id).await))
        }
        ["sanction-evidence", file_id, ..] => {
            let share = asked_in(asked, "share").filter(|share| !share.is_empty());
            let shown = resources::evidence(db, path, file_id, share.as_deref()).await?;
            Ok(Some(shown))
        }
        ["profile", user_id, ..] if is_discord_id(user_id) => {
            Ok(Some(resources::profile(path, user_id).await))
        }
        [guild_id, rest @ ..] if is_discord_id(guild_id) => {
            let named = ["user", "userId", "member"];
            let member = named.iter().find_map(|name| asked_in(asked, name));
            let member = member.filter(|id| is_discord_id(id));
            server_pages::page(db, path, guild_id, rest, member.as_deref()).await
        }
        _ => Ok(None),
    }
}

/// The home of the dashboard, with how many servers and people Kotbo helps.
async fn home(db: &ADb) -> Result<Description, DbErr> {
    let sum = |column: instance::Column| Func::sum(Expr::col(column));
    let counted: Option<(Option<i64>, Option<i64>)> = instance::Entity::find()
        .select_only()
        .expr_as(sum(instance::Column::GuildCount), "servers")
        .expr_as(sum(instance::Column::UserCount), "people")
        .into_tuple()
        .one(db)
        .await?;
    let (servers, people) = counted.unwrap_or_default();
    let counts: Vec<String> = [servers, people]
        .into_iter()
        .flatten()
        .filter(|count| *count > 0)
        .map(|count| grouped_number(count, FRENCH))
        .collect();
    let version = if counts.is_empty() {
        "brand".to_string()
    } else {
        counts.join("-")
    };
    let lang = Lang::from(FRENCH);
    let title = said(&lang, "og_home_title", &[]);
    Ok(Description {
        picture: Some(picture_of("/", &version)),
        picture_text: title.clone(),
        title,
        text: said(&lang, "og_home_desc", &[]),
        ..Description::usual(lang)
    })
}

/// The name of the server; its identifier when the bot isn't on it, or when
/// Discord doesn't tell.
async fn name_of(guild_id: &str) -> String {
    let known = server::server(guild_id)
        .await
        .inspect_err(|error| tracing::warn!(%error, guild_id, "nom du serveur illisible"));
    known
        .ok()
        .and_then(|server| (*server).as_ref().map(|server| server.name.clone()))
        .unwrap_or_else(|| format!("Serveur {guild_id}"))
}

/// An identifier of the database as an address may hold it.
fn is_id(id: &str) -> bool {
    (6..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}
