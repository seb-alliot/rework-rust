//! `POST /dashboard/{guild_id}/channel-links`: links a channel with those of other
//! servers. The bot writes the link, its webhooks and the channels to create.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use form_shared::settings_parts::{ON, field_text, ids_sent, several_ids, toggle};

const SOURCE: &str = "sourceChannelId";
/// `{server}:{channel}`, once for each server; empty for one left out.
const TARGETS: &str = "target";
const INVITES: &str = "createServerInvite";
/// In place of a channel, for the bot to create one.
pub const CREATED: &str = "new";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewChannelLink {
    pub form: Forms,
}

impl NewChannelLink {
    pub const NAME: &'static str = "new_channel_link";

    /// What the bot's route reads. A channel that only sends needs others that only
    /// receive.
    pub fn body(&self) -> Value {
        let own_mode = field_text(&self.form, "ownerMode");
        let mode = if own_mode == "SEND_ONLY" {
            "RECEIVE_ONLY"
        } else {
            "BOTH"
        };
        let targets: Vec<Value> = ids_sent(&self.form, TARGETS)
            .iter()
            .filter_map(|target| target.split_once(':'))
            .map(|(server, channel)| {
                if channel == CREATED {
                    json!({ "guildId": server, "createChannel": true, "mode": mode })
                } else {
                    json!({ "guildId": server, "channelId": channel, "mode": mode })
                }
            })
            .collect();
        json!({
            "sourceChannelId": field_text(&self.form, SOURCE),
            "name": field_text(&self.form, "name"),
            "ownerMode": own_mode,
            "targets": targets,
            "relayMode": field_text(&self.form, "relayMode"),
            "createServerInvite": field_text(&self.form, INVITES) == ON,
        })
    }
}

impl FormAccess for NewChannelLink {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [SOURCE, "name", "ownerMode", "relayMode"] {
            form.field(&TextField::text(name));
        }
        several_ids(form, TARGETS);
        toggle(form, INVITES);
    }
}

#[async_trait]
impl RuniqueForm for NewChannelLink {
    /// A channel here, and another one at least.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused = |field: &str, why: &str| {
            let why = t(&format!("dashboard.{why}")).into_owned();
            Err(StrMap::from([(field.to_string(), why)]))
        };
        if field_text(&self.form, SOURCE).is_empty() {
            return refused(SOURCE, "channel_links_err_source_required");
        }
        if ids_sent(&self.form, TARGETS).is_empty() {
            return refused(TARGETS, "channel_links_err_target_required");
        }
        Ok(())
    }
}
