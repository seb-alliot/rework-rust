//! A role given on Discord puts its holder in the pole it stands for: before
//! the staff is shown, the grades follow the roles of its members. Once a
//! minute at most, together with the bot, which does the same.
mod written_grades;

use runique::prelude::serde_json::json;
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, tokio::task::JoinSet};

use base_database::{data_server::data_server_of, db::read_column};
use base_discord::{
    DiscordError,
    requests::recent::Recent,
    server_content::server::{self, Member},
};
use base_redis::connection::shared_redis;
use base_redis::shared_with_bot::{keep, kept};
use entities_servers::guild;
use entities_team::{
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role as grade,
};
use written_grades::{Change, bring_in, move_up, record};

const EVERY_SECONDS: u64 = 60;
const EVERY: Duration = Duration::from_secs(EVERY_SECONDS);
/// Past this, the page shows the grades as they are: the rest is written
/// aside, for the next one.
const LONGEST_WAIT: Duration = Duration::from_secs(3);
/// How many members come in one answer of Discord.
const PER_PAGE: i64 = 1000;
/// Members asked to Discord at the same time.
const CONCURRENCY: usize = 5;

/// Two pages opened at once wait for the same run.
static RUNS: LazyLock<Recent<()>> = LazyLock::new(|| Recent::new(EVERY, EVERY));

/// Never fails: the staff is shown with the grades it has.
pub(crate) async fn follow(engine: &AEngine, guild_id: &str, data_id: &str) {
    let engine = Arc::clone(engine);
    let (guild_id, data_id) = (guild_id.to_string(), data_id.to_string());
    let run = tokio::spawn(async move {
        // Redis remembers the last run, the bot's too, and forgets it when a
        // write changes the staff. This memory only serves without it.
        let asks_redis = shared_redis(&engine).is_some();
        let run = async {
            run_once(&engine, &guild_id, &data_id).await;
            Ok::<_, DiscordError>(())
        };
        let _ = RUNS.get(&guild_id, asks_redis, run).await;
    });
    let _ = tokio::time::timeout(LONGEST_WAIT, run).await;
}

async fn run_once(engine: &AEngine, guild_id: &str, data_id: &str) {
    let key = format!("guild:{guild_id}:staff_hierarchy_sync");
    if kept(engine, &key).await.is_some() {
        return;
    }
    if let Err(error) = bring_up_to_date(&engine.db, guild_id, data_id).await {
        tracing::warn!(%error, guild_id, "grades du staff non relus depuis Discord");
        return;
    }
    keep(engine, &key, &json!(true), EVERY_SECONDS).await;
}

/// A grade of a pole, and the Discord role that gives it.
type PoleGrade = (Option<String>, String, Option<String>, i32);

/// The place of a member in a pole: its line, theirs, the pole and their grade.
type Place = (String, String, String, String);

