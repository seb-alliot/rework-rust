//! The Discord roles that follow the grade of a member of the staff, and those they
//! lose with it.
// Bot: staffManagementService.ts, `syncStaffDiscordRoles` and `stripStaffDiscordRoles`.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Team,
    role_plan::{Grade, Held, Pole, RolePlan, StaffRoles, planned},
};
use base_database::db::read_column;
use base_discord::{
    DiscordError, members::roles as member_roles, rights::permissions::ADMINISTRATOR,
    server_content::server,
};
use entities_protection::auto_mod_config as admin_lock;
use entities_servers::guild;
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
    staff_role as grade,
};

/// The bot gives no reason for these changes.
const NO_REASON: &str = "";

impl StaffRoles {
    /// `None` for a server that isn't in the database.
    pub(crate) async fn of(team: &Team) -> Result<Option<Self>, DbErr> {
        type Own = (Option<String>, Option<String>, Option<String>);

        let db = team.db();
        let data_id = team.data_id.as_str();
        let own = search!(guild::Entity => Id eq team.guild_id.as_str())
            .into_select()
            .select_only()
            .columns([
                guild::Column::BaseStaffRoleId,
                guild::Column::TestStaffRoleId,
                guild::Column::FormerStaffRoleId,
            ])
            .into_tuple::<Own>()
            .one(db);
        let grades = search!(grade::Entity => GuildId eq data_id, Enabled eq true)
            .into_select()
            .into_partial_model::<Grade>()
            .all(db);
        let poles = search!(pole::Entity => GuildId eq data_id)
            .into_select()
            .into_partial_model::<Pole>()
            .all(db);
        let (own, grades, poles) = tokio::try_join!(own, grades, poles)?;
        Ok(own.map(|(base, trial, former)| Self {
            base,
            trial,
            former,
            grades,
            poles,
        }))
    }
}

/// Gives the member the Discord roles of `grade` and takes those of their former
/// ones, without making who asked wait.
pub fn follow_grade_aside(team: &Team, user_id: &str, grade: &str, pole_id: Option<&str>) {
    let team = team.clone();
    let (user_id, grade) = (user_id.to_string(), grade.to_string());
    let pole_id = pole_id.map(str::to_string);
    tokio::spawn(async move {
        follow_grade(&team, &user_id, &grade, pole_id.as_deref()).await;
    });
}

/// Never fails: the grade is already written, and only the log tells what Discord
/// refused.
async fn follow_grade(team: &Team, user_id: &str, grade: &str, pole_id: Option<&str>) {
    let plan = match plan_of(team, user_id, grade, pole_id).await {
        Ok(Some(plan)) => plan,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, user_id, "rôles du staff non calculés");
            return;
        }
    };
    if let Err(error) = apply(team, user_id, plan).await {
        tracing::error!(%error, user_id, "rôles du staff non mis à jour");
    }
}

/// The roles to change; `None` when they stay as they are.
async fn plan_of(
    team: &Team,
    user_id: &str,
    grade: &str,
    pole_id: Option<&str>,
) -> Result<Option<RolePlan>, DbErr> {
    let db = team.db();
    let (roles, line) = tokio::try_join!(
        StaffRoles::of(team),
        search!(staff_member::Entity => GuildId eq team.data_id.as_str(), UserId eq user_id)
            .into_select()
            .select_only()
            .columns([staff_member::Column::Id, staff_member::Column::SuspendedAt])
            .into_tuple::<(String, Option<NaiveDateTime>)>()
            .one(db),
    )?;
    let Some(roles) = roles else {
        return Ok(None);
    };
    // Only the end of the suspension gives the roles back, not a change of grade.
    if matches!(line, Some((_, Some(_)))) {
        tracing::info!(user_id, "rôles du staff inchangés : membre suspendu");
        return Ok(None);
    }
    let held = match line {
        Some((line, _)) => held_in_poles(db, &line).await?,
        None => Vec::new(),
    };
    Ok(Some(planned(&roles, grade, pole_id, &held)))
}

async fn held_in_poles(db: &ADb, line: &str) -> Result<Vec<Held>, DbErr> {
    search!(pole_grade::Entity => StaffMemberId eq line)
        .into_select()
        .into_partial_model::<Held>()
        .all(db)
        .await
}

pub(crate) async fn apply(team: &Team, user_id: &str, plan: RolePlan) -> Result<(), DiscordError> {
    let guild_id = team.guild_id.as_str();
    let mut found = server::server(guild_id).await?;
    let knows_all = (*found).as_ref().is_some_and(|server| {
        let is_known = |id: &String| server.roles.iter().any(|role| role.id == *id);
        plan.given.iter().all(is_known)
    });
    // A role just created isn't in the kept answer yet.
    if !knows_all {
        found = Arc::new(server::ask_server(guild_id).await?);
    }
    let Some(server) = (*found).as_ref() else {
        tracing::warn!(guild_id, "rôles du staff inchangés : serveur introuvable");
        return Ok(());
    };
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        tracing::warn!(
            user_id,
            "rôles du staff inchangés : membre absent du serveur"
        );
        return Ok(());
    };

    // An administrator role is only given when the owner allowed it.
    let gives_admin = read_column::<admin_lock::Entity, bool>(
        team.db(),
        admin_lock::Column::AdminLockStaffGrantAdmin,
        (admin_lock::Column::GuildId, guild_id),
    )
    .await
    .unwrap_or_else(|error| {
        tracing::warn!(%error, "réglage Admin Lock illisible");
        None
    })
    .unwrap_or(false);
    let is_givable = |id: &&str| {
        server.roles.iter().any(|role| {
            role.id == **id
                && !server.is_everyone(role)
                && (gives_admin || !role.grants(ADMINISTRATOR))
        })
    };
    let given: Vec<&str> = plan
        .given
        .iter()
        .map(String::as_str)
        .filter(|id| !member.has_role(id))
        .filter(is_givable)
        .collect();
    let taken: Vec<&str> = plan
        .taken
        .iter()
        .map(String::as_str)
        .filter(|id| member.has_role(id))
        .collect();
    if given.is_empty() && taken.is_empty() {
        return Ok(());
    }
    member_roles::give_and_take(guild_id, user_id, &given, &taken, NO_REASON).await
}

/// Takes from each of `user_ids` everything the staff gave them. Whoever
/// `becomes_former` gets the role of those who left, unless they were only in poles
/// outside the staff.
pub(crate) async fn take_back(team: &Team, user_ids: &[&str], becomes_former: bool) {
    let roles = match StaffRoles::of(team).await {
        Ok(Some(roles)) => roles,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, "rôles du staff non retirés");
            return;
        }
    };
    for user_id in user_ids {
        if let Err(error) = take_back_from(team, user_id, &roles, becomes_former).await {
            tracing::error!(%error, user_id, "rôles du staff non retirés");
        }
    }
}

async fn take_back_from(
    team: &Team,
    user_id: &str,
    roles: &StaffRoles,
    becomes_former: bool,
) -> Result<(), DiscordError> {
    let guild_id = team.guild_id.as_str();
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        return Ok(());
    };
    let all = roles.all_given();
    let taken: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|id| member.has_role(id))
        .collect();
    let taking = if taken.is_empty() {
        Ok(())
    } else {
        member_roles::give_and_take(guild_id, user_id, &[], &taken, NO_REASON).await
    };
    let former = roles.former.as_deref().filter(|id| !id.is_empty());
    if becomes_former
        && !roles.are_all_outside(&taken)
        && let Some(former) = former
        && !member.has_role(former)
    {
        member_roles::give(guild_id, user_id, former, NO_REASON).await?;
    }
    taking
}
