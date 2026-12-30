//! A member who arrives: by which invitation, whether it lets them in, and whether their
//! account looks like another's.
use runique::{prelude::*, translation::Lang};
use twilight_model::gateway::event::Event;

use super::{
    days, described, double_accounts, first_fields,
    invitations::{Invite, rules, used_by_newcomer},
    inviter_named, profiles, text,
};
use crate::{
    journal::{self, Entry},
    messages::{case_button, lang_of},
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::{requests::messages::Embed, server_content::server::Member};
use base_writing::format::{created_at_of_id, iso_date};
use discord_shared::{failures::Failed, language::said_with, module::Heard};
use entities_measures::member_invite::{ActiveModel, Entity};

const ARRIVED: u32 = 0x2a_9d8f;
const YOUNG: u32 = 0xea_4335;
/// In days.
const YOUNGEST: i64 = 3;

pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let (Event::MemberAdd(add), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let Some(member) = described::<Member>(&add.member) else {
        return Ok(());
    };
    let db = &heard.engine.db;
    // Before anything is waited for: their departure may follow at once.
    let saved = keep(db, guild_id, &member).await;
    // Discord is asked several times, one newcomer after the other: not in the place of
    // the next events.
    let (db, guild) = (db.clone(), add.guild_id.get());
    tokio::spawn(async move { welcome(&db, guild, &member).await });
    Ok(saved?)
}

async fn keep(db: &ADb, guild_id: &str, member: &Member) -> Result<(), DbErr> {
    profiles::save_present(db, guild_id, member).await?;
    profiles::take_from_elsewhere(db, guild_id, member.id()).await
}

async fn welcome(db: &ADb, guild: u64, member: &Member) {
    let guild_id = guild.to_string();
    let lang = lang_of(db, guild).await;
    let invite = used_by_newcomer(guild).await;
    if let Some(invite) = &invite {
        if !rules::let_in(db, lang, (guild, &guild_id), member, invite).await {
            return;
        }
        let arrived = BusinessEvent::MemberJoinInvite {
            user_id: member.id().to_string(),
            user_tag: member.user.tag(),
            is_bot: member.user.bot,
            invite_code: invite.code.clone(),
            inviter_id: invite.inviter_id().map(str::to_string),
        };
        announce(&guild_id, &arrived);
    }
    let invite = invite.as_ref();
    // The accounts are compared to the arrivals already kept, this one included.
    let examined = async {
        match note(db, &guild_id, member.id(), invite).await {
            Ok(()) => double_accounts::examine(db, guild, member, invite).await,
            Err(error) => {
                tracing::error!(%error, guild, member = member.id(), "arrivée non enregistrée");
            }
        }
    };
    tokio::join!(tell(db, lang, guild, member, invite), examined);
}

async fn note(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    invite: Option<&Invite>,
) -> Result<(), DbErr> {
    let inviter = invite.and_then(|invite| invite.inviter.as_ref());
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        invite_code: Set(invite.map(|invite| invite.code.clone())),
        inviter_id: Set(inviter.map(|inviter| inviter.id.clone())),
        inviter_tag: Set(inviter.map(|inviter| inviter.tag.clone())),
        joined_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(row).exec_without_returning(db).await?;
    Ok(())
}

async fn tell(db: &ADb, lang: Lang, guild: u64, member: &Member, invite: Option<&Invite>) {
    let user_id = member.id();
    let age = now() - created_at_of_id(user_id).unwrap_or_default();
    let is_young = age.num_days() < YOUNGEST;
    let (title, color, description) = if is_young {
        let days = age.num_days().to_string();
        let warning = said_with(lang, "y5_advancedLogs_young_desc", &[("days", &days)]);
        ("new_account_title", YOUNG, warning)
    } else {
        let named = format!("{} (<@{user_id}>)", member.user.tag());
        ("joined_title", ARRIVED, named)
    };
    let code = invite.map(|invite| invite.code.clone());
    let inviter = invite.and_then(|invite| invite.inviter.as_ref());
    let creator = inviter_named(
        lang,
        inviter.map(|inviter| inviter.id.as_str()),
        inviter.map(|inviter| inviter.tag.as_str()),
    );
    let mut fields = first_fields(lang, &guild.to_string(), user_id).await;
    fields.extend([
        (
            text(lang, "used_invite"),
            code.unwrap_or_else(|| text(lang, "invite_undetected")),
            true,
        ),
        (text(lang, "invite_creator"), creator, true),
        (text(lang, "account_age"), days(lang, age), true),
    ]);
    let button = match user_id.parse() {
        Ok(user) => Some(case_button(user, lang).await),
        Err(_) => None,
    };
    let entry = Entry {
        guild,
        channel: None,
        kind: "member_join",
        embed: Embed {
            title: text(lang, title),
            color,
            description: Some(description),
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        },
        by: None,
        buttons: button.into_iter().collect(),
        files: Vec::new(),
    };
    journal::tell(db, lang, entry).await;
}
