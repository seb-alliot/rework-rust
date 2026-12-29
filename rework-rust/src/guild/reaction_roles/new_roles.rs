//! The roles a preset proposes, made when its menu is published: a preset tried and
//! left makes none.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::sent_menu::SentButton;
use base_discord::{
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Role},
    },
};
use base_web::response::Failure;
use guild_core::{access::InGuild, journal, provisioning::UnderWay};

const REASON: &str = "Rôles à boutons : menu tout prêt";

/// Gives a role to each button that proposes one. A role of that name which opens no
/// right is taken; the others are made, without any permission.
pub(super) async fn make(
    engine: &AEngine,
    member: &InGuild,
    buttons: &mut [SentButton],
) -> Result<(), Failure> {
    if buttons.iter().all(|button| button.new_role.is_none()) {
        return Ok(());
    }
    let guild_id = member.guild_id.as_str();
    // Two requests in a row would each make the same roles.
    let Some(_under_way) = UnderWay::start(&format!("reaction-role-new-roles:{guild_id}")) else {
        let why = t("api.role_menu_roles_under_way");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let server = server::read_again(guild_id).await?;
    let Some(server) = &*server else {
        let why = t("api.discord_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if !BotReach::on(guild_id).await?.has(MANAGE_ROLES) {
        let missing = t("bot.y1_audit_perm_manage_roles");
        let why = tf("api.role_menu_no_permission", &[&missing]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let mut made = HashMap::new();
    let written = fill(guild_id, &server.roles, buttons, &mut made).await;
    if !made.is_empty() {
        let details = format!("{} rôle(s) créé(s) à la publication du menu", made.len());
        let action = "Création de rôles (menu de rôles)";
        journal::note_by_hand(&engine.db, member, "ReactionRoles", action, &details).await;
        // The roles just made are looked for as soon as the page opens again.
        if let Err(error) = server::read_again(guild_id).await {
            tracing::warn!(%error, guild_id, "serveur non relu après la création de rôles");
        }
    }
    written
}

/// `made`: the roles made, by their name; two buttons may propose the same one.
async fn fill(
    guild_id: &str,
    roles: &[Role],
    buttons: &mut [SentButton],
    made: &mut HashMap<String, String>,
) -> Result<(), Failure> {
    // One after the other: Discord limits how fast roles are made.
    for button in buttons {
        let Some(wanted) = button.new_role.take() else {
            continue;
        };
        let existing = roles
            .iter()
            .find(|role| role.name == wanted.name && !role.managed && role.is_harmless())
            .map(|role| &role.id)
            .or_else(|| made.get(&wanted.name));
        button.role_id = match existing {
            Some(id) => id.clone(),
            None => {
                let settings = RoleSettings {
                    name: Some(wanted.name.clone()),
                    color: wanted.color,
                    permissions: Some(0),
                    ..Default::default()
                };
                let id = role_changes::create(guild_id, &settings, REASON).await?;
                made.insert(wanted.name, id.clone());
                id
            }
        };
    }
    Ok(())
}
