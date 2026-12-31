//! How many tickets a member may open, and how many one of the staff may have.
// Bot: ticketQuotaService.ts.
use runique::{chrono::TimeDelta, prelude::*};

use crate::{
    cycle::{channel::ticket_channel, limits::panel_types::PanelType},
    setup::settings::TicketSettings,
};
use base_database::db::now;
use entities_support::ticket::{Column, Entity, TicketStatus};

/// The tickets that take a place among those a member may have.
pub(in crate::cycle) const GOING_ON: [TicketStatus; 4] = [
    TicketStatus::Pending,
    TicketStatus::Queued,
    TicketStatus::Open,
    TicketStatus::Claimed,
];

/// Why a member may not open another ticket.
pub enum OverQuota {
    /// They have as many as `most` going on. The one to tell them of is the first that still
    /// waits, else the oldest.
    GoingOn { most: i32, told: Option<GoingOn> },
    /// They opened one too recently: not before then.
    TooSoon(NaiveDateTime),
    /// They opened `most` in so many hours: not before then.
    TooMany {
        most: i32,
        hours: i32,
        until: NaiveDateTime,
    },
}

/// A ticket that takes a place.
pub struct GoingOn {
    pub status: TicketStatus,
    pub channel_id: Option<String>,
    /// The server its channel is on, when it is the one of the staff.
    pub staff_server_guild_id: Option<String>,
}

impl GoingOn {
    /// Whether it waits for the staff, or for a place on Discord.
    fn is_waiting(&self) -> bool {
        matches!(self.status, TicketStatus::Pending | TicketStatus::Queued)
    }
}

/// A limit of the server, `usual` for one no limit can be.
fn limit(written: i32, usual: i32) -> i32 {
    if written >= 0 { written } else { usual }
}

/// What keeps the member from opening a ticket of this type, `None` when nothing does.
pub async fn over_quota(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    settings: &TicketSettings,
    kind: &PanelType,
) -> Result<Option<OverQuota>, DbErr> {
    if settings.ticket_quota_open_enabled {
        let most = kind.most_open;
        let most = most.unwrap_or_else(|| limit(settings.ticket_quota_open_max, 1));
        type Row = (TicketStatus, Option<String>, Option<String>);
        let going_on: Vec<Row> = Entity::find()
            .select_only()
            .columns([
                Column::Status,
                Column::ChannelId,
                Column::StaffServerGuildId,
            ])
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Status.is_in(GOING_ON))
            .order_by_asc(Column::CreatedAt)
            .into_tuple()
            .all(db)
            .await?;
        if going_on.len() >= most as usize {
            let mut going_on: Vec<GoingOn> = going_on
                .into_iter()
                .map(|(status, channel_id, staff_server_guild_id)| GoingOn {
                    status,
                    channel_id,
                    staff_server_guild_id,
                })
                .collect();
            let waiting = going_on.iter().position(GoingOn::is_waiting);
            let told = waiting.unwrap_or(0);
            return Ok(Some(OverQuota::GoingOn {
                most,
                told: (told < going_on.len()).then(|| going_on.swap_remove(told)),
            }));
        }
    }

    if settings.ticket_quota_cooldown_enabled {
        let minutes = kind.minutes_between;
        let minutes = minutes.unwrap_or_else(|| limit(settings.ticket_quota_cooldown_minutes, 30));
        let last = search!(Entity => GuildId eq data_id, UserId eq user_id, desc CreatedAt)
            .first(db)
            .await?;
        let until = last.map(|last| last.created_at + TimeDelta::minutes(i64::from(minutes)));
        if let Some(until) = until.filter(|until| now() < *until) {
            return Ok(Some(OverQuota::TooSoon(until)));
        }
    }
    if settings.ticket_quota_period_enabled {
        let most = kind.most_in_period;
        let most = most.unwrap_or_else(|| limit(settings.ticket_quota_period_max, 5));
        let hours = match settings.ticket_quota_period_hours {
            hours if hours > 0 => hours,
            _ => 24,
        };
        let window = TimeDelta::hours(i64::from(hours));
        let since = now() - window;
        let recent: Vec<NaiveDateTime> = search!(Entity =>
                GuildId eq data_id, UserId eq user_id, CreatedAt gte since, asc CreatedAt)
        .into_select()
        .select_only()
        .column(Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
        // A place is free once the oldest of those that take them all leaves the window.
        if let Some(oldest) = recent.len().checked_sub(most as usize) {
            let oldest = recent.get(oldest).copied().unwrap_or_else(now);
            return Ok(Some(OverQuota::TooMany {
                most,
                hours,
                until: oldest + window,
            }));
        }
    }
    Ok(None)
}

