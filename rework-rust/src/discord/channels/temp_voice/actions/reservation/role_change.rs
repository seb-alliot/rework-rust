//! Writing on the channel the role it is reserved for, whoever asked: its panel or the
//! dashboard.
use runique::prelude::{DbErr, tracing};

use base_discord::{
    DiscordError, requests::changes::Target, server_content::channel_rules::RuleChange,
};
use guild_temp_voice::{
    open::{self, TempChannel},
    rights::reopened,
    writing::given_to_role,
};

use super::close_to_others;
use crate::{
    around::Around,
    channel::{OnDiscord, trusting::offered_to_role, visibility::follow_access},
    writing::give_back_to,
};

pub struct RoleChange<'a> {
    /// `None` to reserve it for no role any more.
    pub role_id: Option<&'a str>,
    /// The one it was reserved for until now.
    pub former: Option<&'a str>,
    /// For the audit log of the server.
    pub why_former_goes: &'a str,
    /// Who asked for it from Discord, if anyone.
    pub acting_id: Option<&'a str>,
}

/// The channel is reserved, or open again; these may still have failed.
pub struct Written {
    /// The former role lost its access.
    pub is_former_out: bool,
    /// The role is written down.
    pub saved: Result<(), DbErr>,
}

impl RoleChange<'_> {
    /// Within the turn of the channel. `None` when its category refuses the role: nothing
    /// is written then, as a channel must never stay closed to all.
    pub async fn write(
        &self,
        around: &Around,
        open: &TempChannel,
        channel: &mut OnDiscord,
    ) -> Result<Option<Written>, DiscordError> {
        let given = match self.role_id {
            Some(role_id) => {
                let Some(offered) = offered(around, channel, role_id) else {
                    return Ok(None);
                };
                Some((role_id, offered))
            }
            None => None,
        };
        let is_former_out = self.take_former_out(channel).await;
        if let Some((role_id, offered)) = given {
            let given = given_to_role(offered, open.write_mode);
            channel.write(Target::Role(role_id), given).await?;
            close_to_others(around, open, channel, false, self.acting_id).await?;
        } else {
            reopen(around, open, channel).await?;
        }
        let saved = open::save_reserved_role(around.db(), &channel.id, self.role_id).await;
        let saved = saved.inspect_err(|error| {
            let channel_id = &channel.id;
            tracing::error!(%error, channel_id, "réservation du salon vocal non enregistrée");
        });
        Ok(Some(Written {
            is_former_out,
            saved,
        }))
    }

    async fn take_former_out(&self, channel: &mut OnDiscord) -> bool {
        let Some(former) = self.former.filter(|former| Some(*former) != self.role_id) else {
            return true;
        };
        let removed = channel.remove_rule(former, self.why_former_goes).await;
        if let Err(error) = &removed {
            let channel_id = &channel.id;
            tracing::warn!(%error, channel_id, role_id = former, "réservation précédente non levée");
        }
        removed.is_ok()
    }
}

/// What the category lets the role have; `None` for a role that is gone too.
fn offered(around: &Around, channel: &OnDiscord, role_id: &str) -> Option<RuleChange> {
    let mut roles = around.server().roles.iter();
    let role = roles.find(|role| role.id == role_id)?;
    offered_to_role(around, channel, role)
}

async fn reopen(
    around: &Around,
    open: &TempChannel,
    channel: &mut OnDiscord,
) -> Result<(), DiscordError> {
    let change = reopened(open.write_mode, channel.everyone_in_category());
    channel
        .write(Target::Role(&around.guild_id), change)
        .await?;
    open::change(&channel.id, |open| open.is_reserved_for_members = false);
    if let Some(mode) = open.write_mode {
        give_back_to(mode, channel, open).await?;
    }
    follow_access(around, channel, open).await
}
