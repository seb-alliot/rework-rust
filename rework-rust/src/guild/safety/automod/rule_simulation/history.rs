//! What a rule is played on: the messages the server kept, without those of the members
//! and the channels the filters let through.
// Bot: ruleSimulationService.ts, `loadMessages`, `loadExemptions`; channelExemption.ts;
// staffScope.ts.
use std::time::{Duration, Instant};

use runique::{
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
};

use crate::filters;
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Server},
};
use base_redis::member_directory;
use base_web::response::Failure;
use entities_measures::message_log::{Column, Entity};
use entities_team::{staff_hierarchy, staff_member, staff_member_hierarchy_grade, staff_role};
use guild_core::network::data_server_of;

const MOST_MESSAGES: usize = 100_000;
const AT_ONCE: usize = 5_000;
/// Somebody waits before the page.
const LONGEST_READING: Duration = Duration::from_secs(10);

/// A message of the past.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Kept {
    id: String,
    message_id: String,
    channel_id: String,
    channel_name: String,
    author_id: String,
    author_name: String,
    author_avatar: Option<String>,
    content: String,
    mentioned_user_ids: Option<Vec<String>>,
    created_at: NaiveDateTime,
    deleted_at: Option<NaiveDateTime>,
}

pub struct Past {
    pub message_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub author_id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub content: String,
    pub mention_count: usize,
    pub created_at: NaiveDateTime,
    pub is_deleted: bool,
}

/// The messages of the server, from the oldest.
pub struct History {
    pub messages: Vec<Past>,
    /// Whether older ones were left out.
    pub is_cut: bool,
}

impl History {
    /// Those sent `since`, read from the newest: what is cut is the oldest, not the days
    /// just lived.
    pub async fn read(db: &ADb, guild_id: &str, since: NaiveDateTime) -> Result<Self, DbErr> {
        let started_at = Instant::now();
        let mut messages: Vec<Past> = Vec::new();
        let mut last: Option<(NaiveDateTime, String)> = None;
        let is_cut = loop {
            let most = AT_ONCE.min(MOST_MESSAGES - messages.len());
            let mut asked = Entity::find()
                .filter(Column::GuildId.eq(guild_id))
                .filter(Column::IsBot.eq(false))
                .filter(Column::CreatedAt.gte(since));
            if let Some((sent_at, id)) = last {
                let at_once = Condition::all()
                    .add(Column::CreatedAt.eq(sent_at))
                    .add(Column::Id.lt(id));
                asked = asked.filter(
                    Condition::any()
                        .add(Column::CreatedAt.lt(sent_at))
                        .add(at_once),
                );
            }
            let kept: Vec<Kept> = asked
                .order_by_desc(Column::CreatedAt)
                .order_by_desc(Column::Id)
                .limit(most as u64)
                .into_partial_model()
                .all(db)
                .await?;
            let is_over = kept.len() < most;
            last = kept.last().map(|kept| (kept.created_at, kept.id.clone()));
            messages.extend(kept.into_iter().map(Past::from));
            if is_over {
                break false;
            }
            if messages.len() >= MOST_MESSAGES || started_at.elapsed() > LONGEST_READING {
                break true;
            }
        };
        messages.reverse();
        Ok(Self { messages, is_cut })
    }

    /// Leaves out what the filters let through today: the past doesn't say which roles an
    /// author had. Gives how many went.
    pub async fn exempt(&mut self, engine: &AEngine, guild_id: &str) -> Result<usize, Failure> {
        let filters = filters::of_server(&engine.db, guild_id).await?;
        let server = server::server(guild_id).await?;
        let Some(server) = (*server).as_ref() else {
            return Ok(0);
        };
        let channels = filters.bypass_channels.unwrap_or_default();
        let mut is_channel_free: HashMap<&str, bool> = HashMap::new();
        for message in &self.messages {
            let id = message.channel_id.as_str();
            is_channel_free
                .entry(id)
                .or_insert_with(|| is_covered(server, id, &channels));
        }
        let authors: HashSet<&str> = self
            .messages
            .iter()
            .map(|message| message.author_id.as_str())
            .collect();
        let free_authors = free_among(
            engine,
            server,
            &authors,
            &filters.bypass_roles.unwrap_or_default(),
        )
        .await?;

        let is_kept: Vec<bool> = self
            .messages
            .iter()
            .map(|message| {
                !is_channel_free[message.channel_id.as_str()]
                    && !free_authors.contains(&message.author_id)
            })
            .collect();
        let before = self.messages.len();
        let mut is_kept = is_kept.into_iter();
        self.messages.retain(|_| is_kept.next().unwrap_or(true));
        Ok(before - self.messages.len())
    }
}

