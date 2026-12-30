//! What the staff is told of a meeting just planned.
use runique::{prelude::*, translation::Lang};

use crate::agenda::clock_of_server;
use base_scheduling::{time_zones::zone_of, written_dates};
use entities_team::{staff_meeting as meeting, staff_member};
use guild_core::network::data_server_of;
use member_notifications::{
    kinds::{MEETING_SCHEDULED, Severity},
    sending::{Notice, Ways, send_to_each},
};

/// Notifies everyone in the staff that a meeting is planned.
pub(super) async fn tell_staff(
    db: &ADb,
    guild_id: &str,
    planned: &meeting::Model,
    lang: Lang,
) -> Result<(), DbErr> {
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff = search!(staff_member::Entity => GuildId eq staff_data_id)
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple::<String>()
        .all(db)
        .await?;
    let when = hour_of(db, guild_id, planned, lang.code()).await?;
    let title = lang.get("bot.y6_staff_meeting_notif_title");
    let message = lang
        .get("bot.y6_staff_meeting_notif")
        .replace("{title}", &planned.title)
        .replace("{time}", &when);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &MEETING_SCHEDULED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some("/planning"),
        actor_id: None,
        data: None,
    };
    let staff = staff.iter().map(String::as_str);
    send_to_each(db, staff, &notice, Ways::default).await;
    Ok(())
}

/// When the meeting starts, on the clock it was planned with.
pub(super) async fn hour_of(
    db: &ADb,
    guild_id: &str,
    planned: &meeting::Model,
    lang: &str,
) -> Result<String, DbErr> {
    let zone = match &planned.timezone {
        Some(zone) => zone_of(Some(zone)),
        None => clock_of_server(db, guild_id).await?,
    };
    Ok(written_dates::short(planned.scheduled_at, zone, lang))
}
