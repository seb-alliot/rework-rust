//! `POST /dashboard/{guild_id}/network`: founds the network, or renames it
//! (`guild::network::founding`, which cuts the name).
use runique::{prelude::*, translation::t};

use crate::{entities::guild_network, formulaires::shared::leave_labels_to_page};

#[form(schema = guild_network, fields = [name])]
pub struct NetworkName;

impl NetworkName {
    pub const NAME: &'static str = "network";

    /// The usual one, in the member's language, when nothing is written.
    pub fn name(&self) -> String {
        self.cleaned::<String>("name")
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| t("dashboard.network_default_name").into_owned())
    }
}

impl RuniqueForm for NetworkName {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        form.field_required("name", false)
            .field_placeholder("name", &t("dashboard.network_name_ph"))
            .field_attr("name", "aria-label", &t("dashboard.a11y_network_name"));
    }
}