impl From<Kept> for Past {
    fn from(kept: Kept) -> Self {
        Self {
            message_id: kept.message_id,
            channel_id: kept.channel_id,
            channel_name: kept.channel_name,
            author_id: kept.author_id,
            author_name: kept.author_name,
            author_avatar: kept.author_avatar,
            content: kept.content,
            mention_count: kept.mentioned_user_ids.map_or(0, |ids| ids.len()),
            created_at: kept.created_at,
            is_deleted: kept.deleted_at.is_some(),
        }
    }
}

/// Whether the channel, the one it is under or their category is among `free`.
pub fn is_covered(server: &Server, channel_id: &str, free: &[String]) -> bool {
    let is_free = |id: &str| free.iter().any(|known| known == id);
    let parent_of = |id: &str| server.channel(id).and_then(|channel| channel.parent_id());
    let parent = parent_of(channel_id);
    let above = parent.and_then(parent_of);
    is_free(channel_id) || parent.is_some_and(is_free) || above.is_some_and(is_free)
}

/// Those of `authors` who administer the server or have a role the filters let through.
async fn free_among(
    engine: &AEngine,
    server: &Server,
    authors: &HashSet<&str>,
    free_roles: &[String],
) -> Result<HashSet<String>, Failure> {
    let of_admins = server
        .roles
        .iter()
        .filter(|role| role.grants(ADMINISTRATOR));
    let free: HashSet<&str> = of_admins
        .map(|role| role.id.as_str())
        .chain(free_roles.iter().map(String::as_str))
        .collect();

    let asked: Vec<&str> = authors.iter().copied().collect();
    let known = member_directory::members(engine, server.id(), &asked).await;
    let mut found: HashSet<String> = if known.is_empty() && !asked.is_empty() {
        // Without what the bot keeps of them, Discord says who has what.
        let members = server::all_members(server.id()).await?;
        let written = members
            .iter()
            .filter(|member| authors.contains(member.id()));
        written
            .filter(|member| has_one(member.role_ids(), &free))
            .map(|member| member.id().to_string())
            .collect()
    } else {
        let there = known.into_iter().filter(|(_, member)| member.on_server);
        there
            .filter(|(_, member)| has_one(member.roles.iter().map(String::as_str), &free))
            .map(|(id, _)| id)
            .collect()
    };
    if authors.contains(server.owner_id()) {
        found.insert(server.owner_id().to_string());
    }
    Ok(found)
}

fn has_one<'r>(mut roles: impl Iterator<Item = &'r str>, wanted: &HashSet<&str>) -> bool {
    roles.any(|id| wanted.contains(id))
}

/// The members of the staff: a pole outside of it, volunteers for one, gives none of its
/// rights.
pub async fn staff_of(db: &ADb, guild_id: &str) -> Result<HashSet<String>, DbErr> {
    let data_id = data_server_of(db, guild_id, staff_hierarchy::Entity).await;
    let hierarchies = |is_staff: bool| {
        Condition::all()
            .add(staff_hierarchy::Column::GuildId.eq(data_id.as_str()))
            .add(staff_hierarchy::Column::IsStaff.eq(is_staff))
    };
    let (outside_grades, with_staff_grade) = tokio::try_join!(
        staff_role::Entity::find()
            .select_only()
            .column(staff_role::Column::Name)
            .inner_join(staff_hierarchy::Entity)
            .filter(hierarchies(false))
            .into_tuple::<String>()
            .all(db),
        staff_member_hierarchy_grade::Entity::find()
            .select_only()
            .column(staff_member_hierarchy_grade::Column::StaffMemberId)
            .inner_join(staff_hierarchy::Entity)
            .filter(hierarchies(true))
            .into_tuple::<String>()
            .all(db),
    )?;
    let members: Vec<(String, String, String)> =
        search!(staff_member::Entity => GuildId eq data_id.as_str())
            .into_select()
            .select_only()
            .columns([
                staff_member::Column::Id,
                staff_member::Column::UserId,
                staff_member::Column::Grade,
            ])
            .into_tuple()
            .all(db)
            .await?;
    let staff = members
        .into_iter()
        .filter(|(id, _, grade)| !outside_grades.contains(grade) || with_staff_grade.contains(id));
    Ok(staff.map(|(_, user_id, _)| user_id).collect())
}
