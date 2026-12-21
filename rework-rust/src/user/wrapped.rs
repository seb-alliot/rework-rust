//! `/api/user/wrapped/guilds/{guild_id}/status`: the Wrapped's light status,
//! for the dashboard's banner and menu. Indexed reads, never a computation:
//! the snapshots are made by the bot (`wrappedStatus.ts`).
use runique::prelude::*;
use runique::translation::t;
use serde_json::json;

use super::access;
use crate::{
    auth::signed_in::SignedIn,
    common::{
        format::iso_date,
        limits::rate_limiter,
        request::GuildInPath,
        response::{Failure, json_error},
    },
    discord::server,
    entities::{guild, wrapped_announcement, wrapped_guild_setting, wrapped_snapshot},
    guild::network::data_server,
    settings::text,
};

/// The year the Wrapped tells (`WRAPPED_YEAR`).
const YEAR: i32 = 2026;

/// 2026-12-24T23:00:00Z, midnight in Paris.
const DEFAULT_PUBLIC_FROM: i64 = 1_798_153_200;

/// Reads a member may make, per minute.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

/// When everybody may read it (`WRAPPED_PUBLIC_FROM`): 25 December at Paris's
/// midnight by default. Before, only the bot's administrators.
static PUBLIC_FROM: LazyLock<DateTime<Utc>> = LazyLock::new(|| {
    text("WRAPPED_PUBLIC_FROM")
        .and_then(|date| DateTime::parse_from_rfc3339(&date).ok())
        .map(|date| date.with_timezone(&Utc))
        .or_else(|| DateTime::from_timestamp(DEFAULT_PUBLIC_FROM, 0))
        .unwrap_or_default()
});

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
    let (announces, channel_id) = announcement.unwrap_or((true, None));
    Ok(Json(json!({
        "available": route != "none" && open,
        "open": open,
        "publicFrom": iso_date(&PUBLIC_FROM.naive_utc()),
        "route": route,
        "hasMemberSnapshot": member_route.is_some(),
        "announce": { "enabled": announces, "channelId": channel_id },
    }))
    .into_response())
}

/// The publication lock: before `PUBLIC_FROM`, only the bot's administrators
/// read. A server's override opens or closes it for that server.
fn is_published(is_bot_admin: bool, lock_override: Option<bool>) -> bool {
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
