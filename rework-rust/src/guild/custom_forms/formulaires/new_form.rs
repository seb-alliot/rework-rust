//! `POST /api/dashboard/guilds/{guild_id}/custom-forms`: a form the server
//! composes, open at once (`guild::custom_forms::create`). `structure` goes as
//! JSON. The route cleans the look, `theme` and `customCss`: it is served as it
//! is on public pages.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::is_truthy;
use entities_questionnaires::custom_form;
use form_shared::{leave_labels_to_page, sent_in_camel_case};

/// In the order of the route.
#[form(
    schema = custom_form,
    fields = [
        name, description, is_recruitment, requires_discord_auth, hierarchy_id, structure
    ]
)]
pub struct NewForm;

impl NewForm {
    pub const NAME: &'static str = "new_form";
}

#[async_trait]
impl RuniqueForm for NewForm {
    fn customize(form: &mut Forms) {
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.custom_form_name_missing")));
        }
        form.field_required("structure", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let structure = self.cleaned::<Value>("structure");
        if !structure.is_some_and(|structure| is_truthy(&structure)) {
            let empty = json!({ "title": self.cleaned::<String>("name"), "fields": [] });
            self.add_value("structure", &empty.to_string());
        }
        Ok(())
    }
}
