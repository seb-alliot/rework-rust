//! `POST /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns` and
//! `PATCH /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/{column_id}`:
//! a step of a list (`guild::doing_lists::steps::add`,
//! `guild::doing_lists::steps::change`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::doing_list_column,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;

#[form(schema = doing_list_column, fields = [name, wip_limit, is_done])]
pub struct ListStep;

impl ListStep {
    /// `save` changes the step of the address, `{column_id}`, when there is one.
    pub const NAME: &'static str = "column";
}

#[async_trait]
impl RuniqueForm for ListStep {
    fn customize(form: &mut Forms) {
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.list_step_name_missing")));
        }
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string());
        let why = t("api.list_step_wip_invalid");
        form.field(
            &NumericField::integer("wip_limit")
                .min(0.0, &why)
                .max(999.0, &why),
        );
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "name" => cut(sent, LONGEST_NAME).to_string(),
            // 0 asks for no limit.
            "wip_limit" if self.cleaned::<i32>(name) == Some(0) => String::new(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
