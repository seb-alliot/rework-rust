//! The entries of a journal, from the latest to the oldest.
use runique::{prelude::*, utils::aliases::ADb};

use super::{DISCORD_EVENT, Reading, sensitive_actions::is_sensitive};
use base_web::page_cursor;
use base_writing::format::iso_date;
use entities_servers::member_profile;
use entities_settings::dashboard_audit_log::{Column, Entity, Model};
use entities_team::staff_role;

const GRADE_CHANGED: &str = "Grade changé pour ";
const STAFF_ADDED: &str = "Nouveau membre staff: ";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub user: String,
    pub action: String,
    pub context: String,
    pub module: String,
    pub event_type: String,
    pub source: &'static str,
    pub details: String,
    pub date_iso: String,
    pub channel_id: Option<String>,
    pub sensitive: bool,
    /// The Discord roles of the grade it names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub role_ids: Vec<String>,
    #[serde(skip)]
    pub at: DateTime<Utc>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntriesPage {
    pub entries: Vec<Entry>,
    /// Where the next page starts; `None` after the last one.
    pub next_cursor: Option<String>,
}

impl From<Model> for Entry {
    fn from(row: Model) -> Self {
        Self {
            sensitive: is_sensitive(&row.action, &row.module),
            source: if row.event_type == DISCORD_EVENT {
                "discord"
            } else {
                "dashboard"
            },
            date_iso: iso_date(&row.date_iso),
            at: row.date_iso.and_utc(),
            id: row.id,
            user: row.user,
            action: row.action,
            context: row.context,
            module: row.module,
            event_type: row.event_type,
            details: row.details,
            channel_id: row.channel_id,
            role_ids: Vec::new(),
        }
    }
}

/// `cursor`: where the page before stopped. One that can't be read has nothing
/// after it.
pub async fn page(
    db: &ADb,
    reading: &Reading<'_>,
    cursor: Option<&str>,
    limit: u64,
) -> Result<EntriesPage, DbErr> {
    let span = (reading.span.from, reading.span.to);
    let wanted = reading
        .filters
        .condition(reading.guild_id, reading.source, span);
    let mut rows = Entity::find()
        .filter(wanted)
        .order_by_desc(Column::DateIso)
        .order_by_desc(Column::Id)
        .limit(limit + 1);
    if let Some(cursor) = cursor {
        let Some(after) = page_cursor::after_date(cursor) else {
            return Ok(EntriesPage {
                entries: Vec::new(),
                next_cursor: None,
            });
        };
        rows = rows.filter(after.under(Column::DateIso, Column::Id));
    }
    let mut rows = rows.all(db).await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
    let last = rows.last().filter(|_| has_more);
    let next_cursor = last.map(|last| page_cursor::of_date(&last.date_iso, &last.id));
    let mut entries: Vec<Entry> = rows.into_iter().map(Entry::from).collect();
    complete(db, reading.guild_id, &mut entries).await?;
    Ok(EntriesPage {
        entries,
        next_cursor,
    })
}

/// The entry `id` of the server, of either journal.
pub async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Entry>, DbErr> {
    let row = search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?;
    let mut entries: Vec<Entry> = row.into_iter().map(Entry::from).collect();
    complete(db, guild_id, &mut entries).await?;
    Ok(entries.pop())
}

/// How many entries came after `since`, those of that very instant left out.
pub async fn count_since(
    db: &ADb,
    reading: &Reading<'_>,
    since: DateTime<Utc>,
) -> Result<u64, DbErr> {
    let span = (reading.span.from, reading.span.to);
    Entity::find()
        .filter(
            reading
                .filters
                .condition(reading.guild_id, reading.source, span),
        )
        .filter(Column::DateIso.gt(since.naive_utc()))
        .count(db)
        .await
}

/// Adds what the journal doesn't write: the role of a grade, and who a name is.
async fn complete(db: &ADb, guild_id: &str, entries: &mut [Entry]) -> Result<(), DbErr> {
    let grades: Vec<String> = entries
        .iter()
        .filter_map(grade_in)
        .map(str::to_string)
        .collect();
    let names: Vec<String> = entries
        .iter()
        .filter(|entry| !names_someone(&entry.user))
        .map(|entry| entry.user.clone())
        .collect();
    let roles = async {
        if grades.is_empty() {
            return Ok(Vec::new());
        }
        staff_role::Entity::find()
            .select_only()
            .columns([staff_role::Column::Name, staff_role::Column::DiscordRoleId])
            .filter(staff_role::Column::GuildId.eq(guild_id))
            .filter(staff_role::Column::Name.is_in(grades))
            .filter(staff_role::Column::DiscordRoleId.is_not_null())
            .into_tuple::<(String, String)>()
            .all(db)
            .await
    };
    let members = async {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        member_profile::Entity::find()
            .select_only()
            .columns([
                member_profile::Column::Username,
                member_profile::Column::UserId,
            ])
            .filter(member_profile::Column::GuildId.eq(guild_id))
            .filter(member_profile::Column::Username.is_in(names))
            .into_tuple::<(String, String)>()
            .all(db)
            .await
    };
    let (roles, members) = tokio::try_join!(roles, members)?;
    let roles: HashMap<_, _> = roles.into_iter().collect();
    let members: HashMap<_, _> = members.into_iter().collect();
    for entry in entries {
        if let Some(role) = grade_in(entry).and_then(|grade| roles.get(grade)) {
            entry.role_ids = vec![role.clone()];
        }
        if let Some(id) = members.get(&entry.user) {
            entry.user = format!("{} ({id})", entry.user);
        }
    }
    Ok(())
}

/// The grade the staff gave: the journal only writes its name.
fn grade_in(entry: &Entry) -> Option<&str> {
    let details = entry.details.as_str();
    let grade = if let Some(change) = details.strip_prefix(GRADE_CHANGED) {
        change.split_once(": ")?.1
    } else {
        let (before, _) = details
            .strip_prefix(STAFF_ADDED)?
            .rsplit_once(") (Tutorat: ")?;
        before.rsplit_once('(')?.1
    };
    Some(grade.trim()).filter(|grade| !grade.is_empty())
}

/// Whether an identifier of Discord is written in `user`.
fn names_someone(user: &str) -> bool {
    user.split(|letter: char| !letter.is_ascii_digit())
        .any(|digits| digits.len() >= 15)
}