/// [`over_quota`] as Discord applies it: a ticket whose channel is gone keeps its member from
/// nothing, since they couldn't close it.
// Bot: ticketService.ts, `refuseIfQuotaExceeded`.
pub async fn keeps_out(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    settings: &TicketSettings,
    kind: &PanelType,
) -> Result<Option<OverQuota>, DbErr> {
    let over = over_quota(db, data_id, user_id, settings, kind).await?;
    if let Some(OverQuota::GoingOn {
        told: Some(ticket), ..
    }) = &over
        && !ticket.is_waiting()
        && let Some(channel_id) = ticket.channel_id.as_deref()
        && ticket_channel::read(channel_id).await.is_none()
    {
        return Ok(None);
    }
    Ok(over)
}

/// How many times a ticket may be restored, `None` without any limit.
// Bot: ticketQuotaService.ts, `resolveReopenMax`.
pub fn most_restored(settings: &TicketSettings, kind: Option<&PanelType>) -> Option<i32> {
    let of_type = kind.and_then(|kind| kind.most_reopened);
    settings
        .ticket_quota_reopen_enabled
        .then(|| of_type.unwrap_or_else(|| limit(settings.ticket_quota_reopen_max, 3)))
}

/// One of the staff who has as many tickets as the server wants, or more.
pub struct FullLoad {
    pub current: u64,
    pub most: i32,
    /// They may take no more; else they are only warned.
    pub is_blocking: bool,
}

/// The most one of the staff with these roles may have, and whether it blocks; `None`
/// without any limit.
fn staff_limit<'a>(
    settings: &TicketSettings,
    mut roles: impl Iterator<Item = &'a str>,
) -> Option<(i32, bool)> {
    let is_blocking = match settings.ticket_quota_staff_load_mode.as_str() {
        "BLOCK" => true,
        "WARN" => false,
        _ => return None,
    };
    let exempt = settings.ticket_quota_staff_load_bypass_role_ids.as_deref();
    let exempt = exempt.unwrap_or_default();
    let is_exempt = roles.any(|role| exempt.iter().any(|id| id == role));
    let most = limit(settings.ticket_quota_staff_load_max, 5);
    (!is_exempt).then_some((most, is_blocking))
}

/// Whether the member may take another ticket: `None` when they may. `data_id` is the
/// server whose rows are used, the `guild_id` of the ticket to take.
// Bot: ticketQuotaService.ts, `checkStaffTicketLoad`.
pub async fn full_load(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    role_ids: &[String],
    settings: &TicketSettings,
) -> Result<Option<FullLoad>, DbErr> {
    let limit = staff_limit(settings, role_ids.iter().map(String::as_str));
    let Some((most, is_blocking)) = limit else {
        return Ok(None);
    };
    let current = search!(Entity =>
        GuildId eq data_id, ClaimedById eq user_id,
        Status in ([TicketStatus::Open, TicketStatus::Claimed]))
    .count(db)
    .await?;
    let is_full = i64::try_from(current).is_ok_and(|current| current >= i64::from(most));
    Ok(is_full.then_some(FullLoad {
        current,
        most,
        is_blocking,
    }))
}

/// The same for the draw among the staff, their `load` known: those warned stay in it.
pub(in crate::cycle) fn is_full<'a>(
    settings: &TicketSettings,
    roles: impl Iterator<Item = &'a str>,
    load: i64,
) -> bool {
    staff_limit(settings, roles)
        .is_some_and(|(most, is_blocking)| is_blocking && load >= i64::from(most))
}
