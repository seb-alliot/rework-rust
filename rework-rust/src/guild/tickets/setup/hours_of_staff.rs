//! `GET /tickets/support-hours-auto`: the hours of the support as the staff is free,
//! open as soon as one of them is. Only offered: nothing is saved.
// Bot: ticketSupportHours.ts, `slotsFromAvailability`.
use std::collections::BTreeSet;

use runique::chrono::{Datelike, NaiveTime, TimeDelta, TimeZone, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::{serde_json::json, *};

use super::change_settings::enter_to_change;
use crate::formulaires::{Slot, slots_in};
use base_database::db::{now, read_column};
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use entities_servers::guild;
use entities_team::{staff_availability as availability, staff_member};
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};

#[derive(Serialize)]
struct SlotsAnswer {
    slots: Vec<Slot>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let own_id = (guild::Column::Id, member.guild_id.as_str());
    let (zone, staff, free) = tokio::try_join!(
        read_column::<guild::Entity, String>(db, guild::Column::Timezone, own_id),
        search!(staff_member::Entity => GuildId eq staff_data_id.as_str())
            .into_select()
            .select_only()
            .column(staff_member::Column::UserId)
            .into_tuple::<String>()
            .all(db),
        search!(availability::Entity => GuildId eq data_id.as_str())
            .into_select()
            .select_only()
            .columns([availability::Column::UserId, availability::Column::Cells])
            .into_tuple::<(String, Option<Vec<i32>>)>()
            .all(db),
    )?;
    // Whoever left the staff keeps their hours: they no longer count.
    let staff: HashSet<String> = staff.into_iter().collect();
    let cells: BTreeSet<i32> = free
        .into_iter()
        .filter(|(user_id, _)| staff.contains(user_id))
        .flat_map(|(_, cells)| cells.unwrap_or_default())
        .collect();
    let slots = slots_from(&cells, zone_of(zone.as_deref()), now());
    Ok(Json(SlotsAnswer { slots }).into_response())
}

/// `cells`: the hours somebody is free, as `day * 24 + hour` in UTC, from Monday. They
/// are read in `zone` with its clocks of this week, as the page of the availabilities does.
fn slots_from(cells: &BTreeSet<i32>, zone: Tz, now: NaiveDateTime) -> Vec<Slot> {
    const HOUR: u32 = 60;
    const DAY: u32 = 24 * HOUR;

    let since_monday = i64::from(now.weekday().num_days_from_monday());
    let monday = (now.date() - TimeDelta::days(since_monday)).and_time(NaiveTime::MIN);
    let starts: BTreeSet<(u32, u32)> = cells
        .iter()
        .map(|cell| {
            let at = zone.from_utc_datetime(&(monday + TimeDelta::hours(i64::from(*cell))));
            let minutes = at.hour() * HOUR + at.minute();
            (at.weekday().num_days_from_sunday(), minutes)
        })
        .collect();

    let mut ranges: Vec<(u32, u32, u32)> = Vec::new();
    for (day, from) in starts {
        let end = from + HOUR;
        let to = std::cmp::min(end, DAY);
        match ranges.last_mut() {
            Some((last_day, _, last_to)) if *last_day == day && *last_to >= from => *last_to = to,
            _ => ranges.push((day, from, to)),
        }
        // Where the clocks are half an hour off, the last hour ends on the next day.
        if end > DAY {
            ranges.push(((day + 1) % 7, 0, end - DAY));
        }
    }
    let clock = |minutes: u32| format!("{:02}:{:02}", minutes / HOUR % 24, minutes % HOUR);
    let slots = ranges
        .into_iter()
        .map(|(day, from, to)| json!({ "day": day, "from": clock(from), "to": clock(to) }));
    slots_in(&slots.collect())
}
