//! Whether a member may appeal, and what they may contest.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::current_lang, utils::aliases::ADb};

use crate::ban_appeals::{server_rules::ServerRules, staff_message::is_open, wording::kind_label};
use base_database::db::now;
use base_discord::{DiscordError, members::bans};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_sanctions::{
    ban_appeal::{self as appeal, BanAppealStatus},
    ban_appeal_blacklist as blacklist, sanction,
};

const MOST_SHOWN: u64 = 50;

/// What keeps a member from appealing, by the name the pages know it under.
pub enum Blocked {
    NotBanned,
    Blacklisted,
    ActiveAppeal,
    Cooldown { until: NaiveDateTime },
    NothingToAppeal,
}

impl Blocked {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NotBanned => "not_banned",
            Self::Blacklisted => "blacklisted",
            Self::ActiveAppeal => "active_appeal",
            Self::Cooldown { .. } => "cooldown",
            Self::NothingToAppeal => "nothing_to_appeal",
        }
    }
}

/// What a member may contest.
pub struct Open {
    pub is_banned: bool,
    pub ban_reason: Option<String>,
    pub sanctions: Vec<sanction::Model>,
    pub most_at_once: usize,
}

pub async fn of(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    rules: &ServerRules,
) -> Result<Result<Open, Blocked>, Failure> {
    let barred = search!(blacklist::Entity => GuildId eq data_id, UserId eq user_id).count(db);
    let last =
        search!(appeal::Entity => GuildId eq data_id, UserId eq user_id, desc CreatedAt).first(db);
    let (barred, last) = tokio::try_join!(barred, last)?;
    if barred > 0 {
        return Ok(Err(Blocked::Blacklisted));
    }
    if let Some(last) = last {
        if is_open(&last.status) {
            return Ok(Err(Blocked::ActiveAppeal));
        }
        if last.status == BanAppealStatus::DeniedPermanent {
            return Ok(Err(Blocked::Blacklisted));
        }
        if last.status == BanAppealStatus::Denied
            && let Some(decided_at) = last.decided_at
        {
            let days = rules.cooldown_after(db, &last.id).await?;
            let until = decided_at + TimeDelta::days(days);
            if until > now() {
                return Ok(Err(Blocked::Cooldown { until }));
            }
        }
    }

    let kinds = rules.contestable();
    let ban = if kinds.contains(&"BAN") || kinds.contains(&"TEMP_BAN") {
        match bans::of(guild_id, user_id).await {
            Ok(ban) => ban,
            // The bot isn't allowed to read the bans.
            Err(DiscordError::Refused(_)) => None,
            Err(error) => return Err(error.into()),
        }
    } else {
        None
    };
    let sanctions = contestable(db, data_id, user_id, rules, &kinds).await?;
    if ban.is_none() && sanctions.is_empty() {
        // Clearer to a member who never got anything else.
        return Ok(Err(if kinds == ["BAN"] {
            Blocked::NotBanned
        } else {
            Blocked::NothingToAppeal
        }));
    }
    Ok(Ok(Open {
        is_banned: ban.is_some(),
        ban_reason: ban.and_then(|ban| ban.reason),
        sanctions,
        most_at_once: rules.most_at_once(),
    }))
}

/// The sanctions of the member still open to an appeal: neither cancelled, nor locked,
/// nor too old.
async fn contestable(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    rules: &ServerRules,
    kinds: &[&str],
) -> Result<Vec<sanction::Model>, DbErr> {
    let kinds: Vec<sanction::SanctionType> =
        kinds.iter().filter_map(|kind| kind.parse().ok()).collect();
    if kinds.is_empty() {
        return Ok(Vec::new());
    }
    let mut open = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId eq user_id, Kind in (kinds),
        Appealable eq true, ArchivedAt isnull, desc CreatedAt);
    let window = rules.0.as_ref().and_then(|saved| saved.appeal_window_days);
    if let Some(days) = window.filter(|days| *days > 0) {
        let since = now() - TimeDelta::days(i64::from(days));
        open = open.filter(sanction::Column::CreatedAt.gte(since));
    }
    open.limit(MOST_SHOWN).all(db).await
}

/// Whether the member may appeal, as the page reads it.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Shown {
    #[serde(rename_all = "camelCase")]
    Open {
        eligible: bool,
        banned: bool,
        ban_reason: Option<String>,
        sanctions: Vec<ShownSanction>,
        max_selectable: usize,
    },
    #[serde(rename_all = "camelCase")]
    Blocked {
        eligible: bool,
        blocked_by: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        cooldown_ends_at: Option<String>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSanction {
    id: String,
    #[serde(rename = "type")]
    kind: &'static str,
    type_label: String,
    reason: String,
    status: &'static str,
    duration_seconds: Option<i32>,
    expires_at: Option<String>,
    created_at: String,
    moderator_tag: Option<String>,
}

impl From<Result<Open, Blocked>> for Shown {
    fn from(eligibility: Result<Open, Blocked>) -> Self {
        match eligibility {
            Ok(open) => Self::Open {
                eligible: true,
                banned: open.is_banned,
                ban_reason: open.ban_reason,
                sanctions: open.sanctions.into_iter().map(ShownSanction::of).collect(),
                max_selectable: open.most_at_once,
            },
            Err(blocked) => Self::Blocked {
                eligible: false,
                blocked_by: blocked.name(),
                cooldown_ends_at: match &blocked {
                    Blocked::Cooldown { until } => Some(iso_date(until)),
                    _ => None,
                },
            },
        }
    }
}

impl ShownSanction {
    fn of(given: sanction::Model) -> Self {
        let kind = given.kind.db_value();
        Self {
            id: given.id,
            kind,
            type_label: kind_label(kind, current_lang()),
            reason: given.reason,
            status: given.status.db_value(),
            duration_seconds: given.duration_seconds,
            expires_at: given.expires_at.as_ref().map(iso_date),
            created_at: iso_date(&given.created_at),
            moderator_tag: given.moderator_tag,
        }
    }
}
