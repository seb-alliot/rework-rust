//! `POST /api/admin/whitelabel`: a bot Kotbo runs under another name
//! (`administration::whitelabel::add`). The route writes the secrets itself,
//! `discordToken` and `discordClientSecret`: no field gives one back as it was
//! typed.
use runique::{prelude::*, translation::t};

use crate::{
    entities::white_label_instance,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// In the order of the route.
#[form(
    schema = white_label_instance,
    fields = [
        slug, name, discord_client_id, owner_id, discord_redirect_uri, dashboard_url, api_port,
        brand_name, brand_color, brand_logo_url, brand_favicon_url, brand_footer_text, max_guilds
    ]
)]
pub struct NewInstance;

impl NewInstance {
    pub const NAME: &'static str = "new_instance";
}

#[async_trait]
impl RuniqueForm for NewInstance {
    fn customize(form: &mut Forms) {
        let why = t("api.whitelabel_missing_fields");
        for name in ["slug", "name", "discord_client_id", "owner_id"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&why));
            }
        }
        form.field_required("brand_color", false)
            .field_required("max_guilds", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    /// Neither an empty value nor 0 is a number here.
    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "brand_color" if sent.is_empty() => "#5865F2",
            "api_port" if self.cleaned::<i32>(name) == Some(0) => "",
            "max_guilds" if self.cleaned::<i32>(name).unwrap_or_default() == 0 => "1",
            _ => return true,
        };
        self.add_value(name, kept);
        true
    }
}
