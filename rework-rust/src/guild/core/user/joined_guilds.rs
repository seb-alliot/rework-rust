//! `/api/user/member-guilds`: the servers with the bot the member is on, whether or not
//! they open the dashboard: a Wrapped is for every member.
use runique::{prelude::*, utils::aliases::ADb};

use super::guilds::{self, Guild};
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::{custom_domain::is_closed_here, response::Failure};
use base_writing::format::name_sort_key;
use entities_servers::guild;

/// A server the member is on.
#[derive(Serialize)]
pub struct JoinedGuild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Serialize)]
struct JoinedGuilds {
    guilds: Vec<JoinedGuild>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let guilds = joined_guilds(&engine.db, &session).await?;
    Ok(Json(JoinedGuilds { guilds }).into_response())
}

/// Those whose activity is measured, by name.
pub async fn joined_guilds(db: &ADb, session: &Session) -> Result<Vec<JoinedGuild>, Failure> {
    let Some(token) = session.access_token() else {
        return Ok(Vec::new());
    };
    let (mine, present) = tokio::try_join!(
        guilds::of_member(&session.user_id, &token, false),
        guilds::of_bot(),
    )?;
    let present: HashSet<&str> = present.iter().map(|guild| guild.id.as_str()).collect();
    let shared: Vec<&Guild> = mine
        .iter()
        .filter(|guild| present.contains(guild.id.as_str()) && !is_closed_here(&guild.id, false))
        .collect();
    let ids: Vec<&str> = shared.iter().map(|guild| guild.id.as_str()).collect();
    let measured: Vec<String> = search!(guild::Entity => Id in (ids), AnalyticsEnabled eq true)
        .into_select()
        .select_only()
        .column(guild::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let measured: HashSet<String> = measured.into_iter().collect();
    let mut joined: Vec<JoinedGuild> = shared
        .into_iter()
        .filter(|guild| measured.contains(&guild.id))
        .map(|guild| JoinedGuild {
            id: guild.id.clone(),
            name: guild.name.clone(),
            icon: guild.icon.clone(),
        })
        .collect();
    joined.sort_by_cached_key(|guild| name_sort_key(&guild.name));
    Ok(joined)
}
