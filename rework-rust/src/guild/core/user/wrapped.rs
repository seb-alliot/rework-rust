//! `/api/user/wrapped/status` and `…/guilds/{guild_id}/status`: the Wrapped's
//! light status, for the dashboard's banner and menu. Indexed reads, never a
//! computation: the snapshots are made by the bot (`wrappedStatus.ts`).
use runique::prelude::*;
use runique::translation::t;

use super::access;
use crate::{
    network::{data_server, data_servers},
    wrapped::announcement::Announcement,
};
use base_auth::signed_in::SignedIn;
use base_discord::server_content::server;
use base_settings::text;
use base_web::{
    limits::rate_limiter,
    request::GuildInPath,
    response::{Failure, json_error},
};
use base_writing::{format::IsoDate, sent_values::date_in};
use entities_measures::member_daily_stat;
use entities_servers::guild;
use entities_wrapped_recaps::{wrapped_announcement, wrapped_guild_setting, wrapped_snapshot};

/// The year the Wrapped tells (`WRAPPED_YEAR`).
pub const YEAR: i32 = 2026;

/// 2026-12-24T23:00:00Z, midnight in Paris.
const DEFAULT_PUBLIC_FROM: i64 = 1_798_153_200;

/// Reads a member may make, per minute.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

/// When everybody may read it (`WRAPPED_PUBLIC_FROM`): 25 December at Paris's
/// midnight by default. Before, only the bot's administrators.
pub static PUBLIC_FROM: LazyLock<DateTime<Utc>> =
    LazyLock::new(|| date_set("WRAPPED_PUBLIC_FROM", DEFAULT_PUBLIC_FROM));

/// The date the variable `name` holds, `usual` (in seconds) without a
/// readable one.
pub fn date_set(name: &str, usual: i64) -> DateTime<Utc> {
    text(name)
        .and_then(|date| date_in(date.trim()))
        .map(|date| date.and_utc())
        .or_else(|| DateTime::from_timestamp(usual, 0))
        .unwrap_or_default()
}

pub async fn guild_status(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let user_id = session.user_id.as_str();
    if !READS.is_allowed(user_id) {
        return Ok(json_error(
            StatusCode::TOO_MANY_REQUESTS,
            &t("api.too_many_requests_moment"),
        ));
    }
    let unknown = || json_error(StatusCode::NOT_FOUND, &t("api.server_not_found"));
    let Some(guild_id) = path.guild_id.as_deref() else {
        return Ok(unknown());
    };
    let db = &engine.db;
    let is_bot_admin = access::is_bot_admin(db, user_id).await?;
    // The identifier proves nothing: the member must still be on the server.
    if !is_bot_admin && !is_still_member(guild_id, user_id).await {
        return Ok(unknown());
    }

    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();
    let snapshot = |kind: &'static str, user_id: &str| {
        wrapped_snapshot::Entity::find()
            .select_only()
            .column(wrapped_snapshot::Column::Route)
            .filter(wrapped_snapshot::Column::GuildId.eq(data_id))
            .filter(wrapped_snapshot::Column::UserId.eq(user_id))
            .filter(wrapped_snapshot::Column::Year.eq(YEAR))
            .filter(wrapped_snapshot::Column::Kind.eq(kind))
            .into_tuple::<String>()
            .one(db)
    };
    let (analytics, lock_override, server_route, member_route, announcement) = tokio::try_join!(
        guild::Entity::find_by_id(guild_id)
            .select_only()
            .column(guild::Column::AnalyticsEnabled)
            .into_tuple::<bool>()
            .one(db),
        wrapped_guild_setting::Entity::find_by_id(data_id)
            .select_only()
            .column(wrapped_guild_setting::Column::LockOverride)
            .into_tuple::<Option<bool>>()
            .one(db),
        // `server` and `staff` snapshots have no member.
        snapshot("server", ""),
        snapshot("member", user_id),
        wrapped_announcement::Entity::find()
            .select_only()
            .columns([
                wrapped_announcement::Column::Enabled,
                wrapped_announcement::Column::ChannelId,
            ])
            .filter(wrapped_announcement::Column::GuildId.eq(data_id))
            .into_tuple::<(bool, Option<String>)>()
            .one(db),
    )?;

    let open = is_published(is_bot_admin, lock_override.flatten());
    // Without the server's snapshot, made when it is first opened: `full`.
    let route = match (analytics, server_route.as_deref()) {
        (Some(true), Some("small")) => "small",
        (Some(true), _) => "full",
        _ => "none",
    };
    let (enabled, channel_id) = announcement.unwrap_or((true, None));
    Ok(Json(ServerStatus {
        available: route != "none" && open,
        open,
        public_from: IsoDate(PUBLIC_FROM.naive_utc()),
        route,
        has_member_snapshot: member_route.is_some(),
        announce: Announcement {
            enabled,
            channel_id,
        },
    })
    .into_response())
}

