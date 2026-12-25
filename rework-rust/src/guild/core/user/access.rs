//! Who may open a server's dashboard, as the bot decides it.
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};

use crate::network::data_servers;
use base_database::db::now;
use base_discord::server_content::server;
use base_settings::SETTINGS;
use entities_kotbo_admin::global_admin;
use entities_servers::guild;
use entities_team::{staff_hierarchy, staff_member, staff_member_hierarchy_grade, staff_role};

/// Members asked to Discord at the same time: one answered, the next is asked.
const CONCURRENCY: usize = 8;

/// Whether the member administers the bot itself, hence every server.
pub async fn is_bot_admin(db: &ADb, user_id: &str) -> Result<bool, DbErr> {
    if SETTINGS.discord_owner_id.as_deref() == Some(user_id) {
        return Ok(true);
    }
    let admin = global_admin::Entity::find_by_id(user_id.to_string())
        .one(db)
        .await?;
    Ok(admin.is_some())
}

/// What a server's own settings say about its dashboard. The default is what a
/// server starts with.
#[derive(Default)]
pub struct Rules {
    pub moderator_role_id: Option<String>,
    billing_owner_id: Option<String>,
    billing_staff_access: bool,
}

impl Rules {
    /// Whoever pays is the only one to see the billing, unless the server
    /// opened it to its staff. Nobody pays: the administrators see it.
    pub fn opens_billing(&self, user_id: &str, is_admin: bool) -> bool {
        self.billing_staff_access
            || match &self.billing_owner_id {
                Some(owner) => owner == user_id,
                None => is_admin,
            }
    }
}

/// The settings of the servers `ids`, without those not recorded yet.
pub async fn rules(db: &ADb, ids: &[&str]) -> Result<HashMap<String, Rules>, DbErr> {
    let rows: Vec<(String, Option<String>, Option<String>, bool)> = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::ModeratorRoleId,
            guild::Column::BillingOwnerId,
            guild::Column::BillingStaffAccess,
        ])
        .filter(guild::Column::Id.is_in(ids.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, moderator_role_id, billing_owner_id, billing_staff_access)| {
                let rules = Rules {
                    moderator_role_id,
                    billing_owner_id,
                    billing_staff_access,
                };
                (id, rules)
            },
        )
        .collect())
}

/// Records the servers `ids` the database doesn't know yet, as the bot does when
/// it joins one: most tables refer to them.
pub async fn record(db: &ADb, ids: &[&str]) -> Result<(), DbErr> {
    let now = now();
    guild::Entity::insert_many(ids.iter().map(|id| guild::ActiveModel {
        id: Set((*id).to_string()),
        activated_at: Set(Some(now)),
        updated_at: Set(now),
        ..Default::default()
    }))
    // Two requests may record the same server.
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    Ok(())
}

/// Among the servers `ids`, those the member may open without administering
/// them: as staff, or with the moderator role.
pub async fn opened_to(
    db: &ADb,
    user_id: &str,
    ids: &[&str],
    rules: &HashMap<String, Rules>,
) -> Result<HashSet<String>, DbErr> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let mut opened = staffed(db, user_id, ids).await?;

    // Discord is only asked about the servers the database doesn't settle.
    let to_ask: Vec<(String, String)> = ids
        .iter()
        .copied()
        .filter(|id| !opened.contains(*id))
        .filter_map(|id| {
            let role = rules.get(id)?.moderator_role_id.clone()?;
            Some((id.to_string(), role))
        })
        .collect();
    let user_id: Arc<str> = Arc::from(user_id);
    let mut to_ask = to_ask.into_iter();
    let mut answers = JoinSet::new();
    loop {
        while answers.len() < CONCURRENCY
            && let Some((guild_id, role_id)) = to_ask.next()
        {
            let user_id = Arc::clone(&user_id);
            answers.spawn(async move {
                match server::member(&guild_id, &user_id).await {
                    Ok(member) => (*member)
                        .as_ref()
                        .is_some_and(|member| member.has_role(&role_id))
                        .then_some(guild_id),
                    Err(error) => {
                        tracing::warn!(%error, %guild_id, "rôles du membre illisibles");
                        None
                    }
                }
            });
        }
        let Some(answer) = answers.join_next().await else {
            return Ok(opened);
        };
        opened.extend(answer.ok().flatten());
    }
}

/// Among the servers `ids`, those whose staff the member is in. The directory
/// also holds members of hierarchies that aren't staff: they get no access,
/// unless they have a grade in a staff one too.
pub async fn staffed(db: &ADb, user_id: &str, ids: &[&str]) -> Result<HashSet<String>, DbErr> {
    // A network's servers share the staff of the main one.
    let data_ids = data_servers(db, ids).await;
    let profiles: Vec<(String, String, String)> = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::GuildId,
            staff_member::Column::Grade,
        ])
        .filter(staff_member::Column::UserId.eq(user_id))
        .filter(staff_member::Column::GuildId.is_in(data_ids.values().map(String::as_str)))
        .into_tuple()
        .all(db)
        .await?;
    if profiles.is_empty() {
        return Ok(HashSet::new());
    }

    let guild_ids = profiles.iter().map(|(_, guild_id, _)| guild_id.as_str());
    let hierarchies: Vec<(String, bool)> = staff_hierarchy::Entity::find()
        .select_only()
        .columns([
            staff_hierarchy::Column::Id,
            staff_hierarchy::Column::IsStaff,
        ])
        .filter(staff_hierarchy::Column::GuildId.is_in(guild_ids))
        .into_tuple()
        .all(db)
        .await?;
    let (staff, others): (Vec<_>, Vec<_>) =
        hierarchies.into_iter().partition(|(_, is_staff)| *is_staff);

    let outside_grades: HashSet<(String, String)> = staff_role::Entity::find()
        .select_only()
        .columns([staff_role::Column::GuildId, staff_role::Column::Name])
        .filter(staff_role::Column::HierarchyId.is_in(others.into_iter().map(|(id, _)| id)))
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let with_staff_grade: HashSet<String> = staff_member_hierarchy_grade::Entity::find()
        .select_only()
        .column(staff_member_hierarchy_grade::Column::StaffMemberId)
        .filter(
            staff_member_hierarchy_grade::Column::StaffMemberId
                .is_in(profiles.iter().map(|(id, _, _)| id.as_str())),
        )
        .filter(
            staff_member_hierarchy_grade::Column::HierarchyId
                .is_in(staff.into_iter().map(|(id, _)| id)),
        )
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();

    let staffed: HashSet<String> = profiles
        .into_iter()
        .filter_map(|(id, guild_id, grade)| {
            let place = (guild_id, grade);
            (!outside_grades.contains(&place) || with_staff_grade.contains(&id)).then_some(place.0)
        })
        .collect();
    Ok(data_ids
        .into_iter()
        .filter(|(_, data_id)| staffed.contains(data_id))
        .map(|(id, _)| id)
        .collect())
}
