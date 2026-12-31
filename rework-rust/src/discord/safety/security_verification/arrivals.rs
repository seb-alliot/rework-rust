//! The proof asked of a newcomer in private, on the servers that chose it.
// Bot: securityVerificationEvents.ts and `sendVerificationDM`.
use runique::{prelude::*, sea_orm::DerivePartialModel};
use twilight_model::gateway::event::Event;

use base_database::server_part::ServerPart;
use base_discord::server_content::server::{self, Member};
use discord_shared::{checks::failures::Failed, messages::described::AsDescribed, module::Heard};
use entities_servers::guild::{self, VerificationLevel};
use guild_core::language;
use guild_moderation::{
    applied_sanctions::Person,
    asked_verifications::{
        Wording, ask,
        delivery::{Parcel, deliver},
        level_of, link_of,
    },
    bot_texts::said,
};
use guild_raid_protection::arrivals::admitted;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Setting {
    verification_enabled: bool,
    verification_on_join: bool,
    verification_mode: String,
    verification_level_join: VerificationLevel,
}

pub async fn follow(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    if add.member.user.bot {
        return Ok(());
    }
    let (db, guild_id) = (&heard.engine.db, add.guild_id.to_string());
    let guild_id = guild_id.as_str();
    let setting = Setting::of_server(db, guild_id).await?;
    let Some(setting) = setting.filter(|setting| {
        // Otherwise the button of the message posted in a channel starts it.
        let is_in_private = setting.verification_mode == "DM";
        setting.verification_enabled && setting.verification_on_join && is_in_private
    }) else {
        return Ok(());
    };
    let Some(member) = add.member.as_described::<Member>() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    if !admitted(&heard.engine, guild_id, &member).await {
        return Ok(());
    }

    let server = server::server(guild_id).await?;
    let (Some(server), Some(wording)) =
        ((*server).as_ref(), Wording::of_server(db, guild_id).await?)
    else {
        return Ok(());
    };
    let level = level_of(&setting.verification_level_join);
    let asked = ask(db, guild_id, member.id(), level, None).await?;
    let lang = language::spoken_on(db, guild_id).await;
    let link = link_of(&asked);
    let parcel = Parcel {
        server,
        user: &Person::new(member.id(), member.user.tag()),
        member: Some(&member),
        asked: &asked,
        reason: &said(lang, "x8_secverif_join_reason", &[]),
        lang,
    };
    deliver(db, &parcel, || {
        wording.message(&server.name, &link, None, lang)
    })
    .await;
    Ok(())
}
