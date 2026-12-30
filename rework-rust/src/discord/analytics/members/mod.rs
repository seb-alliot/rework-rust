//! What is known of each member: their roles, whether they passed the screening of the
//! server, their language, and who is a bot.
pub mod bots;
pub mod known;
mod languages;
mod roles;
mod screening;

use twilight_model::gateway::{event::Event, payload::incoming::MemberUpdate};

use crate::activity::comings::{self, Coming};
use discord_shared::{failures::Failed, module::Heard};

/// Heard even where the module is off: what is known of the members must stay true until it
/// is on again.
pub async fn on_member(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Some(guild)) = (&heard.guild_id, heard.event.guild_id()) else {
        return Ok(());
    };
    let (engine, guild) = (&heard.engine, guild.get());
    match &heard.event {
        Event::MemberAdd(add) => {
            let member = add.user.id.get();
            known::change(guild, member, &add.roles, add.pending);
            if add.user.bot {
                bots::remember(member);
            }
            if add.pending {
                screening::begin(engine, guild_id, member).await;
            }
            comings::follow(engine, guild_id, guild, &add.user, Coming::Joined).await;
        }
        Event::MemberRemove(left) => {
            let member = left.user.id.get();
            known::forget(guild, member);
            screening::forget(engine, guild_id, member).await;
            comings::follow(engine, guild_id, guild, &left.user, Coming::Left).await;
        }
        Event::MemberUpdate(update) => on_update(heard, guild_id, guild, update).await?,
        _ => {}
    }
    Ok(())
}

async fn on_update(
    heard: &Heard,
    guild_id: &str,
    guild: u64,
    update: &MemberUpdate,
) -> Result<(), Failed> {
    let (engine, member) = (&heard.engine, update.user.id.get());
    // Before anything is waited for: the next update may follow at once.
    let before = known::change(guild, member, &update.roles, update.pending);
    roles::follow(engine, guild_id, guild, update, before.as_ref()).await;
    let was_pending = before.map(|before| before.is_pending);
    screening::follow(engine, guild_id, update, was_pending).await?;
    Ok(())
}

/// Each command and each click says the language of its member, and which roles they have
/// before it changes them.
pub async fn on_interaction(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::InteractionCreate(asked)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let (Some(guild), Some(member)) = (asked.guild_id, asked.author_id()) else {
        return Ok(());
    };
    if let Some(described) = &asked.member {
        known::meet(guild.get(), member.get(), &described.roles);
    }
    if let Some(language) = &asked.locale {
        languages::note(
            &heard.engine,
            guild_id,
            (guild.get(), member.get()),
            language,
        )
        .await?;
    }
    Ok(())
}
