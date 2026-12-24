//! `PATCH /api/admin/whitelabel/{instance_id}`: what changes on a bot run under
//! another name (`administration::whitelabel::edit`). The route writes the
//! secrets itself, `discordToken`, `discordClientSecret` and `jwtSecret`: no
//! field gives one back as it was typed.
use runique::prelude::*;

use crate::{
    entities::white_label_instance,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// In the order the journal names them.
#[form(
    schema = white_label_instance,
    fields = [
        name, slug, enabled, discord_client_id, discord_redirect_uri, dashboard_url, api_port,
        brand_name, brand_color, brand_logo_url, brand_favicon_url, brand_footer_text, owner_id,
        max_guilds
    ]
)]
pub struct InstanceChanges;

impl InstanceChanges {
    /// `save` changes the instance of the address, `{instance_id}`.
    pub const NAME: &'static str = "instance";
}

impl RuniqueForm for InstanceChanges {
    /// What is left empty of what can't be stays as it is.
    fn customize(form: &mut Forms) {
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
