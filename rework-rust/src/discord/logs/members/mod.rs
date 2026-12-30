//! Who arrives on a server, talks there and leaves it (`advancedLogs.ts`): told in the
//! journals, and kept on the profile of each one.
mod arrival;
mod departure;
mod double_accounts;
pub mod invitations;
pub mod profiles;
pub mod staff_activity;

use runique::{
    chrono::TimeDelta,
    prelude::{serde_json, *},
    translation::Lang,
};
use serde::de::DeserializeOwned;
use twilight_model::gateway::event::Event;

use base_discord::server_content::server::{self, Member};
use base_writing::format::created_at_of_id;
use discord_shared::{
    failures::Failed,
    language::{said, said_with},
    module::Heard,
};

pub use self::{arrival::on_arrival, departure::on_departure};

/// The messages of the members, those of the bots left out.
pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild)) = (&heard.event, heard.event.guild_id())
    else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    staff_activity::add(guild.get(), message.author.id.get(), 1, 0);
    profiles::messages::note(&heard.engine.db, guild.get(), message).await;
    Ok(())
}

/// Their name, their picture and their roles, as they are now. The tag they show is kept by
/// the TypeScript bot, which compares it with the one before: see `server_tag`.
pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Event::MemberUpdate(update), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if let Some(member) = described::<Member>(&**update) {
        profiles::save_changed(&heard.engine.db, guild_id, &member).await?;
    }
    Ok(())
}

/// Every minute: what was counted since the last time.
pub async fn write_counts(db: &ADb) {
    profiles::messages::write_waiting(db).await;
    staff_activity::write_waiting(db).await;
}

/// The member, or the account, an event describes, as everywhere else.
pub fn described<T: DeserializeOwned>(told: &impl Serialize) -> Option<T> {
    let described = serde_json::to_value(told).and_then(serde_json::from_value);
    match described {
        Ok(described) => Some(described),
        Err(error) => {
            tracing::error!(%error, "membre illisible dans un événement");
            None
        }
    }
}

/// Discord's way to show how long ago an account was made.
fn made_ago(user_id: &str) -> String {
    let made_at = created_at_of_id(user_id).unwrap_or_default();
    format!("<t:{}:R>", made_at.and_utc().timestamp())
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}

/// Whole days, less than one being said so.
fn days(lang: Lang, lasted: TimeDelta) -> String {
    match lasted.num_days() {
        ..1 => text(lang, "under_day"),
        count => {
            let count = count.to_string();
            said_with(lang, "y5_advancedLogs_days", &[("count", &count)])
        }
    }
}

/// How many members the server has, as Discord estimates them.
async fn member_count(guild_id: &str) -> Option<i64> {
    let server = server::server(guild_id).await.ok()?;
    (*server).as_ref()?.member_count
}

/// Who made an invitation, their tag when it is known.
fn inviter_named(lang: Lang, id: Option<&str>, tag: Option<&str>) -> String {
    let Some(id) = id else {
        return text(lang, "unknown");
    };
    match tag {
        Some(tag) => format!("{tag} (<@{id}>)"),
        None => {
            let tag = said_with(lang, "y5_advancedLogs_user_fallback", &[("id", id)]);
            format!("{tag} (<@{id}>)")
        }
    }
}

/// What the journals of the arrivals and of the departures begin with.
async fn first_fields(lang: Lang, guild_id: &str, user_id: &str) -> Vec<(String, String, bool)> {
    let count = member_count(guild_id).await.map(|count| count.to_string());
    let count = count.unwrap_or_else(|| text(lang, "unknown"));
    vec![
        (text(lang, "account_created"), made_ago(user_id), true),
        (text(lang, "member"), count, true),
    ]
}
