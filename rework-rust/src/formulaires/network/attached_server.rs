//! `POST /api/dashboard/guilds/{guild_id}/billing/network/guilds`: attaches
//! another server to the network. The bot's route (`billing.ts`).
use runique::{prelude::*, translation::t};

use base::common::writing::format::is_discord_id;
use entities_support::guild_network_member;
use form_shared::{leave_labels_to_page, name_field_as, refuse};

const SERVER: &str = "guild_id";
const INVALID: &str = "api.server_id_invalid";

#[form(schema = guild_network_member, fields = [guild_id])]
pub struct AttachedServer;

impl AttachedServer {
    pub const NAME: &'static str = "attached_server";
}

#[async_trait]
impl RuniqueForm for AttachedServer {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        name_field_as(form, SERVER, "targetGuildId");
        if let Some(server) = form.field_mut(SERVER) {
            server.set_required(true, Some(&t(INVALID)));
        }
        form.field_placeholder(SERVER, &t("dashboard.network_pick_server"))
            .field_attr(
                SERVER,
                "aria-label",
                &t("dashboard.a11y_network_link_server"),
            );
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.cleaned::<String>(SERVER).unwrap_or_default();
        name != SERVER || is_discord_id(&sent) || refuse(self.forms_mut(), name, INVALID)
    }
}
