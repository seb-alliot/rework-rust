//! The button of the message the server posted: gives who presses it their own link.
// Bot: securityVerificationService.ts, `handleVerifyButtonClick`.
use runique::prelude::*;

use base_database::db::{now, read_column};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component},
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed, language::said, screens::panels::PRIMARY,
    sending::calls::ComponentCall,
};
use entities_protection::security_verification::{Entity, VerificationLevel, VerificationStatus};
use entities_servers::guild;
use guild_moderation::asked_verifications::{ask, level_of, link_of};

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let (db, user_id) = (&call.engine.db, call.user_id.as_str());
    let pending = search!(Entity =>
        GuildId eq guild_id, UserId eq user_id,
        Status eq VerificationStatus::Pending, ExpiresAt gt now())
    .first(db)
    .await?;
    let asked = match pending {
        Some(pending) => pending,
        None => {
            let level = read_column::<guild::Entity, guild::VerificationLevel>(
                db,
                guild::Column::VerificationLevelCommand,
                (guild::Column::Id, guild_id),
            );
            let level = level.await?;
            let level = level.map_or(VerificationLevel::High, |level| level_of(&level));
            ask(db, guild_id, user_id, level, None).await?
        }
    };

    let lang = call.lang;
    let embed = Embed {
        title: said(lang, "x8_secverif_click_title"),
        description: Some(said(lang, "x8_secverif_click_desc")),
        color: PRIMARY,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let open = Button::link(link_of(&asked), said(lang, "x8_secverif_open_button"));
    let row = Component::buttons(vec![open.with_emoji("🔗")]);
    let answer = Message::embed(embed).with_components(vec![row]);
    call.answer_privately(&answer).await
}
