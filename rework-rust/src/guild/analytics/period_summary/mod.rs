//! The figures of a period: activity, moderation, team, arrivals and
//! departures, and who is there now. The bot's `GET /analytics` computes the
//! same (`dashboard/analytics.ts`), with more that needs every member of the
//! server at once: that address stays with the bot, the pages read this.
mod days;
mod members;
mod period;
mod sanctions;
mod team;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use self::{members::Faces, period::Period};
use super::{
    Asked, activity_heatmap::reading_zone, enter_to_read, kept_or_read, periods::text_asked,
};
use crate::{
    common::response::Failure,
    guild::{access::InGuild, members::live_counts, network::data_server},
};

const KEPT_SECONDS: u64 = 30;
/// The name of who left none, as the bot writes it.
const UNKNOWN: &str = "Inconnu";

/// Over `period` days, or from `startDate` to `endDate`; the half hours are
/// read in the time zone `tz`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let period = Period::asked(&asked)?;
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    let sent = |name| text_asked(&asked, name).unwrap_or_default();
    // Not the bot's key: this answer lacks what its other readers expect.
    let cache_key = format!(
        "analytics:summary:{guild_id}:{}:{}:{}:{}:{}",
        period.days,
        sent("startDate"),
        sent("endDate"),
        sent("granularity"),
        zone.name(),
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let (days, sanctions, latest, active, team, loyalty, movements, inviters, live) = tokio::try_join!(
            days::of(db, guild_id, &period, zone),
            sanctions::given(db, &data_id, &period),
            sanctions::latest(db, &data_id),
            sanctions::active(db, &data_id),
            team::of(db, &data_id, &period),
            members::loyalty(db, &data_id, &period),
            members::movements(db, &data_id),
            members::top_inviters(db, guild_id, &period),
            live_counts::counted(&engine, guild_id),
        )?;
        let moderators = sanctions::most_met(sanctions.iter().map(|given| given.moderator()));
        let targets = sanctions::most_met(sanctions.iter().map(|given| given.target()));
        let shown: Vec<&str> = moderators
            .iter()
            .chain(&targets)
            .map(|met| met.user_id)
            .chain(latest.iter().flat_map(sanctions::Latest::people))
            .chain(inviters.iter().map(|(inviter, _)| inviter.as_str()))
            .collect();
        let faces = Faces::of(db, &data_id, &shown).await?;

        let kinds = sanctions::Kinds::of(&sanctions);
        let totals = days::Totals::of(&days, &period);
        let performance = team.performance(&sanctions);
        let recent = sanctions::shown(&latest, &faces);
        let moderators: Vec<_> = moderators
            .iter()
            .map(|met| {
                json!({
                    "userId": met.user_id,
                    "moderatorTag": met.tag,
                    "count": met.count,
                    "avatarUrl": faces.picture(met.user_id),
                })
            })
            .collect();
        let targets: Vec<_> = targets
            .iter()
            .map(|met| {
                json!({
                    "userId": met.user_id,
                    "targetUserId": met.user_id,
                    "targetTag": met.tag,
                    "count": met.count,
                    "avatarUrl": faces.picture(met.user_id),
                })
            })
            .collect();
        let inviters: Vec<_> = inviters
            .iter()
            .map(|(inviter, count)| {
                json!({ "inviterId": inviter, "tag": faces.name(inviter), "count": count })
            })
            .collect();
        Ok(json!({
            "period": period.days,
            "timezone": zone.name(),
            "live": live.shown(),
            "totals": {
                "messages": totals.messages,
                "voiceMinutes": totals.voice,
                "joins": totals.joined,
                "leaves": totals.left,
                "netGrowth": totals.joined - totals.left,
                "activeDays": days.len(),
                "sanctions": sanctions.len(),
                "warns": kinds.warns,
                "kicks": kinds.kicks,
                "bans": kinds.bans,
                "timeouts": kinds.timeouts,
                "retentionRate": loyalty.retention_rate,
                "activeAbsences": team.absences,
                "totalStaff": team.size(),
                "inactiveMembers": loyalty.inactive,
                "avgTenureDays": loyalty.average_stay,
                "avgMeetingAttendance": team.attendance,
                "messagesTrend": totals.messages_trend,
            },
            "dailyTrend": days,
            "topInviters": inviters,
            "topModerators": moderators,
            "topSanctionedMembers": targets,
            "recentSanctions": recent,
            "moderation": {
                "totals": {
                    "warns": kinds.warns,
                    "kicks": kinds.kicks,
                    "bans": kinds.bans,
                    "timeouts": kinds.timeouts,
                },
                "recentSanctions": recent,
                "activeSanctions": active,
            },
            "staff": {
                "leaderboard": team.leaderboard(),
                "activeAbsences": team.absences,
                "totalStaff": team.size(),
                "meetings": team.meetings,
                "avgMeetingAttendance": team.attendance,
            },
            "recruitmentPipeline": team.pipeline(),
            "staffPerformance": performance,
            "recentJoins": movements.joined,
            "recentLeaves": movements.left,
        }))
    })
    .await
}
