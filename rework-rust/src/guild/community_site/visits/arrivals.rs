//! Who joined the server through its site.
use runique::chrono::{NaiveDate, NaiveTime};
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use entities_measures::{guild_invite, member_invite};
use entities_websites::community_site as site;

const MOST_ARRIVALS: u64 = 50_000;
/// A member who stays that long counts as kept.
const KEPT_AFTER_DAYS: i64 = 7;
/// The name the "Join" button gives the invitations it makes
/// (`SITE_INVITE_SOURCE_LABEL` of the bot).
const SITE_INVITES: &str = "Site web";

/// Those who joined through the site's invitations.
#[derive(Default)]
pub(super) struct Arrivals {
    pub(super) came: usize,
    /// Arrived long enough ago to tell whether they stayed.
    pub(super) eligible: usize,
    pub(super) kept: usize,
    /// `false` when no invitation tells the site's arrivals from the others.
    pub(super) is_known: bool,
}

/// The arrivals since `first_day` through the invitations the "Join" button
/// made and the one the site was given, both on the server itself.
pub(super) async fn arrivals_since(
    db: &ADb,
    site: &site::Model,
    first_day: NaiveDate,
) -> Result<Arrivals, DbErr> {
    let guild_id = site.guild_id.as_str();
    let mut codes: HashSet<String> = search!(guild_invite::Entity =>
        GuildId eq guild_id, SourceLabel eq SITE_INVITES)
    .into_select()
    .select_only()
    .column(guild_invite::Column::Code)
    .into_tuple::<String>()
    .all(db)
    .await?
    .into_iter()
    .collect();
    if let Some(code) = site.settings.get("joinInviteCode").and_then(Value::as_str) {
        codes.insert(code.to_string());
    }
    if codes.is_empty() {
        return Ok(Arrivals::default());
    }

    let stays: Vec<(NaiveDateTime, Option<NaiveDateTime>)> = search!(member_invite::Entity =>
        GuildId eq guild_id, InviteCode in (codes),
        JoinedAt gte first_day.and_time(NaiveTime::MIN))
    .into_select()
    .select_only()
    .columns([
        member_invite::Column::JoinedAt,
        member_invite::Column::LeftAt,
    ])
    .limit(MOST_ARRIVALS)
    .into_tuple()
    .all(db)
    .await?;

    let today = now();
    let long_enough = runique::chrono::Duration::days(KEPT_AFTER_DAYS);
    let mut arrivals = Arrivals {
        came: stays.len(),
        is_known: true,
        ..Arrivals::default()
    };
    for (joined_at, left_at) in stays {
        if today - joined_at < long_enough {
            continue;
        }
        arrivals.eligible += 1;
        if left_at.is_none_or(|left_at| left_at - joined_at >= long_enough) {
            arrivals.kept += 1;
        }
    }
    Ok(arrivals)
}
