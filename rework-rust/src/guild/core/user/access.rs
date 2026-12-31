//! Who may open a server's dashboard, as the bot decides it.
use runique::{
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
    tokio::task::JoinSet,
};

use crate::network::{data_server_of, data_servers_of};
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
    let admin: Option<String> = global_admin::Entity::find_by_id(user_id)
        .select_only()
        .column(global_admin::Column::UserId)
        .into_tuple()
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
    /// When the setup of the server ended.
    pub set_up_at: Option<NaiveDateTime>,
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

/// The id of a server, then its `Rules`.
type RulesRow = (
    String,
    Option<String>,
    Option<String>,
    bool,
    Option<NaiveDateTime>,
);

/// The settings of the servers `ids`, without those not recorded yet.
pub async fn rules(db: &ADb, ids: &[&str]) -> Result<HashMap<String, Rules>, DbErr> {
    let rows: Vec<RulesRow> = search!(guild::Entity =>
        Id in (ids))
    .into_select()
    .select_only()
    .columns([
        guild::Column::Id,
        guild::Column::ModeratorRoleId,
        guild::Column::BillingOwnerId,
        guild::Column::BillingStaffAccess,
        guild::Column::OnboardingCompletedAt,
    ])
    .into_tuple()
    .all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, moderator_role_id, billing_owner_id, billing_staff_access, set_up_at)| {
                let rules = Rules {
                    moderator_role_id,
                    billing_owner_id,
                    billing_staff_access,
                    set_up_at,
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
    let data_ids = data_servers_of(db, ids, staff_member::Entity).await;
    let shared: Vec<&str> = data_ids.values().map(String::as_str).collect();
    let staffed: HashSet<String> = staff_places(db, user_id, &shared)
        .await?
        .into_iter()
        .map(|place| place.guild_id)
        .collect();
    Ok(data_ids
        .into_iter()
        .filter(|(_, data_id)| staffed.contains(data_id))
        .map(|(id, _)| id)
        .collect())
}

/// Whether the member is a tutor in the staff of the server `guild_id`; `None` when
/// they aren't in it (see [`staffed`]).
pub async fn tutors_in_staff(
    db: &ADb,
    user_id: &str,
    guild_id: &str,
) -> Result<Option<bool>, DbErr> {
    let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let places = staff_places(db, user_id, &[&data_id]).await?;
    Ok(places.first().map(|place| place.is_tutor))
}

/// A member's place in the staff of a server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member::Entity")]
struct StaffPlace {
    id: String,
    guild_id: String,
    grade: String,
    is_tutor: bool,
}

/// The member's places in the staffs of the servers `data_ids`, without those that
/// aren't staff.
async fn staff_places(
    db: &ADb,
    user_id: &str,
    data_ids: &[&str],
) -> Result<Vec<StaffPlace>, DbErr> {
    let mut places: Vec<StaffPlace> = search!(staff_member::Entity =>
        UserId eq user_id, GuildId in (data_ids))
    .into_select()
    .into_partial_model()
    .all(db)
    .await?;
    if places.is_empty() {
        return Ok(places);
    }

    let hierarchies = |is_staff: bool| {
        let guild_ids = places.iter().map(|place| place.guild_id.as_str());
        Condition::all()
            .add(staff_hierarchy::Column::GuildId.is_in(guild_ids))
            .add(staff_hierarchy::Column::IsStaff.eq(is_staff))
    };
    let (outside_grades, with_staff_grade) = tokio::try_join!(
        staff_role::Entity::find()
            .select_only()
            .columns([staff_role::Column::GuildId, staff_role::Column::Name])
            .inner_join(staff_hierarchy::Entity)
            .filter(hierarchies(false))
            .into_tuple::<(String, String)>()
            .all(db),
        staff_member_hierarchy_grade::Entity::find()
            .select_only()
            .column(staff_member_hierarchy_grade::Column::StaffMemberId)
            .inner_join(staff_hierarchy::Entity)
            .filter(
                staff_member_hierarchy_grade::Column::StaffMemberId
                    .is_in(places.iter().map(|place| place.id.as_str())),
            )
            .filter(hierarchies(true))
            .into_tuple::<String>()
            .all(db),
    )?;
    let outside_grades: HashSet<(&str, &str)> = outside_grades
        .iter()
        .map(|(guild_id, grade)| (guild_id.as_str(), grade.as_str()))
        .collect();
    let with_staff_grade: HashSet<String> = with_staff_grade.into_iter().collect();
    places.retain(|place| {
        !outside_grades.contains(&(place.guild_id.as_str(), place.grade.as_str()))
            || with_staff_grade.contains(&place.id)
    });
    Ok(places)
}
