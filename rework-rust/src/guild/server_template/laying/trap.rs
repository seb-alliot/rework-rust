//! The channel that traps spam bots, watched as soon as it is there.
use runique::{prelude::*, translation::tf};

use super::Laying;
use crate::{plan::Kind, told};
use base_web::response::Failure;
use entities_servers::guild;
use guild_channels::management::trap_channel;

const KEY: &str = "security.honeypot";

impl Laying<'_> {
    pub(super) async fn make_trap(&mut self) -> Result<(), Failure> {
        if !self.has(KEY) {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let chosen = self.settings.honeypot_channel_id.clone();
        let already = self.already_there(KEY, chosen, Kind::Text).await?;
        let created = already.is_none();
        let channel = match already {
            Some(channel) => channel,
            None => {
                let made = trap_channel::make(
                    &self.engine.db,
                    self.guild_id(),
                    self.asked.lang,
                    self.name_of(KEY),
                    self.rules().bot(),
                    &self.asked.reason,
                );
                match made.await {
                    Ok(channel) => channel,
                    // An extra, made first: it mustn't stop all the rest.
                    Err(error) => {
                        let why = [told(error.into())];
                        let warning = tf("api.server_template_warn_trap", &why);
                        self.laid.warnings.push(warning);
                        return Ok(());
                    }
                }
            }
        };
        self.write_down(KEY, &channel.id, &channel.name, created)
            .await;
        let changes = guild::ActiveModel {
            honeypot_channel_id: Set(Some(channel.id)),
            honeypot_enabled: Set(true),
            ..Default::default()
        };
        Ok(self.save(changes).await?)
    }
}