async fn bring_up_to_date(db: &ADb, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    let staff = search!(staff_member::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .into_tuple::<(String, String)>()
        .all(db);
    let (staff, grades) = tokio::try_join!(staff, all_grades(db, data_id))?;
    let has_role = grades.iter().any(|(_, _, role_id, _)| role_id.is_some());
    if staff.is_empty() || !has_role {
        return Ok(());
    }

    let accounts: Vec<&str> = staff.iter().map(|(_, user_id)| user_id.as_str()).collect();
    let roles = roles_on_discord(guild_id, &accounts).await;
    give(db, data_id, &staff, &grades, &roles).await
}

/// The same for one member, whose roles on Discord have just become `held`.
pub async fn follow_one(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    held: HashSet<String>,
) -> Result<(), DbErr> {
    let data_id: &str = &data_server_of(db, guild_id, staff_member::Entity).await;
    let staff: Vec<(String, String)> =
        search!(staff_member::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .columns([staff_member::Column::Id, staff_member::Column::UserId])
            .into_tuple()
            .all(db)
            .await?;
    if staff.is_empty() {
        return Ok(());
    }
    let grades = all_grades(db, data_id).await?;
    let roles = HashMap::from([(user_id.to_string(), held)]);
    give(db, data_id, &staff, &grades, &roles).await
}

/// The highest first: it is the one a member gets in the pole.
async fn all_grades(db: &ADb, data_id: &str) -> Result<Vec<PoleGrade>, DbErr> {
    search!(grade::Entity =>
        GuildId eq data_id, Enabled eq true, HierarchyId not_null, desc Level, asc SortOrder,
        asc CreatedAt)
    .into_select()
    .select_only()
    .columns([
        grade::Column::HierarchyId,
        grade::Column::Name,
        grade::Column::DiscordRoleId,
        grade::Column::Level,
    ])
    .into_tuple::<PoleGrade>()
    .all(db)
    .await
}

/// Writes the grades that the `roles` of the `staff` give them.
async fn give(
    db: &ADb,
    data_id: &str,
    staff: &[(String, String)],
    grades: &[PoleGrade],
    roles: &HashMap<String, HashSet<String>>,
) -> Result<(), DbErr> {
    if roles.is_empty() {
        return Ok(());
    }
    let lines = staff.iter().map(|(line, _)| line.as_str());
    let places: Vec<Place> = pole_grade::Entity::find()
        .select_only()
        .columns([
            pole_grade::Column::Id,
            pole_grade::Column::StaffMemberId,
            pole_grade::Column::HierarchyId,
            pole_grade::Column::Grade,
        ])
        .filter(pole_grade::Column::StaffMemberId.is_in(lines))
        .into_tuple()
        .all(db)
        .await?;

    let changes = changes_to_make(staff, grades, roles, &places);
    if changes.is_empty() {
        return Ok(());
    }
    let is_recorded = read_column::<guild::Entity, bool>(
        db,
        guild::Column::AnalyticsEnabled,
        (guild::Column::Id, data_id),
    )
    .await?;
    let (moves, arrivals): (Vec<&Change>, Vec<&Change>) =
        changes.iter().partition(|change| change.place.is_some());
    let transaction = db.begin().await?;
    let mut written = move_up(&transaction, &moves).await?;
    written.extend(bring_in(&transaction, &arrivals).await?);
    if is_recorded == Some(true) {
        let written: HashSet<(&str, &str)> = written
            .iter()
            .map(|(line, pole_id)| (line.as_str(), pole_id.as_str()))
            .collect();
        let written = |change: &&Change| written.contains(&(change.line, change.pole_id));
        record(&transaction, data_id, changes.iter().filter(written)).await?;
    }
    transaction.commit().await
}

/// The grades the Discord `roles` of the `staff` give them, and that they don't
/// have yet.
fn changes_to_make<'a>(
    staff: &'a [(String, String)],
    grades: &'a [PoleGrade],
    roles: &HashMap<String, HashSet<String>>,
    places: &'a [Place],
) -> Vec<Change<'a>> {
    // The first one of a name is the highest.
    let mut known: HashMap<(&str, &str), (i32, Option<&str>)> = HashMap::new();
    for (pole_id, name, role_id, level) in grades {
        if let Some(pole_id) = pole_id.as_deref() {
            let of_name = known.entry((pole_id, name));
            of_name.or_insert((*level, role_id.as_deref()));
        }
    }
    let mut place_of: HashMap<(&str, &str), (&str, &str)> = HashMap::new();
    for (id, line, pole_id, current) in places {
        place_of.entry((line, pole_id)).or_insert((id, current));
    }

    let mut changes = Vec::new();
    for (line, user_id) in staff {
        let Some(held) = roles.get(user_id) else {
            continue;
        };
        let mut seen = HashSet::new();
        for (pole_id, name, role_id, level) in grades {
            let (Some(pole_id), Some(role_id)) = (pole_id.as_deref(), role_id) else {
                continue;
            };
            if !held.contains(role_id) || !seen.insert(pole_id) {
                continue;
            }
            let place = place_of.get(&(line.as_str(), pole_id)).copied();
            // A higher grade set by hand is kept, unless it stands for a role they lost.
            let is_kept = |current: &str| {
                let (current, role_id) = known.get(&(pole_id, current))?;
                let is_lost = role_id.is_some_and(|role_id| !held.contains(role_id));
                Some(!is_lost && level <= current)
            };
            if place
                .is_some_and(|(_, current)| current == name || is_kept(current).unwrap_or(false))
            {
                continue;
            }
            changes.push(Change {
                line,
                user_id,
                pole_id,
                grade: name,
                place,
            });
        }
    }
    changes
}

/// The Discord roles of `user_ids`, without those Discord doesn't tell of.
/// Asked in whichever way takes the fewest questions: the whole server by the
/// thousand, or each member.
async fn roles_on_discord(guild_id: &str, user_ids: &[&str]) -> HashMap<String, HashSet<String>> {
    let size = match server::server(guild_id).await {
        Ok(server) => (*server).as_ref().and_then(|server| server.member_count),
        Err(error) => {
            tracing::warn!(%error, guild_id, "rôles du staff illisibles");
            return HashMap::new();
        }
    };
    let one_by_one = i64::try_from(user_ids.len()).unwrap_or(i64::MAX);
    if size.is_some_and(|size| size / PER_PAGE + 1 < one_by_one) {
        return match server::ask_members(guild_id).await {
            Ok(members) => {
                let wanted: HashSet<&str> = user_ids.iter().copied().collect();
                members
                    .iter()
                    .filter(|member| wanted.contains(member.id()))
                    .map(|member| (member.id().to_string(), roles_of(member)))
                    .collect()
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, "rôles du staff illisibles");
                HashMap::new()
            }
        };
    }

    let mut to_ask = user_ids.iter();
    let mut answers = JoinSet::new();
    let mut roles = HashMap::new();
    loop {
        while answers.len() < CONCURRENCY
            && let Some(user_id) = to_ask.next()
        {
            let (guild_id, user_id) = (guild_id.to_string(), (*user_id).to_string());
            answers.spawn(async move {
                let member = server::member(&guild_id, &user_id).await;
                (user_id, member)
            });
        }
        let Some(answer) = answers.join_next().await else {
            return roles;
        };
        match answer {
            Ok((user_id, Ok(member))) => {
                if let Some(member) = (*member).as_ref() {
                    roles.insert(user_id, roles_of(member));
                }
            }
            Ok((_, Err(error))) => tracing::warn!(%error, "rôles d'un membre illisibles"),
            Err(_) => {}
        }
    }
}

fn roles_of(member: &Member) -> HashSet<String> {
    member.role_ids().map(str::to_string).collect()
}
