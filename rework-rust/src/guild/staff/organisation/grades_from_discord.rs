//! A role given on Discord puts its holder in the pole it stands for: before
//! the staff is shown, the grades follow the roles of its members. Once a
//! minute at most, together with the bot, which does the same.
use runique::prelude::serde_json::json;
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};
use sea_orm::SqlErr;

use base::{
    cache::shared_with_bot::{keep, kept},
    common::database::{db::read_column, redis_db::shared_redis},
    discord::{
        DiscordError,
        requests::recent::Recent,
        server_content::server::{self, Member},
    },
};
use entities_servers::guild;
use entities_team::{
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role as grade,
};
use entities_wrapped_recaps::staff_grade_change as change;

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

async fn bring_up_to_date(db: &ADb, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    let staff = staff_member::Entity::find()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .filter(staff_member::Column::GuildId.eq(data_id))
        .into_tuple::<(String, String)>()
        .all(db);
    // The highest first: it is the one a member gets in the pole.
    let grades = grade::Entity::find()
        .select_only()
        .columns([
            grade::Column::HierarchyId,
            grade::Column::Name,
            grade::Column::DiscordRoleId,
            grade::Column::Level,
        ])
        .filter(grade::Column::GuildId.eq(data_id))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::HierarchyId.is_not_null())
        .order_by_desc(grade::Column::Level)
        .order_by_asc(grade::Column::SortOrder)
        .order_by_asc(grade::Column::CreatedAt)
        .into_tuple::<PoleGrade>()
        .all(db);
    let (staff, grades) = tokio::try_join!(staff, grades)?;
    let has_role = grades.iter().any(|(_, _, role_id, _)| role_id.is_some());
    if staff.is_empty() || !has_role {
        return Ok(());
    }

    let accounts: Vec<&str> = staff.iter().map(|(_, user_id)| user_id.as_str()).collect();
    let roles = roles_on_discord(guild_id, &accounts).await;
    if roles.is_empty() {
        return Ok(());
    }
    let lines = staff.iter().map(|(line, _)| line.as_str());
    let places: Vec<(String, String, String, String)> = pole_grade::Entity::find()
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

    let level_of = |pole_id: &str, name: &str| {
        grades
            .iter()
            .find(|(of, named, ..)| of.as_deref() == Some(pole_id) && named == name)
            .map_or(0, |(.., level)| *level)
    };
    let mut changes = Vec::new();
    for (line, user_id) in &staff {
        let Some(held) = roles.get(user_id) else {
            continue;
        };
        let mut seen = HashSet::new();
        for (pole_id, name, role_id, level) in &grades {
            let (Some(pole_id), Some(role_id)) = (pole_id.as_deref(), role_id) else {
                continue;
            };
            if !held.contains(role_id) || !seen.insert(pole_id) {
                continue;
            }
            let place = places
                .iter()
                .find(|(_, of, pole, _)| of == line && pole == pole_id);
            // A higher grade set by hand is kept.
            if place.is_some_and(|(.., current)| {
                current == name || *level <= level_of(pole_id, current)
            }) {
                continue;
            }
            changes.push(Change {
                line,
                user_id,
                pole_id,
                grade: name,
                place: place.map(|(id, _, _, current)| (id.as_str(), current.as_str())),
            });
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    let is_recorded = read_column::<guild::Entity, bool>(
        db,
        guild::Column::AnalyticsEnabled,
        (guild::Column::Id, data_id),
    )
    .await?;
    for change in &changes {
        if change.write(db).await? && is_recorded == Some(true) {
            change.record(db, data_id).await;
        }
    }
    Ok(())
}

/// The grade a member takes in a pole.
struct Change<'a> {
    line: &'a str,
    user_id: &'a str,
    pole_id: &'a str,
    grade: &'a str,
    /// Their line in the pole and the grade they had there.
    place: Option<(&'a str, &'a str)>,
}

impl Change<'_> {
    /// `false` when the bot wrote it first.
    async fn write(&self, db: &ADb) -> Result<bool, DbErr> {
        if let Some((id, _)) = self.place {
            let row = pole_grade::ActiveModel {
                id: Set(id.to_string()),
                grade: Set(self.grade.to_string()),
                ..Default::default()
            };
            row.update(db).await?;
            return Ok(true);
        }
        let row = pole_grade::ActiveModel {
            staff_member_id: Set(self.line.to_string()),
            hierarchy_id: Set(self.pole_id.to_string()),
            grade: Set(self.grade.to_string()),
            ..Default::default()
        };
        match row.insert(db).await {
            Ok(_) => Ok(true),
            Err(error) => match error.sql_err() {
                Some(SqlErr::UniqueConstraintViolation(_)) => Ok(false),
                _ => Err(error),
            },
        }
    }

    /// Kept for the yearly review; the grade is written with or without it.
    async fn record(&self, db: &ADb, data_id: &str) {
        let row = change::ActiveModel {
            guild_id: Set(data_id.to_string()),
            user_id: Set(self.user_id.to_string()),
            hierarchy_id: Set(Some(self.pole_id.to_string())),
            from_grade: Set(self.place.map(|(_, grade)| grade.to_string())),
            to_grade: Set(Some(self.grade.to_string())),
            date_key: Set(Utc::now().format("%Y-%m-%d").to_string()),
            ..Default::default()
        };
        if let Err(error) = row.insert(db).await {
            tracing::warn!(%error, "changement de grade non journalisé");
        }
    }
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
