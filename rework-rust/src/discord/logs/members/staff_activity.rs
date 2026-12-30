//! How much each member of the staff writes and talks, day by day (`recordStaffActivity`).
//! Added up in memory, and written every minute.
use std::{
    mem,
    ops::AddAssign,
    sync::{Mutex, PoisonError},
};

use runique::{
    chrono::NaiveTime,
    prelude::*,
    sea_orm::{Condition, TransactionTrait},
};
use sea_query::OnConflict;

use base_database::{data_server::data_servers_of, db::now};
use discord_shared::counts::adding_up::sum;
use entities_team::{staff_activity as activity, staff_member as staff};

const LINES: usize = 500;

#[derive(Clone, Copy, Default)]
struct Worked {
    messages: i32,
    minutes: i32,
}

impl AddAssign for Worked {
    fn add_assign(&mut self, more: Self) {
        self.messages += more.messages;
        self.minutes += more.minutes;
    }
}

/// By server, member and day.
type Counts = HashMap<(u64, u64, NaiveDate), Worked>;

static WAITING: LazyLock<Mutex<Counts>> = LazyLock::new(Mutex::default);

/// Whoever it is: only those of the staff are written.
pub fn add(guild: u64, member: u64, messages: i32, minutes: i32) {
    if messages == 0 && minutes == 0 {
        return;
    }
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let worked = Worked { messages, minutes };
    *waiting.entry((guild, member, now().date())).or_default() += worked;
}

pub async fn write_waiting(db: &ADb) {
    let counts = {
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        mem::take(&mut *waiting)
    };
    if counts.is_empty() {
        return;
    }
    if let Err(error) = write(db, &counts).await {
        tracing::warn!(%error, "activité du staff non enregistrée, nouvel essai à venir");
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        for (key, worked) in counts {
            *waiting.entry(key).or_default() += worked;
        }
    }
}

async fn write(db: &ADb, counts: &Counts) -> Result<(), DbErr> {
    let guilds: HashSet<String> = counts.keys().map(|(guild, ..)| guild.to_string()).collect();
    let guilds: Vec<&str> = guilds.iter().map(String::as_str).collect();
    // The staff and its activity are shared, or kept, together.
    let data_servers = data_servers_of(db, &guilds, staff::Entity).await;
    let data_id = |guild: u64| {
        let guild_id = guild.to_string();
        data_servers.get(&guild_id).cloned().unwrap_or(guild_id)
    };

    let mut members: HashMap<String, HashSet<String>> = HashMap::new();
    for (guild, member, _) in counts.keys() {
        let of_server = members.entry(data_id(*guild)).or_default();
        of_server.insert(member.to_string());
    }
    let staff = staff_among(db, members).await?;

    // Two servers of a network may count for the same person.
    let mut lines: HashMap<(String, String, NaiveDate), Worked> = HashMap::new();
    for ((guild, member, day), worked) in counts {
        let data_id = data_id(*guild);
        let who = (data_id, member.to_string());
        if let Some(id) = staff.get(&who) {
            let line = lines.entry((who.0, id.clone(), *day)).or_default();
            *line += *worked;
        }
    }
    if lines.is_empty() {
        return Ok(());
    }
    let rows: Vec<activity::ActiveModel> = lines.into_iter().map(row).collect();
    let transaction = db.begin().await?;
    for some in rows.chunks(LINES) {
        activity::Entity::insert_many(some.to_vec())
            .on_conflict(more_of_the_day())
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}

/// The line of each member of the staff, by server and account.
async fn staff_among(
    db: &ADb,
    members: HashMap<String, HashSet<String>>,
) -> Result<HashMap<(String, String), String>, DbErr> {
    let any = members
        .into_iter()
        .fold(Condition::any(), |any, (data_id, user_ids)| {
            let of_server = Condition::all()
                .add(staff::Column::GuildId.eq(data_id))
                .add(staff::Column::UserId.is_in(user_ids));
            any.add(of_server)
        });
    let rows: Vec<(String, String, String)> = staff::Entity::find()
        .filter(any)
        .select_only()
        .columns([
            staff::Column::GuildId,
            staff::Column::UserId,
            staff::Column::Id,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let rows = rows.into_iter();
    Ok(rows
        .map(|(data_id, user_id, id)| ((data_id, user_id), id))
        .collect())
}

fn row(
    ((guild_id, staff_id, day), worked): ((String, String, NaiveDate), Worked),
) -> activity::ActiveModel {
    activity::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id),
        staff_user_id: Set(staff_id),
        activity_date: Set(day.and_time(NaiveTime::MIN)),
        message_count: Set(worked.messages),
        voice_minutes: Set(worked.minutes),
        updated_at: Set(now()),
        ..Default::default()
    }
}

fn more_of_the_day() -> OnConflict {
    use activity::Column;

    let key = [Column::GuildId, Column::StaffUserId, Column::ActivityDate];
    OnConflict::columns(key)
        .value(Column::MessageCount, sum(Column::MessageCount))
        .value(Column::VoiceMinutes, sum(Column::VoiceMinutes))
        .update_column(Column::UpdatedAt)
        .to_owned()
}