/// The Wrapped of a server, for a member.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServerStatus {
    available: bool,
    open: bool,
    public_from: IsoDate,
    route: &'static str,
    has_member_snapshot: bool,
    announce: Announcement,
}

/// The Wrappeds of a member.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GlobalStatus {
    public_from: IsoDate,
    open: bool,
    guilds: Vec<ActiveServer>,
}

/// A server the member was active on this year.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActiveServer {
    guild_id: String,
    open: bool,
    has_member_snapshot: bool,
}

/// The servers a member's year is looked for on, at most.
const MOST_SERVERS: u64 = 100;

/// `GET /api/user/wrapped/status`: on which servers the member was active
/// this year, and whether each one's Wrapped is open to them.
pub async fn global_status(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let user_id = session.user_id.as_str();
    if !READS.is_allowed(user_id) {
        return Ok(json_error(
            StatusCode::TOO_MANY_REQUESTS,
            &t("api.too_many_requests_moment"),
        ));
    }
    let db = &engine.db;
    let is_bot_admin = access::is_bot_admin(db, user_id).await?;
    let active: Vec<String> = member_daily_stat::Entity::find()
        .select_only()
        .column(member_daily_stat::Column::GuildId)
        .distinct()
        .filter(member_daily_stat::Column::UserId.eq(user_id))
        .filter(
            member_daily_stat::Column::DateKey
                .between(format!("{YEAR}-01-01"), format!("{YEAR}-12-31")),
        )
        .limit(MOST_SERVERS)
        .into_tuple()
        .all(db)
        .await?;

    let mut servers = Vec::new();
    if !active.is_empty() {
        let ids: Vec<&str> = active.iter().map(String::as_str).collect();
        // The settings and the snapshots of a server in a network are kept on
        // the one whose data it uses.
        let data_ids = data_servers(db, &ids).await;
        let shared: Vec<&str> = ids.iter().map(|id| data_id_of(id, &data_ids)).collect();
        let (with_analytics, overrides, with_snapshot) = tokio::try_join!(
            guild::Entity::find()
                .select_only()
                .column(guild::Column::Id)
                .filter(guild::Column::Id.is_in(ids.iter().copied()))
                .filter(guild::Column::AnalyticsEnabled.eq(true))
                .into_tuple::<String>()
                .all(db),
            wrapped_guild_setting::Entity::find()
                .select_only()
                .columns([
                    wrapped_guild_setting::Column::GuildId,
                    wrapped_guild_setting::Column::LockOverride,
                ])
                .filter(wrapped_guild_setting::Column::GuildId.is_in(shared.iter().copied()))
                .into_tuple::<(String, Option<bool>)>()
                .all(db),
            wrapped_snapshot::Entity::find()
                .select_only()
                .column(wrapped_snapshot::Column::GuildId)
                .filter(wrapped_snapshot::Column::UserId.eq(user_id))
                .filter(wrapped_snapshot::Column::Year.eq(YEAR))
                .filter(wrapped_snapshot::Column::Kind.eq("member"))
                .filter(wrapped_snapshot::Column::GuildId.is_in(shared.iter().copied()))
                .into_tuple::<String>()
                .all(db),
        )?;
        let overrides: HashMap<String, Option<bool>> = overrides.into_iter().collect();
        let with_snapshot: HashSet<String> = with_snapshot.into_iter().collect();
        servers.extend(with_analytics.into_iter().map(|id| {
            let kept_on = data_id_of(&id, &data_ids);
            let lock_override = overrides.get(kept_on).copied().flatten();
            ActiveServer {
                open: is_published(is_bot_admin, lock_override),
                has_member_snapshot: with_snapshot.contains(kept_on),
                guild_id: id,
            }
        }));
    }
    Ok(Json(GlobalStatus {
        public_from: IsoDate(PUBLIC_FROM.naive_utc()),
        open: is_published(is_bot_admin, None),
        guilds: servers,
    })
    .into_response())
}

/// The server the data of `id` are kept on.
fn data_id_of<'a>(id: &'a str, data_ids: &'a HashMap<String, String>) -> &'a str {
    data_ids.get(id).map_or(id, String::as_str)
}

/// The publication lock: before `PUBLIC_FROM`, only the bot's administrators
/// read. A server's override opens or closes it for that server.
pub fn is_published(is_bot_admin: bool, lock_override: Option<bool>) -> bool {
    is_bot_admin
        || lock_override == Some(true)
        || (Utc::now() >= *PUBLIC_FROM && lock_override != Some(false))
}

/// Whether Discord still counts the member on the server; not when it can't
/// tell.
async fn is_still_member(guild_id: &str, user_id: &str) -> bool {
    server::member(guild_id, user_id)
        .await
        .is_ok_and(|member| member.is_some())
}
