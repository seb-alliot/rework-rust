//! `GET /api/site-admin/{guild_id}/votes`: the listings where the members vote
//! for the server, and who votes the most this month.
pub mod providers;
pub mod writing;

use runique::chrono::{Datelike, NaiveTime, TimeDelta};
use runique::chrono_tz::Europe::Paris;
use runique::{prelude::*, utils::aliases::ADb};

use super::{SiteMember, forbidden};
use base_database::{data_server::data_server, db::now};
use base_discord_people::identities::of_members;
use base_security::secret_box;
use base_web::{public_address::api_url, response::Failure};
use entities_websites::{site_vote as vote, site_vote_site as listing};

const COUNTED_OVER: TimeDelta = TimeDelta::days(30);
const TOP: u64 = 10;
const PICTURE: u16 = 64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VotesAnswer {
    vote_sites: Vec<Listing>,
    top_voters: Vec<Voter>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    provider: String,
    label: String,
    vote_url: String,
    cooldown_hours: i32,
    enabled: bool,
    sort_order: i32,
    has_key: bool,
    /// Where the listing tells of a vote, and what proves it is the listing:
    /// who manages the site copies both there.
    webhook_url: Option<String>,
    webhook_secret: Option<String>,
    #[serde(rename = "votes30d")]
    votes_30d: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voter {
    user_id: String,
    votes: i64,
    name: String,
    avatar_url: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    if !member.manage {
        return Err(forbidden());
    }
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let (vote_sites, top_voters) = tokio::try_join!(
        listings(db, &data_id),
        top_voters(db, &member.guild_id, &data_id),
    )?;
    Ok(Json(VotesAnswer {
        vote_sites,
        top_voters,
    })
    .into_response())
}

async fn listings(db: &ADb, data_id: &str) -> Result<Vec<Listing>, DbErr> {
    let rows = search!(listing::Entity => GuildId eq data_id, asc SortOrder, asc CreatedAt)
        .all(db)
        .await?;
    let since = now() - COUNTED_OVER;
    let counts: Vec<(String, i64)> =
        search!(vote::Entity => GuildId eq data_id, CreatedAt gte since)
            .into_select()
            .select_only()
            .column(vote::Column::VoteSiteId)
            .column_as(vote::Column::Id.count(), "votes")
            .group_by(vote::Column::VoteSiteId)
            .into_tuple()
            .all(db)
            .await?;
    let counts: HashMap<String, i64> = counts.into_iter().collect();
    let has = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.is_empty());
    let shown = rows.into_iter().map(|row| Listing {
        has_key: has(&row.verification_key),
        webhook_url: has(&row.webhook_secret)
            .then(|| format!("{}/api/site-votes/webhook/{}", api_url(), row.id)),
        webhook_secret: row.webhook_secret.as_deref().and_then(secret_box::open),
        votes_30d: counts.get(&row.id).copied().unwrap_or_default(),
        id: row.id,
        provider: row.provider,
        label: row.label,
        vote_url: row.vote_url,
        cooldown_hours: row.cooldown_hours,
        enabled: row.enabled,
        sort_order: row.sort_order,
    });
    Ok(shown.collect())
}

/// The start of the month in Paris, as the bot counts it: two hours before it
/// starts in UTC, in winter too.
fn start_of_month() -> NaiveDateTime {
    let today = Utc::now().with_timezone(&Paris).date_naive();
    let first = today - TimeDelta::days(i64::from(today.day0()));
    first.and_time(NaiveTime::MIN) - TimeDelta::hours(2)
}

async fn top_voters(db: &ADb, guild_id: &str, data_id: &str) -> Result<Vec<Voter>, DbErr> {
    let voters: Vec<(String, i64)> =
        search!(vote::Entity => GuildId eq data_id, CreatedAt gte start_of_month())
            .into_select()
            .select_only()
            .column(vote::Column::UserId)
            .column_as(vote::Column::Id.count(), "votes")
            .group_by(vote::Column::UserId)
            .order_by_desc(vote::Column::Id.count())
            .limit(TOP)
            .into_tuple()
            .all(db)
            .await?;
    let ids: Vec<&str> = voters.iter().map(|(id, _)| id.as_str()).collect();
    let mut people = of_members(db, guild_id, &ids, PICTURE).await?;
    let shown = voters.into_iter().map(|(user_id, votes)| {
        let (name, avatar_url) = match people.remove(&user_id) {
            Some(known) => (known.name, known.avatar_url),
            None => (user_id.clone(), None),
        };
        Voter {
            user_id,
            votes,
            name,
            avatar_url,
        }
    });
    Ok(shown.collect())
}
