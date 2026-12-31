//! The flags of a hunt: `/ctf claim`, the button of its message, and what the right one
//! gives.
pub mod standings;

use runique::{
    prelude::*,
    sea_orm::{QuerySelect, TransactionTrait},
};

use super::{FLAG_FORM, SEND_FLAG, after, event_of};
use base_database::data_server::data_server_of;
use base_discord::{
    members::roles,
    requests::messages::{self, Mentions, Message},
    server_content::server::{self, Member},
};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::forms::{Form, TextField},
    sending::calls::{Call, CommandCall, ComponentCall, FormCall},
};
use entities_community_life::{
    event::{self, EventStatus, EventType},
    event_ctf_challenge as challenge, event_ctf_solve as solve,
};
use guild_events::players::{Servers, add_points, sign_up};
use guild_progression::levels::xp;

const FLAG: &str = "ctf_flag_input";

/// `/ctf claim flag`
pub async fn claim(call: &CommandCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return super::tell(call, said(call.lang, "b5_guild_only")).await;
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let data_id = data_server_of(db, guild_id, event::Entity).await;
    let running = search!(event::Entity =>
        GuildId eq data_id, Kind eq EventType::Ctf, Status eq EventStatus::Ongoing)
    .first(db)
    .await?;
    let told = match running {
        Some(event) => try_flag(call, guild_id, &member, &event, call.text("flag")).await?,
        None => said(call.lang, "b5_ctf_none_active"),
    };
    call.edit_answer(&Message::text(told)).await
}

pub async fn open_form(call: &ComponentCall) -> Result<(), Failed> {
    let name = format!("{FLAG_FORM}{}", after(&call.custom_id, SEND_FLAG));
    let flag = TextField::line(FLAG).hint("FLAG{...}");
    let form = Form::new(name, "🚩 Soumettre un Flag").with("Flag", flag);
    call.open_form(&form).await
}

pub async fn take_form(call: &FormCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let event_id = after(&call.custom_id, FLAG_FORM);
    let event = event_of(&call.engine.db, guild_id, event_id).await?;
    let told = match event.filter(|event| event.status == EventStatus::Ongoing) {
        Some(event) => try_flag(call, guild_id, &member, &event, call.text(FLAG)).await?,
        None => "❌ Ce CTF n'est pas actif.".to_string(),
    };
    call.edit_answer(&Message::text(told)).await
}

/// What becomes of a flag, as the member is told.
async fn try_flag(
    call: &Call,
    guild_id: &str,
    member: &Member,
    event: &event::Model,
    flag: Option<&str>,
) -> Result<String, Failed> {
    let db = &call.engine.db;
    let read = |flag: &str| flag.trim().to_lowercase();
    let sent = read(flag.unwrap_or_default());
    let challenges = search!(challenge::Entity => EventId eq event.id.as_str(), asc SortOrder)
        .all(db)
        .await?;
    let found = challenges.into_iter().find(|one| read(&one.flag) == sent);
    let Some(challenge) = found else {
        return Ok("❌ Flag incorrect. Essayez encore !".to_string());
    };
    let Some(is_first) = solved(db, guild_id, member, &challenge).await? else {
        return Ok("⚠️ Vous avez déjà résolu ce challenge !".to_string());
    };

    let mut told = format!(
        "🎉 **Correct !** Vous avez résolu le challenge **{}** (+{} pts)",
        challenge.title, challenge.points
    );
    if let Some(role) = give_role(guild_id, member, &challenge).await {
        told.push_str(&format!(" et le rôle **{role}** vous a été attribué"));
    }
    if gave_xp(&call.engine, guild_id, member, &challenge).await {
        told.push_str(&format!(" (+{} XP)", challenge.xp_reward));
    }
    told.push_str(" !");
    if is_first {
        announce_first(event, member, &challenge).await;
    }
    Ok(told)
}

/// Writes that the member solved the challenge, with their points: whether they are the
/// first, `None` when they had solved it already.
async fn solved(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    challenge: &challenge::Model,
) -> Result<Option<bool>, DbErr> {
    let servers = Servers::of(db, guild_id).await;
    let transaction = db.begin().await?;
    let player = sign_up(&transaction, &servers, &challenge.event_id, member).await?;
    // Of two members at once, only one is the first.
    challenge::Entity::find_by_id(challenge.id.as_str())
        .select_only()
        .column(challenge::Column::Id)
        .lock_exclusive()
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let solvers: Vec<String> = search!(solve::Entity => ChallengeId eq challenge.id.as_str())
        .into_select()
        .select_only()
        .column(solve::Column::ParticipantId)
        .into_tuple()
        .all(&transaction)
        .await?;
    if solvers.contains(&player.id) {
        return Ok(None);
    }
    let new = solve::ActiveModel {
        challenge_id: Set(challenge.id.clone()),
        participant_id: Set(player.id.clone()),
        ..Default::default()
    };
    new.insert(&transaction).await?;
    add_points(&transaction, &player.id, challenge.points).await?;
    transaction.commit().await?;
    Ok(Some(solvers.is_empty()))
}

/// The name of the role given; `None` when there is none, or Discord refused it.
async fn give_role(
    guild_id: &str,
    member: &Member,
    challenge: &challenge::Model,
) -> Option<String> {
    let role_id = challenge.role_id_reward.as_deref();
    let role_id = role_id.filter(|id| !id.is_empty())?;
    let server = server::server(guild_id).await.ok()?;
    let roles = &server.as_ref().as_ref()?.roles;
    let role = roles.iter().find(|role| role.id == role_id)?;
    if let Err(error) = roles::give(guild_id, member.id(), role_id, "CTF").await {
        tracing::warn!(%error, guild_id, role_id, "rôle d'un challenge non donné");
        return None;
    }
    Some(role.name.clone())
}

/// `false` when there is nothing to give, or the levels are off.
async fn gave_xp(
    engine: &AEngine,
    guild_id: &str,
    member: &Member,
    challenge: &challenge::Model,
) -> bool {
    let amount = i64::from(challenge.xp_reward);
    let given = xp::give(engine, guild_id, member.id(), amount, xp::Given::default()).await;
    given
        .inspect_err(|error| tracing::error!(%error, guild_id, "XP d'un challenge non donnée"))
        .is_ok_and(|given| given.is_some())
}

async fn announce_first(event: &event::Model, member: &Member, challenge: &challenge::Model) {
    let Some(channel_id) = event.channel_id.as_deref().filter(|id| !id.is_empty()) else {
        return;
    };
    let told = format!(
        "🩸 **First Blood !** <@{}> est le premier à résoudre le challenge **{}** !",
        member.id(),
        challenge.title
    );
    let message = Message::text(told).notifying(Mentions::of_member(member.id()));
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, channel_id, "premier d'un challenge non annoncé");
    }
}
