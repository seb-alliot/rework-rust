//! What a member gets back once they proved who they are.
use runique::{prelude::*, translation::Lang};

use super::AppealRules;
use base_database::{data_server::data_server_of, db::read_column};
use base_discord::{
    members::{
        roles,
        sanctions::{time_out, unban},
    },
    rights::permissions::ADMINISTRATOR,
    server_content::server,
};
use base_web::response::Failure;
use entities_protection::security_verification::Model;
use entities_sanctions::{
    ban_appeal,
    sanction::{Column, Entity, SanctionStatus, SanctionType},
};
use guild_moderation::{
    ban_appeals::{
        decisions::way_back,
        member_messages::{About, Sender},
    },
    bot_texts::{filled, said},
};

const USUAL_MESSAGE: &str = "Félicitations ! Ton identité a été vérifiée avec succès. Tu peux \
                             rejoindre le serveur à nouveau en utilisant ce lien : {invite}";

/// Lifts the ban an accepted appeal was about, and writes the way back to the member.
/// Returns its address.
pub(super) async fn lift_ban(
    db: &ADb,
    asked: &Model,
    appeal_id: &str,
    rules: Option<&AppealRules>,
) -> Result<Option<String>, DbErr> {
    let (guild_id, user_id) = (asked.guild_id.as_str(), asked.user_id.as_str());
    let sender = Sender::of(db, guild_id).await;
    let lang = sender.lang;
    let reason = said(lang, "x8_secverif_unban_reason", &[]);
    if let Err(error) = unban(guild_id, user_id, &reason).await {
        tracing::error!(%error, user_id, "membre non débanni après sa vérification");
    }

    let channel = rules.and_then(|rules| rules.invite_channel_id.as_deref());
    let invitation = way_back::open(db, guild_id, channel).await;
    let decided = read_column::<ban_appeal::Entity, Option<String>>(
        db,
        ban_appeal::Column::DecisionReason,
        (ban_appeal::Column::Id, appeal_id),
    )
    .await?;
    let decided = decided.flatten().unwrap_or_default();
    let missing = said(lang, "x8_secverif_invite_unavailable", &[]);
    let about = [
        ("server", sender.name.as_str()),
        ("invite", invitation.as_deref().unwrap_or(&missing)),
        ("reason", &decided),
    ];
    let own = rules.and_then(|rules| rules.accept_message.as_deref());
    let own = own.filter(|message| !message.is_empty());
    let message = filled(own.unwrap_or(USUAL_MESSAGE), &about);
    sender
        .write(db, user_id, About::Verification, &message)
        .await;
    Ok(invitation)
}

/// Lets the member speak again, unless a moderator silenced them, and gives them the role
/// of the verified members.
pub(super) async fn open(
    db: &ADb,
    asked: &Model,
    role_id: Option<&str>,
    lang: Lang,
) -> Result<(), Failure> {
    let (guild_id, user_id) = (asked.guild_id.as_str(), asked.user_id.as_str());
    let Some(member) = server::ask_member(guild_id, user_id).await? else {
        return Ok(());
    };
    if member.is_silenced() {
        let data_id = data_server_of(db, guild_id, Entity).await;
        let by_moderators = search!(Entity =>
            GuildId eq data_id,
            TargetUserId eq user_id,
            Kind eq SanctionType::Timeout,
            Status eq SanctionStatus::Active,
        )
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
        if by_moderators.is_none() {
            let reason = said(lang, "x8_secverif_timeout_reason", &[]);
            if let Err(error) = time_out(guild_id, user_id, None, &reason).await {
                tracing::warn!(%error, user_id, "exclusion non levée après la vérification");
            }
        }
    }
    give_verified_role(guild_id, user_id, role_id).await
}

/// Gives the member the role of the verified ones, never one that administers the server.
pub async fn give_verified_role(
    guild_id: &str,
    user_id: &str,
    role_id: Option<&str>,
) -> Result<(), Failure> {
    let Some(role_id) = role_id.filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    let server = server::server(guild_id).await?;
    let may_be_given = (*server).as_ref().is_some_and(|server| {
        let role = server.roles.iter().find(|role| role.id == role_id);
        role.is_some_and(|role| !server.is_everyone(role) && !role.grants(ADMINISTRATOR))
    });
    if may_be_given {
        roles::give(guild_id, user_id, role_id, "").await?;
    }
    Ok(())
}
