//! `POST /api/dashboard/guilds/{guild_id}/billing/network`: founds the network,
//! or renames it (`guild::network::founding`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut, entities::guild_network, formulaires::shared::leave_labels_to_page,
};

const LONGEST_NAME: usize = 80;
/// The name kept for a network founded without one.
const USUAL_NAME: &str = "Réseau multi-serveurs";

#[form(schema = guild_network, fields = [name])]
pub struct NetworkName;

impl NetworkName {
    pub const NAME: &'static str = "network";
}

#[async_trait]
impl RuniqueForm for NetworkName {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        form.field_required("name", false)
            .field_placeholder("name", &t("dashboard.network_name_ph"))
            .field_attr("name", "maxlength", &LONGEST_NAME.to_string())
            .field_attr("name", "aria-label", &t("dashboard.a11y_network_name"));
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "name" {
            let sent = self.cleaned::<String>(name);
            let sent = sent.as_deref().unwrap_or(USUAL_NAME);
            self.add_value(name, cut(sent, LONGEST_NAME));
        }
        true
    }
}
