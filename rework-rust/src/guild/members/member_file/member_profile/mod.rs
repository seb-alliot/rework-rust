//! `/api/dashboard/guilds/{guild_id}/members/{user_id}`: the sheet of a
//! member. Its summary tells what they weigh on the server and what deserves
//! the staff's attention, with their statistics and the climate of their
//! messages; its timeline lists everything that happened to them.
mod climate;
pub mod linked_accounts;
mod statistics;
mod summary;
mod timeline;

use chrono::NaiveDate;
use chrono_tz::Tz;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use self::timeline::Asked;
use base_database::db::read_column;
use base_web::response::Failure;
use base_writing::{format::is_discord_id, sent_values::date_in};
use entities_protection::aegis_config;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

pub(crate) use summary::{RECENT_WARNS, STILL_IN_FORCE};

/// The module the sheet belongs to, and its section.
pub(crate) const MEMBERS: &str = "members";

const DEFAULT_TIMEZONE: Tz = Tz::Europe__Paris;

/// The climate never covers more days than this.
const MOST_CLIMATE_DAYS: i64 = 30;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Period {
    days: String,
    tz: String,
}

/// `GET /members/{user_id}/summary?days=&tz=`
pub async fn read_summary(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    Query(period): Query<Period>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = enter(db, &member, &user_id).await?;
    let guild_id = member.guild_id.as_str();
    let days = statistics::days_in(&period.days);
    let (zone, data_id) = tokio::join!(
        reading_zone(db, guild_id, &period.tz),
        data_server(db, guild_id),
    );
    let zone = zone?;
    let servers = Servers {
        own: guild_id,
        data: &data_id,
    };

    let summary = summary::summary_of_member(db, servers, &user_id, zone);
    let statistics = async {
        statistics::statistics_of_member(db, servers, &user_id, days, zone)
            .await
            .inspect_err(
                |error| tracing::warn!(%error, %user_id, "statistiques du membre illisibles"),
            )
            .ok()
    };
    let climate = async {
        if !is_aegis_used(db, servers.data).await {
            return None;
        }
        let days = days.min(MOST_CLIMATE_DAYS);
        // The excerpts of messages stay with those who moderate.
        climate::climate_of_member(db, guild_id, &user_id, days, member.access.can_moderate())
            .await
            .inspect_err(|error| tracing::warn!(%error, %user_id, "climat du membre illisible"))
            .ok()
    };
    let (summary, statistics, climate) = tokio::join!(summary, statistics, climate);
    Ok(Json(Sheet {
        summary,
        insights: statistics,
        climate,
    })
    .into_response())
}

#[derive(Serialize)]
struct Sheet {
    summary: summary::Summary,
    insights: Option<statistics::Statistics>,
    climate: Option<climate::ShownClimateOfMember>,
}

/// `GET /members/{user_id}/timeline?before=&categories=&limit=`
pub async fn read_timeline(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let user_id = enter(db, &member, &user_id).await?;
    let before = match asked.before.as_str() {
        "" => None,
        written => Some(date_in(written).ok_or_else(|| refused("api.member_cursor_invalid"))?),
    };
    let data_id = data_server(db, &member.guild_id).await;
    let servers = Servers {
        own: &member.guild_id,
        data: &data_id,
    };
    Ok(Json(
        Box::pin(timeline::timeline_of_member(
            db, servers, &user_id, before, &asked,
        ))
        .await,
    )
    .into_response())
}

/// A server and the one whose data it uses: in a network, some tables stay
/// each server's own and the others are the main server's.
#[derive(Clone, Copy)]
pub struct Servers<'a> {
    pub own: &'a str,
    pub data: &'a str,
}

/// Refuses a member the section is closed to, then gives the identifier of the
/// member to show: the dashboard may write it `!123`, as in a mention.
async fn enter(db: &ADb, member: &InGuild, sent: &str) -> Result<String, Failure> {
    let rights = Sections::of(db, member, MEMBERS).await?.rights(MEMBERS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(MEMBERS));
    }
    let user_id = sent.strip_prefix('!').unwrap_or(sent);
    if !is_discord_id(user_id) {
        return Err(refused("api.member_id_invalid"));
    }
    Ok(user_id.to_string())
}

/// The time zone the hours are shown in: the reader's when they sent one that
/// exists, the server's otherwise.
pub async fn reading_zone(db: &ADb, guild_id: &str, sent: &str) -> Result<Tz, DbErr> {
    if let Ok(zone) = sent.parse() {
        return Ok(zone);
    }
    let saved = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, guild_id),
    )
    .await?;
    Ok(saved
        .and_then(|name| name.parse().ok())
        .unwrap_or(DEFAULT_TIMEZONE))
}

/// Whether the server ever set Aegis up. A failure hides the climate instead of
/// the whole sheet.
async fn is_aegis_used(db: &ADb, data_id: &str) -> bool {
    aegis_config::Entity::find()
        .filter(aegis_config::Column::GuildId.eq(data_id))
        .count(db)
        .await
        .is_ok_and(|configs| configs > 0)
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// Rounds as JavaScript does: a half goes up, also below zero.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

/// `number` with one decimal.
fn to_tenth(number: f64) -> f64 {
    rounded(number * 10.0) / 10.0
}

/// A day as the statistics name it: `2026-12-21`.
fn day_key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}
