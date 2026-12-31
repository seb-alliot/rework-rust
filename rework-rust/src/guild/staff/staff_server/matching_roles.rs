//! Each grade of the community's server finds its role on the staff's: the one of the same
//! name, else one made alike.
// Bot: staffServerService.ts, `autoSetupRoleMappings`.
use runique::prelude::*;

use base_database::db::now;
use base_discord::server_content::{
    role_changes::{RoleSettings, create},
    server::{Role, read_again},
};
use base_web::response::Failure;
use entities_team::{
    staff_role as grade, staff_server_link as link, staff_server_role_mapping as mapping,
};
use guild_core::{language, network::data_server_of};

/// How many roles were made, found, and couldn't be made.
#[derive(Default, Serialize)]
pub struct Paired {
    pub created: usize,
    pub matched: usize,
    pub failed: usize,
}

/// Pairs the roles of a link just made, which has no pair yet.
pub async fn pair(db: &ADb, link: &link::Model) -> Result<Paired, Failure> {
    let mut paired = Paired::default();
    let (main, staff) = tokio::try_join!(
        read_again(&link.main_guild_id),
        read_again(&link.staff_guild_id)
    )?;
    let (Some(main), Some(staff)) = ((*main).as_ref(), (*staff).as_ref()) else {
        return Ok(paired);
    };

    let data_id = data_server_of(db, &link.main_guild_id, grade::Entity).await;
    let mut grades = search!(grade::Entity =>
        GuildId eq data_id, Enabled eq true, DiscordRoleId not_null, asc SortOrder);
    if let Some(hierarchy_id) = &link.hierarchy_id {
        grades = grades.filter(grade::Column::HierarchyId.eq(hierarchy_id));
    }
    let grades = grades
        .into_select()
        .select_only()
        .columns([grade::Column::Id, grade::Column::DiscordRoleId])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;

    let reason = language::spoken_on(db, &link.staff_guild_id)
        .await
        .get("bot.x9_ss_reason_autocreate")
        .into_owned();
    // By name: a role just made serves the next grade of the same name too.
    let mut known: HashMap<String, String> = HashMap::new();
    for role in staff.roles.iter().filter(|role| !role.managed) {
        known
            .entry(role.name.to_lowercase())
            .or_insert_with(|| role.id.clone());
    }
    let mut pairs = Vec::new();
    for (grade_id, role_id) in grades {
        let Some(role) = main.roles.iter().find(|role| role.id == role_id) else {
            continue;
        };
        let name = role.name.to_lowercase();
        let on_staff_server = match known.get(&name) {
            Some(id) => {
                paired.matched += 1;
                id.clone()
            }
            None => match create(&link.staff_guild_id, &alike(role), &reason).await {
                Ok(id) => {
                    paired.created += 1;
                    known.insert(name, id.clone());
                    id
                }
                Err(error) => {
                    tracing::warn!(%error, role = role.name, link = link.id, "rôle non créé sur le serveur staff");
                    paired.failed += 1;
                    continue;
                }
            },
        };
        pairs.push(mapping::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            link_id: Set(link.id.clone()),
            staff_role_id: Set(Some(grade_id)),
            main_discord_role_id: Set(Some(role_id)),
            staff_discord_role_id: Set(Some(on_staff_server)),
            created_at: Set(now()),
            updated_at: Set(now()),
        });
    }
    if !pairs.is_empty() {
        mapping::Entity::insert_many(pairs)
            .exec_without_returning(db)
            .await?;
    }
    Ok(paired)
}

/// Its look only: a role made here opens nothing more than what everybody has.
fn alike(role: &Role) -> RoleSettings {
    RoleSettings {
        name: Some(role.name.clone()),
        color: Some(role.color),
        hoist: Some(role.hoist),
        mentionable: Some(role.mentionable),
        ..Default::default()
    }
}
