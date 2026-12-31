//! What follows an arrival, once the member is let in: the quarantine they left with, the
//! captcha, their former roles, then what their profile shows.
// Bot: events/raidProtection.ts, `GuildMemberAdd`.
pub mod asked;

use twilight_model::gateway::event::Event;

use crate::{
    RAID_PROTECTION,
    captcha::{
        Captcha,
        decision::{Decision, on_arrival as decide},
        sessions::is_holding,
        start::start,
    },
    kept_roles, member_changes, settings,
};
use discord_shared::{
    checks::failures::Failed, messages::described::AsDescribed, module::Heard, server::servers,
};
use guild_moderation::applied_sanctions::jail;
use guild_raid_protection::arrivals::admitted;

/// Heard even where the module is off: the server closed and the accounts too recent don't
/// depend on it.
pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    let (engine, guild_id) = (&heard.engine, add.guild_id.to_string());
    let Some(member) = add.member.as_described() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    if !admitted(engine, &guild_id, &member).await
        || !servers::ran_lately(engine, &guild_id, RAID_PROTECTION).await?
    {
        return Ok(());
    }
    let db = &engine.db;
    let Some(settings) = settings::read(db, &guild_id).await? else {
        return Ok(());
    };
    // Neither captcha nor former roles: they would undo the quarantine.
    let held = jail::hold_again(db, &guild_id, &member).await;
    if held? {
        return Ok(());
    }
    let decision = decide(&settings, &member).await;
    if decision != Decision::LetIn {
        let captcha = Captcha::of(engine, &settings).await;
        start(&captcha, &member, decision == Decision::Held, None).await?;
    }
    // While a captcha lasts, the former roles wait: its success gives them back.
    if !is_holding(db, &guild_id, member.id()).await? {
        kept_roles::give_back(engine, &settings, &member).await?;
    }
    member_changes::follow(engine, &settings, &member).await
}
