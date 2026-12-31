//! `/protection`: each switch of the protection, and what all of them say.
// Bot: commands/admin/protection.ts.
mod emergencies;
mod invites;
mod lockdown;
mod status;
mod toggles;

use runique::prelude::NaiveDateTime;

use base_discord::requests::messages::{Embed, Message};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::CommandCall};
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_moderation::bot_texts::said;
use guild_raid_protection::emergency::Lock;

use crate::settings;

/// What was asked, on which server.
struct Asked<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
}

pub async fn protection(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let asked = Asked { call, guild_id };
    let embed = match call.path().as_slice() {
        ["status"] => asked.status().await?,
        ["lockdown", "on"] => asked.lock_down().await?,
        ["lockdown", "off"] => asked.open_again().await?,
        ["captcha", switch] => asked.turn_captcha(*switch == "enable").await?,
        ["antiraid", switch] => asked.turn_anti_raid(*switch == "enable").await?,
        ["reports", switch] => asked.turn_reports(*switch == "enable").await?,
        ["scam", switch] => asked.turn_scam_filter(*switch == "enable").await?,
        ["tagrole", "rescan"] => asked.rescan_tags().await?,
        ["tagrole", switch] => asked.turn_tag_role(*switch == "enable").await?,
        ["raidmode", switch] => asked.turn_raid_mode(*switch == "on").await?,
        ["joinlock", switch] => asked.turn_lock(Lock::Arrivals, *switch == "on").await?,
        ["dmlock", switch] => {
            asked
                .turn_lock(Lock::PrivateMessages, *switch == "on")
                .await?
        }
        ["jail", _] => asked.set_jail_up().await?,
        ["invites", "enable"] => asked.watch_invites().await?,
        ["invites", "disable"] => asked.stop_watching_invites().await?,
        ["invites", "emergency"] => asked.turn_invite_emergency().await?,
        _ => return Ok(()),
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// A date as Discord shows it to each member, in the style asked for.
fn shown_date(date: NaiveDateTime, style: char) -> String {
    format!("<t:{}:{style}>", date.and_utc().timestamp())
}

fn mark(is_on: bool) -> &'static str {
    if is_on { "✅" } else { "❌" }
}

impl Asked<'_> {
    /// `prot_{what}`, in the language of the answer.
    fn said(&self, what: &str, values: &[(&str, &str)]) -> String {
        said(self.call.lang, &format!("prot_{what}"), values)
    }

    async fn done(&self, title: &str, description: String) -> Embed {
        embeds::success(self.call.lang, &self.said(title, &[]), description).await
    }

    async fn not_done(&self, title: &str, description: String) -> Embed {
        embeds::failure(self.call.lang, &self.said(title, &[]), description).await
    }

    async fn save(&self, changes: ActiveModel) -> Result<Model, Failed> {
        let engine = &self.call.engine;
        Ok(settings::save(engine, self.guild_id, changes).await?)
    }

    /// The channel chosen in the option `name`.
    fn channel_id(&self, name: &str) -> Option<String> {
        let channel = self.call.channel(name)?;
        Some(channel.id.to_string())
    }

    fn role_id(&self, name: &str) -> Option<String> {
        self.call.role(name).map(|role| role.id.to_string())
    }

    fn number(&self, name: &str) -> Option<i32> {
        i32::try_from(self.call.integer(name)?).ok()
    }

    fn text_or(&self, name: &str, otherwise: &str) -> String {
        self.call.text(name).unwrap_or(otherwise).to_string()
    }
}
