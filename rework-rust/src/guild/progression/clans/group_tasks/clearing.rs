//! `POST /clans/clear` and `/clan clear`: nobody is in a clan any more. The clans stay.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Asker, Followed, MEMBER_PAUSE, said, twin_role};
use crate::{enter, record_change};
use base_database::db::now;
use base_discord::{
    members::roles,
    rights::reach::BotReach,
    server_content::server::{Server, ask_members, read_again},
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_community_life::clan;
use guild_core::{access::Own, language::spoken_on};
use guild_progression::clans::{KnownClan, of_server};

/// Takes the role from each member who has it, when it couldn't be swapped.
async fn take_from_each(guild_id: &str, role_id: &str, reason: &str) {
    let members = match ask_members(guild_id).await {
        Ok(members) => members,
        Err(error) => {
            tracing::warn!(%error, guild_id, role_id, "rôle de clan non retiré");
            return;
        }
    };
    for member in members.iter().filter(|member| member.has_role(role_id)) {
        if let Err(error) = roles::take(guild_id, member.id(), role_id, reason).await {
            let user_id = member.id();
            tracing::warn!(%error, guild_id, user_id, "rôle de clan non retiré");
        }
        tokio::time::sleep(MEMBER_PAUSE).await;
    }
}

async fn follow_twin(db: &ADb, clan_id: &str, twin_id: &str) -> Result<(), DbErr> {
    clan::Entity::update_many()
        .set(clan::ActiveModel {
            role_id: Set(twin_id.to_string()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(clan::Column::Id.eq(clan_id))
        .exec(db)
        .await?;
    Ok(())
}

async fn clear_clans(
    db: &ADb,
    server: &Server,
    clans: &[KnownClan],
    task: &mut Followed,
) -> Result<(), base_discord::DiscordError> {
    let guild_id = server.id();
    let lang = spoken_on(db, guild_id).await;
    let reason = lang.get("bot.x3_clan_clear_reason");
    let reach = BotReach::on(guild_id).await?;
    for (place, clan) in clans.iter().enumerate() {
        let role = server.roles.iter().find(|role| role.id == clan.role_id);
        match role {
            // Neither way would work: Discord would refuse once for each member.
            Some(role) if !reach.may_give(&role.id) => {
                let clan_id = &clan.id;
                tracing::warn!(guild_id, clan_id, "rôle de clan hors de portée du bot");
            }
            Some(role) => match twin_role::swap(server, role, &lang, &reason).await {
                Some(twin_id) => {
                    if let Err(error) = follow_twin(db, &clan.id, &twin_id).await {
                        let clan_id = &clan.id;
                        tracing::error!(%error, clan_id, twin_id, "le clan garde un rôle supprimé");
                    }
                }
                None => take_from_each(guild_id, &role.id, &reason).await,
            },
            // Without its role a clan has no member.
            None => {}
        }
        task.advance(place + 1, clans.len()).await;
    }
    Ok(())
}

/// `POST /clans/clear`.
pub async fn clear(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, |rights| rights.can_configure).await?;
    start(&engine, Asker::from_page(&member, data_id))
        .await
        .map(said)
}

/// Starts emptying the clans, and gives what to say of it.
pub async fn start(engine: &AEngine, asker: Asker) -> Result<String, Failure> {
    let Asker {
        guild_id,
        data_id,
        who,
    } = asker;
    let mut task = Followed::start(engine, &guild_id, "clear").await?;

    let clans = of_server(&engine.db, &data_id).await?;
    if clans.is_empty() {
        let why = t("api.clan_none_on_server");
        return Err(Failure::wrong_saying(&why));
    }
    let server = read_again(&guild_id).await.ok();
    let Some(server) = server.filter(|server| server.is_some()) else {
        let why = t("api.clan_server_not_on_discord");
        return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
    };
    let count = clans.len();
    task.advance(0, count).await;

    let db = engine.db.clone();
    run_in_background("retrait des clans", async move {
        let cleared = match server.as_ref() {
            Some(server) => clear_clans(&db, server, &clans, &mut task).await,
            None => Ok(()),
        };
        task.end().await;
        cleared
    });

    let details = format!("Retrait des clans lancé sur {count} rôle(s), par recréation du rôle.");
    let action = "Lancement retrait de clans";
    record_change(engine, &guild_id, who, action, &details).await;
    Ok(tf("api.clan_clearing_started", &[count]))
}
