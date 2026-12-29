//! How many tickets a member may open, and how many one of the staff may have.
// Bot: ticketQuotaService.ts.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::panel_types::PanelType;
use crate::setup::settings::TicketSettings;
use base_database::db::now;
use entities_support::ticket::{Column, Entity, TicketStatus};

/// The tickets that take a place among those a member may have.
const GOING_ON: [TicketStatus; 4] = [
    TicketStatus::Pending,
    TicketStatus::Queued,
    TicketStatus::Open,
    TicketStatus::Claimed,
];

/// Why a member may not open another ticket.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverQuota {
    /// One they asked for still waits for the staff, or for a place.
    Pending,
    /// All their places are taken, or they opened one too recently.
    Full,
}

/// A limit of the server, `usual` for one no limit can be.
fn limit(written: i32, usual: i32) -> i32 {
    if written >= 0 { written } else { usual }
}

/// What keeps the member from opening a ticket of this type, `None` when nothing does.
pub(crate) async fn over_quota(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    settings: &TicketSettings,
    kind: &PanelType,
) -> Result<Option<OverQuota>, DbErr> {
    if settings.ticket_quota_open_enabled {
        let most = kind.most_open;
        let most = most.unwrap_or_else(|| limit(settings.ticket_quota_open_max, 1));
        let going_on: Vec<TicketStatus> = Entity::find()
            .select_only()
            .column(Column::Status)
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Status.is_in(GOING_ON))
            .order_by_asc(Column::CreatedAt)
            .into_tuple()
            .all(db)
            .await?;
        if going_on.len() >= most as usize {
            let waits = |status: &TicketStatus| {
                matches!(status, TicketStatus::Pending | TicketStatus::Queued)
            };
            return Ok(Some(match going_on.iter().find(|status| waits(status)) {
                Some(TicketStatus::Pending) => OverQuota::Pending,
                _ => OverQuota::Full,
            }));
        }
    }

    let opened_since = |since: NaiveDateTime| search!(Entity => GuildId eq data_id, UserId eq user_id, CreatedAt gt since);
    if settings.ticket_quota_cooldown_enabled {
        let minutes = kind.minutes_between;
        let minutes = minutes.unwrap_or_else(|| limit(settings.ticket_quota_cooldown_minutes, 30));
        let since = now() - TimeDelta::minutes(i64::from(minutes));
        if minutes > 0 && opened_since(since).count(db).await? > 0 {
            return Ok(Some(OverQuota::Full));
        }
    }
    if settings.ticket_quota_period_enabled {
        let most = kind.most_in_period;
        let most = most.unwrap_or_else(|| limit(settings.ticket_quota_period_max, 5));
        let hours = match settings.ticket_quota_period_hours {
            hours if hours > 0 => hours,
            _ => 24,
        };
        let since = now() - TimeDelta::hours(i64::from(hours));
        if opened_since(since).count(db).await? >= most as u64 {
            return Ok(Some(OverQuota::Full));
        }
    }
    Ok(None)
}

/// How many times a ticket may be restored, `None` without any limit.
// Bot: ticketQuotaService.ts, `resolveReopenMax`.
pub(crate) fn most_restored(settings: &TicketSettings, kind: Option<&PanelType>) -> Option<i32> {
    let of_type = kind.and_then(|kind| kind.most_reopened);
    settings
        .ticket_quota_reopen_enabled
        .then(|| of_type.unwrap_or_else(|| limit(settings.ticket_quota_reopen_max, 3)))
}

/// Whether one of the staff, with these roles and `load` tickets, may take no more.
// Bot: ticketQuotaService.ts, `checkStaffTicketLoad`.
pub(super) fn is_full<'a>(
    settings: &TicketSettings,
    mut roles: impl Iterator<Item = &'a str>,
    load: i64,
) -> bool {
    let exempt = settings.ticket_quota_staff_load_bypass_role_ids.as_deref();
    let exempt = exempt.unwrap_or_default();
    let most = limit(settings.ticket_quota_staff_load_max, 5);
    settings.ticket_quota_staff_load_mode == "BLOCK"
        && load >= i64::from(most)
        && !roles.any(|role| exempt.iter().any(|id| id == role))
}
